// mvibesd: apply the mvibes configuration to connected mice.

use std::cell::RefCell;
use std::fs;
use std::io::{self, ErrorKind, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use clap::{CommandFactory, Parser};
use mvibes::buttons::Buttons;
use mvibes::config::{self, Config};
use mvibes::scroll;
use mvibes::status::{self, Report};
use mvibes::sys::{self, ButtonEvent, Events, Input, Tap, Verdict, Wheel};
use mvibes::usage;

/// Apply the mvibes configuration to connected mice.
#[derive(Parser)]
#[command(name = "mvibesd", version, override_usage = "mvibesd [-v] [-f file]")]
struct Args {
    /// Print each wheel and button event
    #[arg(short)]
    verbose: bool,

    /// Read this configuration file
    #[arg(short, value_name = "file")]
    file: Option<PathBuf>,
}

fn main() -> ExitCode {
    let args = match Args::try_parse() {
        Ok(args) => args,
        Err(error) => return usage::report(&error, "mvibesd", &mut Args::command()),
    };
    match run(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("mvibesd: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: Args) -> Result<(), String> {
    let path = args
        .file
        .or_else(config::default_path)
        .ok_or("no home directory")?;
    let listener = status::listen()?;
    sys::catch_signals();

    let report = Arc::new(Mutex::new(Report {
        config: path.clone(),
        ..Report::default()
    }));
    let served = Arc::clone(&report);
    thread::spawn(move || status::serve(&listener, &served));
    let (log, lines) = mpsc::channel();
    thread::spawn(move || write_log(&lines));
    let (notches, received) = mpsc::channel();
    thread::spawn(move || scroll::animate(&received));

    let mouse = Rc::new(RefCell::new(Mouse {
        config: Config::default(),
        buttons: Buttons::default(),
        verbose: args.verbose,
        notches,
        log: log.clone(),
    }));
    let mut last_change = None;
    let mut tap = TapKeeper::new(Rc::clone(&mouse), log.clone());

    while !sys::terminated() {
        // Taken before reading: a write that comes later changes it again.
        let change = last_change_of(&path);
        if last_change.as_ref() != Some(&change) {
            let errors = match load(&path, &change) {
                Ok(config) => {
                    mouse.borrow_mut().config = config;
                    Vec::new()
                }
                Err(errors) => errors,
            };
            for error in &errors {
                send_log(&log, format!("mvibesd: {error}"));
            }
            lock(&report).config_errors = errors;
            last_change = Some(change);
        }
        let working = tap.update();
        lock(&report).permission = working;
        sys::run_loop(Duration::from_secs(1));
    }
    drop(tap);
    mouse.borrow_mut().buttons.release();
    Ok(())
}

fn lock(report: &Mutex<Report>) -> MutexGuard<'_, Report> {
    report.lock().unwrap_or_else(PoisonError::into_inner)
}

// The main thread also handles the mouse, so it must never wait for
// whoever reads our output. This thread does the writing.
fn write_log(lines: &Receiver<String>) {
    for line in lines {
        let _ = writeln!(io::stderr(), "{line}");
    }
}

fn send_log(log: &Sender<String>, line: String) {
    // The writing thread never ends; without it there is nobody to tell.
    let _ = log.send(line);
}

/// When the file last changed, in seconds and nanoseconds; None if there
/// is no file. This is the ctime: the mtime stays the same when chmod makes
/// an unreadable file readable.
type Change = Result<Option<(i64, i64)>, String>;

fn last_change_of(path: &Path) -> Change {
    match fs::metadata(path) {
        // Reading a pipe or a terminal could block forever.
        Ok(metadata) if !metadata.is_file() => {
            Err(format!("{}: not a regular file", path.display()))
        }
        Ok(metadata) => Ok(Some((metadata.ctime(), metadata.ctime_nsec()))),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

fn load(path: &Path, change: &Change) -> Result<Config, Vec<String>> {
    let name = path.display();
    match change {
        Ok(None) => return Ok(Config::default()),
        Ok(Some(_)) => {}
        Err(message) => return Err(vec![message.clone()]),
    }
    let text = fs::read_to_string(path).map_err(|e| vec![format!("{name}: {e}")])?;
    config::parse(&text).map_err(|errors| {
        errors
            .iter()
            .map(|error| format!("{name}:{error}"))
            .collect()
    })
}

/// Keeps an event tap that fits the config, as long as macOS allows it.
struct TapKeeper {
    mouse: Rc<RefCell<Mouse>>,
    log: Sender<String>,
    tap: Option<(Tap, Events)>,
    asked: bool,
    /// The last complaint, to make it only once.
    problem: Option<&'static str>,
}

const NO_PERMISSION: &str = "waiting for permission: allow mvibesd, or the \
    application it was started from, in System Settings, Privacy & Security, \
    Accessibility";
const REFUSED: &str = "macOS refuses the event tap: remove mvibesd in System \
    Settings, Privacy & Security, Accessibility, and add it again";

impl TapKeeper {
    fn new(mouse: Rc<RefCell<Mouse>>, log: Sender<String>) -> TapKeeper {
        TapKeeper {
            mouse,
            log,
            tap: None,
            asked: false,
            problem: None,
        }
    }

    /// Returns whether the permission is there and works.
    fn update(&mut self) -> bool {
        let problem = self.fit().err();
        if let Some(message) = problem
            && self.problem != problem
        {
            send_log(&self.log, format!("mvibesd: {message}"));
        }
        self.problem = problem;
        problem.is_none()
    }

    fn fit(&mut self) -> Result<(), &'static str> {
        if !sys::has_permission() {
            // A tap without permission can freeze all input: remove it
            // before anything else.
            self.tap = None;
            self.mouse.borrow_mut().buttons.forget();
            if !self.asked {
                self.asked = true;
                sys::ask_permission();
            }
            return Err(NO_PERMISSION);
        }
        let events = self.mouse.borrow().events();
        if let Some((tap, current)) = &self.tap
            && *current == events
        {
            tap.keep_enabled();
            return Ok(());
        }
        self.tap = None;
        if events == Events::default() {
            return Ok(());
        }
        let mouse = Rc::clone(&self.mouse);
        let handler = move |input: Input| match mouse.try_borrow_mut() {
            Ok(mut mouse) => mouse.handle(&input),
            // Already handling an event.
            Err(_) => Verdict::Pass,
        };
        let tap = Tap::new(events, Box::new(handler)).ok_or(REFUSED)?;
        self.tap = Some((tap, events));
        Ok(())
    }
}

/// What the event tap works with.
struct Mouse {
    config: Config,
    buttons: Buttons,
    verbose: bool,
    /// Distances for the animation thread.
    notches: Sender<i32>,
    log: Sender<String>,
}

impl Mouse {
    /// The events we need to see: no more than the config asks for.
    fn events(&self) -> Events {
        let mut events = Events {
            scroll: self.verbose || self.changes_scroll(),
            right_button: self.verbose,
            other_buttons: self.verbose,
        };
        // A button held during a config change still has to be released.
        let mapped = self.config.buttons.keys().copied();
        for number in mapped.chain(self.buttons.held()) {
            if number == 2 {
                events.right_button = true;
            } else {
                events.other_buttons = true;
            }
        }
        events
    }

    fn changes_scroll(&self) -> bool {
        self.config.scroll_direction.is_some()
            || self.config.scroll_smooth
            || self.config.scroll_pixels.is_some()
    }

    fn handle(&mut self, input: &Input) -> Verdict {
        match input {
            Input::Wheel(wheel) => self.handle_wheel(wheel),
            Input::Button(event) => self.handle_button(event),
        }
    }

    fn handle_wheel(&self, wheel: &Wheel) -> Verdict {
        if self.verbose {
            send_log(&self.log, format!("scroll {}", wheel.lines));
        }
        if !self.changes_scroll() {
            return Verdict::Pass;
        }
        let Some(distance) = scroll::distance(wheel, &self.config) else {
            return Verdict::Pass;
        };
        let replaced = if self.config.scroll_smooth {
            self.notches.send(distance).is_ok()
        } else {
            sys::post_scroll(distance)
        };
        if replaced {
            Verdict::Swallow
        } else {
            Verdict::Pass
        }
    }

    fn handle_button(&mut self, event: &ButtonEvent) -> Verdict {
        if self.verbose {
            let state = if event.down { "down" } else { "up" };
            send_log(&self.log, format!("button {} {state}", event.number));
        }
        let action = self.config.buttons.get(&event.number).copied();
        match self.buttons.handle(event, action) {
            Ok(verdict) => verdict,
            Err(message) => {
                let line = format!("mvibesd: button {}: {message}", event.number);
                send_log(&self.log, line);
                Verdict::Pass
            }
        }
    }
}
