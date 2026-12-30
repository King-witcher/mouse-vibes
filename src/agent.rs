// The LaunchAgent: the file that tells launchd to start mvibesd at every
// login, and the launchctl calls that make it take effect at once.

use std::env;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{self, Path, PathBuf};
use std::process::{Command, Output};
use std::thread;
use std::time::{Duration, Instant};

use crate::{status, sys};

const TEMPLATE: &str = include_str!("../mvibesd.plist");

/// How long mvibesd may take to stop. launchd kills it after 5 seconds.
const PATIENCE: Duration = Duration::from_secs(10);

/// Start mvibesd now and at every login. If launchd knows it already, it
/// is stopped first, so that a new program or a new file takes effect.
pub fn enable() -> Result<(), String> {
    let home = env::home_dir().ok_or("no home directory")?;
    let program = daemon_path()?;
    unload()?;
    // Ours would find the socket taken, exit, and be started over and over.
    if status::query()?.is_some() {
        return Err("mvibesd was started by hand; stop it first".to_string());
    }

    let file = file_path(&home);
    let logs = home.join("Library/Logs");
    let text = contents(&program, &logs.join("mvibesd.log"))?;
    fs::create_dir_all(&logs).map_err(|e| file_error(&logs, &e))?;
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir).map_err(|e| file_error(dir, &e))?;
    }
    fs::write(&file, text).map_err(|e| file_error(&file, &e))?;

    let output = launchctl(&["bootstrap", &domain(), &utf8(&file)?])?;
    if !output.status.success() {
        let reason = String::from_utf8_lossy(&output.stderr);
        return Err(format!("launchctl: {}", reason.trim()));
    }
    Ok(())
}

/// Stop the mvibesd that launchd started, and start it no more.
pub fn disable() -> Result<(), String> {
    let home = env::home_dir().ok_or("no home directory")?;
    unload()?;
    let file = file_path(&home);
    match fs::remove_file(&file) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(file_error(&file, &e)),
        _ => Ok(()),
    }
}

/// Have launchd stop mvibesd and forget it, and wait until it has.
fn unload() -> Result<(), String> {
    let service = format!("{}/mvibesd", domain());
    let start = Instant::now();
    // "print" fails when launchd does not know the service.
    while launchctl(&["print", &service])?.status.success() {
        if start.elapsed() > PATIENCE {
            return Err("launchd does not let go of mvibesd; try again".to_string());
        }
        // Its status says little: it may fail only because the service is
        // still stopping. What counts is whether the service goes away.
        launchctl(&["bootout", &service])?;
        thread::sleep(Duration::from_millis(100));
    }
    Ok(())
}

fn launchctl(args: &[&str]) -> Result<Output, String> {
    Command::new("launchctl")
        .args(args)
        .output()
        .map_err(|e| format!("launchctl: {e}"))
}

/// The login session of the user, as launchctl calls it.
fn domain() -> String {
    format!("gui/{}", sys::user_id())
}

fn file_path(home: &Path) -> PathBuf {
    home.join("Library/LaunchAgents/mvibesd.plist")
}

/// The mvibesd installed next to the running program. Links are not
/// followed: the place they lead to may change with an upgrade.
fn daemon_path() -> Result<PathBuf, String> {
    let program = env::current_exe()
        .and_then(path::absolute)
        .map_err(|e| format!("cannot find mvibesd: {e}"))?;
    let daemon = program.with_file_name("mvibesd");
    fs::metadata(&daemon).map_err(|e| file_error(&daemon, &e))?;
    Ok(daemon)
}

fn contents(program: &Path, log: &Path) -> Result<String, String> {
    Ok(TEMPLATE
        .replace("@PROGRAM@", &escape(&utf8(program)?))
        .replace("@LOG@", &escape(&utf8(log)?)))
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn utf8(path: &Path) -> Result<String, String> {
    match path.to_str() {
        Some(text) => Ok(text.to_string()),
        None => Err(format!("{}: not valid UTF-8", path.display())),
    }
}

fn file_error(path: &Path, error: &io::Error) -> String {
    format!("{}: {error}", path.display())
}

#[cfg(test)]
mod tests {
    use super::*;

    // The placeholders are in another file, and a path is not XML.
    #[test]
    fn contents_has_both_paths_escaped() {
        let program = Path::new("/Users/a&b/bin/mvibesd");
        let text = contents(program, Path::new("/Users/a&b/log")).expect("paths are UTF-8");
        assert!(text.contains("<string>/Users/a&amp;b/bin/mvibesd</string>"));
        assert!(text.contains("<string>/Users/a&amp;b/log</string>"));
    }
}
