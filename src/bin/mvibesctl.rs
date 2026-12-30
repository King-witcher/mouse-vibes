// mvibesctl: check, read and change the mvibes configuration, ask mvibesd
// how it is doing, and have it start at login. See mvibesctl(1).

use std::env;
use std::fs;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::{self, Command, ExitCode};

use clap::{CommandFactory, Parser, Subcommand};
use mvibes::{agent, config, edit, shortcuts, status, usage};

/// A reminder at the end of the help. The manual has the details.
const SETTINGS: &str = "\
Settings:
  scroll-direction natural | traditional   which way the page moves
  scroll-smooth yes | no                   animate each notch
  scroll-pixels 1-1000                     distance per notch
  button 2-32 action                       what a button does:
      back, forward, key cmd+w, button 3, none

Without a setting, macOS decides. More in \"man mvibes.conf\".";

/// Control the mvibes mouse tool
#[derive(Parser)]
#[command(name = "mvibesctl", version, disable_help_subcommand = true, after_help = SETTINGS)]
struct Args {
    /// Configuration file, instead of ~/.config/mvibes/mvibes.conf
    #[arg(short, value_name = "file")]
    file: Option<PathBuf>,
    #[command(subcommand)]
    action: Action,
}

#[derive(Subcommand)]
enum Action {
    /// Report the errors in the configuration file
    Check,
    /// Print one setting, or all of them
    Get {
        #[arg(value_name = "setting", num_args = 0..=2)]
        setting: Vec<String>,
    },
    /// Change a setting
    #[command(after_help = SETTINGS)]
    Set {
        #[arg(value_names = ["setting", "value"], num_args = 2.., required = true)]
        words: Vec<String>,
    },
    /// Remove a setting, going back to what macOS does
    Unset {
        #[arg(value_name = "setting", num_args = 1..=2, required = true)]
        setting: Vec<String>,
    },
    /// Edit the configuration file, then check it
    Edit,
    /// Show the state of mvibesd
    Status,
    /// Start mvibesd now and at every login
    Enable,
    /// Stop mvibesd and no longer start it at login
    Disable,
}

fn main() -> ExitCode {
    let args = match Args::try_parse() {
        Ok(args) => args,
        Err(error) => return usage::report(&error, &program_name(), &mut Args::command()),
    };
    let Some(path) = args.file.or_else(config::default_path) else {
        complain("no home directory");
        return ExitCode::FAILURE;
    };
    let result = match args.action {
        Action::Check => check(&path),
        Action::Get { setting } => get(&path, &setting),
        Action::Set { words } => set(&path, &words),
        Action::Unset { setting } => unset(&path, &setting),
        Action::Edit => edit_file(&path),
        Action::Status => show_status(&path),
        Action::Enable => agent::enable().map(|()| ExitCode::SUCCESS),
        Action::Disable => agent::disable().map(|()| ExitCode::SUCCESS),
    };
    result.unwrap_or_else(|message| {
        complain(&message);
        ExitCode::FAILURE
    })
}

// The commands. Err holds a message that is still to be printed; a
// command that has already explained itself returns ExitCode::FAILURE.

fn check(path: &Path) -> Result<ExitCode, String> {
    let text = fs::read_to_string(path).map_err(|e| file_error(path, &e))?;
    if complain_if_invalid(path, &text) {
        return Ok(ExitCode::FAILURE);
    }
    Ok(ExitCode::SUCCESS)
}

fn get(path: &Path, words: &[String]) -> Result<ExitCode, String> {
    let all = words.is_empty();
    let all_buttons = words == ["button"];
    let wanted = if all || all_buttons {
        String::new()
    } else {
        setting_name(words)?
    };

    let text = read(path)?.unwrap_or_default();
    let mut out = String::new();
    for line in text.lines() {
        let Some((setting, value)) = config::split_line(line) else {
            continue;
        };
        if all || setting == wanted || (all_buttons && setting.starts_with("button ")) {
            out.push_str(&format!("{setting} {value}\n"));
        }
    }
    print(&out)?;
    if out.is_empty() && !all {
        return Ok(ExitCode::FAILURE);
    }
    Ok(ExitCode::SUCCESS)
}

fn set(path: &Path, words: &[String]) -> Result<ExitCode, String> {
    let line = words.join(" ");
    if line.contains('\n') {
        return Err("a setting must fit on one line".to_string());
    }
    let (setting, value) = config::split_line(&line).ok_or("no setting given")?;

    let old = read(path)?.unwrap_or_default();
    if complain_if_invalid(path, &old) {
        return Ok(ExitCode::FAILURE);
    }
    let new = edit::set(&old, &setting, value);
    if let Err(errors) = config::parse(&new) {
        // The old text was valid, so this is about the new value. Its line
        // number would mean nothing to the user.
        for error in errors {
            complain(&error.message);
        }
        return Ok(ExitCode::FAILURE);
    }
    if new != old {
        write(path, &new)?;
    }
    Ok(ExitCode::SUCCESS)
}

fn unset(path: &Path, words: &[String]) -> Result<ExitCode, String> {
    let setting = setting_name(words)?;
    let old = read(path)?.unwrap_or_default();
    if complain_if_invalid(path, &old) {
        return Ok(ExitCode::FAILURE);
    }
    // Taking a line out of a valid file leaves it valid.
    let new = edit::unset(&old, &setting);
    if new != old {
        write(path, &new)?;
    }
    Ok(ExitCode::SUCCESS)
}

// Opens the file itself, not a copy: editors such as "code" return at
// once and would find the copy gone. Saving a mistake does no harm, as
// mvibesd then keeps the last valid config.
fn edit_file(path: &Path) -> Result<ExitCode, String> {
    // Not read(): a file that is not valid text can still be edited.
    if fs::metadata(path).is_err_and(|e| e.kind() == ErrorKind::NotFound) {
        write(path, config::SAMPLE)?;
    }
    loop {
        run_editor(path)?;
        match check(path) {
            Ok(ExitCode::SUCCESS) => return Ok(ExitCode::SUCCESS),
            Ok(_) => {}
            Err(message) => complain(&message),
        }
        if !ask_again()? {
            return Ok(ExitCode::FAILURE);
        }
    }
}

fn show_status(path: &Path) -> Result<ExitCode, String> {
    let report = status::query()?;
    let running = report.is_some();
    let report = report.unwrap_or("mvibesd: not running\n".to_string());
    print(&report)?;
    if report.lines().any(|line| line == status::NO_PERMISSION) {
        complain(
            "allow mvibesd, or the application it was started from, in \
             System Settings, Privacy & Security, Accessibility",
        );
        // The switch there stays on after an upgrade, without effect.
        complain(
            "if it is allowed there already, remove it from the list, run \
             \"mvibesctl enable\" and allow it again",
        );
    }

    // An invalid file is for mvibesd and the check command to report.
    let text = read(path)?.unwrap_or_default();
    let config = config::parse(&text).unwrap_or_default();
    for button in shortcuts::system_mouse_buttons() {
        if config.buttons.contains_key(&button) {
            complain(&format!(
                "warning: button {button} also runs a macOS shortcut \
                 (System Settings, Desktop & Dock, Shortcuts)"
            ));
        }
    }
    if !running {
        return Ok(ExitCode::FAILURE);
    }
    Ok(ExitCode::SUCCESS)
}

// Helpers.

/// Print an error the Unix way.
fn complain(message: &str) {
    eprintln!("{}: {message}", program_name());
}

/// The name we were called by: mvibesctl or mvibes.
fn program_name() -> String {
    let name = env::args_os().next().map(PathBuf::from);
    let name = name.as_deref().and_then(Path::file_name);
    let name = name.unwrap_or("mvibesctl".as_ref());
    name.display().to_string()
}

/// Print every error in the text. Returns whether there was any.
fn complain_if_invalid(path: &Path, text: &str) -> bool {
    let Err(errors) = config::parse(text) else {
        return false;
    };
    for error in errors {
        complain(&format!("{}:{error}", path.display()));
    }
    true
}

fn file_error(path: &Path, error: &io::Error) -> String {
    format!("{}: {error}", path.display())
}

// println! panics when the reader has gone away, as in "get | head".
fn print(text: &str) -> Result<(), String> {
    io::stdout()
        .write_all(text.as_bytes())
        .map_err(|e| format!("stdout: {e}"))
}

/// Turn the words of the command line into the name of a setting, or fail
/// if there is no such setting.
fn setting_name(words: &[String]) -> Result<String, String> {
    let name = words.join(" ");
    if ["scroll-direction", "scroll-smooth", "scroll-pixels"].contains(&name.as_str()) {
        return Ok(name);
    }
    let Some((setting, "")) = config::split_line(&name) else {
        return Err(config::unknown_setting(&name));
    };
    // Every button accepts "none", so an error is about the name.
    match config::parse(&format!("{setting} none")) {
        Ok(_) => Ok(setting),
        Err(mut errors) => Err(errors.remove(0).message),
    }
}

/// Read the configuration file. None means that there is no such file.
fn read(path: &Path) -> Result<Option<String>, String> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(file_error(path, &e)),
    }
}

/// Replace the file in one step, so that mvibesd never sees half of it.
fn write(path: &Path, text: &str) -> Result<(), String> {
    // Renaming over a symlink would replace the link, so find the file it
    // leads to. canonicalize() cannot: that file may not exist yet. A loop
    // of links does not get here, since looking at the file has failed.
    let mut target = path.to_path_buf();
    while let Ok(link) = fs::read_link(&target) {
        target.pop();
        target.push(link);
    }

    if let Some(dir) = target.parent() {
        fs::create_dir_all(dir).map_err(|e| file_error(dir, &e))?;
    }
    let temp = target.with_extension(format!("{}.tmp", process::id()));
    let result = write_and_rename(&temp, &target, text);
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result.map_err(|e| file_error(&target, &e))
}

fn write_and_rename(temp: &Path, target: &Path, text: &str) -> io::Result<()> {
    fs::write(temp, text)?;
    if let Ok(metadata) = fs::metadata(target) {
        fs::set_permissions(temp, metadata.permissions())?;
    }
    fs::rename(temp, target)
}

fn run_editor(file: &Path) -> Result<(), String> {
    let mut editor = "vi".to_string();
    for name in ["VISUAL", "EDITOR"] {
        match env::var(name) {
            Ok(value) if !value.trim().is_empty() => {
                editor = value;
                break;
            }
            _ => {}
        }
    }
    // The shell splits "code --wait" and understands quotes in it.
    let status = Command::new("/bin/sh")
        .arg("-c")
        .arg(format!("{editor} \"$1\""))
        .arg("sh")
        .arg(file)
        .status()
        .map_err(|e| format!("/bin/sh: {e}"))?;
    if !status.success() {
        return Err(format!("{editor}: editor failed"));
    }
    Ok(())
}

fn ask_again() -> Result<bool, String> {
    eprint!("edit again? [Y/n] ");
    let mut answer = String::new();
    let length = io::stdin()
        .read_line(&mut answer)
        .map_err(|e| format!("stdin: {e}"))?;
    let answer = answer.trim().to_lowercase();
    Ok(length > 0 && answer != "n" && answer != "no")
}
