// How mvibesctl learns the state of mvibesd: it connects to a Unix
// socket, and the daemon answers with a few lines of text and hangs up.
// Nobody listening means that the daemon is not running.

use std::env;
use std::fmt;
use std::fs;
use std::io::{ErrorKind, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::process;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

/// The line of the report that says so.
pub const NO_PERMISSION: &str = "permission: missing";

/// The daemon's state, in the words shown to the user.
#[derive(Default)]
pub struct Report {
    pub permission: bool,
    pub config: PathBuf,
    /// Why the file on disk is not in use. Empty when it is.
    pub config_errors: Vec<String>,
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let pid = process::id();
        // After an upgrade the old daemon may still be running.
        let version = env!("CARGO_PKG_VERSION");
        writeln!(f, "mvibesd: running, pid {pid}, version {version}")?;
        let permission = if self.permission {
            "permission: granted"
        } else {
            NO_PERMISSION
        };
        writeln!(f, "{permission}")?;
        let config = self.config.display();
        if self.config_errors.is_empty() {
            return writeln!(f, "config: {config}: ok");
        }
        writeln!(f, "config: {config}: not in use, has errors")?;
        for error in &self.config_errors {
            writeln!(f, "config: {error}")?;
        }
        Ok(())
    }
}

fn socket_path() -> Result<PathBuf, String> {
    let home = env::home_dir().ok_or("no home directory")?;
    Ok(home.join("Library/Application Support/mvibes/mvibesd.sock"))
}

/// Claim the socket. Fails if another daemon answers on it, which also
/// keeps two daemons from handling the same events.
pub fn listen() -> Result<UnixListener, String> {
    let path = socket_path()?;
    if UnixStream::connect(&path).is_ok() {
        return Err("already running".to_string());
    }
    let context = |e| format!("{}: {e}", path.display());
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(context)?;
    }
    // Left behind by a daemon that did not exit cleanly.
    match fs::remove_file(&path) {
        Err(e) if e.kind() != ErrorKind::NotFound => return Err(context(e)),
        _ => {}
    }
    UnixListener::bind(&path).map_err(context)
}

/// Answer every connection with the current report. Never returns; run it
/// in a thread of its own.
pub fn serve(listener: &UnixListener, report: &Mutex<Report>) {
    for stream in listener.incoming() {
        let Ok(mut stream) = stream else {
            continue;
        };
        let text = report
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .to_string();
        // A client that went away is not our problem.
        let _ = stream.write_all(text.as_bytes());
    }
}

/// Ask the daemon for its report. None means that it is not running.
pub fn query() -> Result<Option<String>, String> {
    let mut stream = match UnixStream::connect(socket_path()?) {
        Ok(stream) => stream,
        Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::ConnectionRefused) => {
            return Ok(None);
        }
        Err(e) => return Err(format!("cannot reach mvibesd: {e}")),
    };
    // macOS refuses this once the daemon has answered and hung up. Then
    // there is nothing left to wait for.
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let mut text = String::new();
    stream
        .read_to_string(&mut text)
        .map_err(|e| format!("no answer from mvibesd: {e}"))?;
    Ok(Some(text))
}
