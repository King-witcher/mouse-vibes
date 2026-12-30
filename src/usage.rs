// Reports bad usage the Unix way, "progname: message" and a synopsis,
// from the errors of clap, which have a layout of their own.

use std::process::ExitCode;

use clap::Command;
use clap::error::ErrorKind;

/// Print what clap has to say, which may also be the help or the version
/// that the user asked for. Returns the status to exit with.
pub fn report(error: &clap::Error, program: &str, command: &mut Command) -> ExitCode {
    match error.kind() {
        ErrorKind::DisplayHelp | ErrorKind::DisplayVersion => {
            // Fails if the reader has gone away, as in "--help | head".
            let _ = error.print();
            ExitCode::SUCCESS
        }
        // No command given: the help lists them.
        ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand => {
            let _ = error.print();
            ExitCode::from(2)
        }
        _ => {
            eprintln!("{}", complaint(error, program, command));
            ExitCode::from(2)
        }
    }
}

// The text of clap has paragraphs: "error: " and the message, perhaps a
// tip, perhaps "Usage: " and a synopsis, and a pointer to --help.
fn complaint(error: &clap::Error, program: &str, command: &mut Command) -> String {
    let text = error.to_string();
    let first = text.split("\n\n").next().unwrap_or_default();
    let first = first.strip_prefix("error: ").unwrap_or(first);
    // The names of missing arguments are on lines of their own.
    let lines: Vec<&str> = first.lines().map(str::trim).collect();
    let message = lines.join(" ");

    let general = command.render_usage().to_string();
    let usage = text
        .lines()
        .find_map(|line| line.strip_prefix("Usage: "))
        .unwrap_or(general.trim_start_matches("Usage: "));
    format!("{program}: {message}\nusage: {usage}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Arg;

    // An update of clap could change the layout that we take apart.
    #[test]
    fn complaint_has_message_and_synopsis() {
        let mut command = Command::new("prog")
            .arg(Arg::new("file").short('f').value_name("file"))
            .arg(Arg::new("word").required(true));
        let cases = [
            (
                vec!["prog"],
                "prog: the following required arguments were not provided: <word>\n\
                 usage: prog <word>",
            ),
            (
                vec!["prog", "-x"],
                "prog: unexpected argument '-x' found\n\
                 usage: prog [OPTIONS] <word>",
            ),
            // clap gives no synopsis for this one.
            (
                vec!["prog", "-f"],
                "prog: a value is required for '-f <file>' but none was supplied\n\
                 usage: prog [OPTIONS] <word>",
            ),
        ];
        for (args, expected) in cases {
            let error = command.try_get_matches_from_mut(args).unwrap_err();
            assert_eq!(complaint(&error, "prog", &mut command), expected);
        }
    }
}
