// Changing one setting in the text of the configuration file. Everything
// else in the file, comments and layout included, stays as it was.

use crate::config::split_line;

/// Give a setting a new value, in place if the text already has it and on
/// a new last line if not.
pub fn set(text: &str, setting: &str, value: &str) -> String {
    let mut out = String::new();
    let mut found = false;
    for line in text.split_inclusive('\n') {
        match split_line(line) {
            Some((name, old)) if name == setting => {
                let start = value_start(line, setting);
                out.push_str(&line[..start]);
                out.push_str(value);
                out.push_str(&line[start + old.len()..]);
                found = true;
            }
            _ => out.push_str(line),
        }
    }
    if !found {
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&format!("{setting} {value}\n"));
    }
    out
}

/// Remove the line of a setting, with its comment.
pub fn unset(text: &str, setting: &str) -> String {
    let mut out = String::new();
    for line in text.split_inclusive('\n') {
        match split_line(line) {
            Some((name, _)) if name == setting => {}
            _ => out.push_str(line),
        }
    }
    out
}

// Where the value begins in a line known to hold the setting. Searching
// for the value itself would fail on "button 4 button 4".
fn value_start(line: &str, setting: &str) -> usize {
    let mut rest = line.trim_start();
    for word in setting.split(' ') {
        rest = rest[word.len()..].trim_start();
    }
    line.len() - rest.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "# my mouse\n\
                        \n\
                        \tscroll-pixels   100   # per notch, not 100 lines\n\
                        # button 4 back\n\
                        button  4\tbutton 4 # same\n\
                        button 5  key cmd+#  # hash";

    #[test]
    fn set_changes_only_the_value() {
        let text = set(TEXT, "scroll-pixels", "80");
        let text = set(&text, "button 4", "back");
        let text = set(&text, "button 5", "key cmd+shift+#");
        assert_eq!(
            text,
            "# my mouse\n\
             \n\
             \tscroll-pixels   80   # per notch, not 100 lines\n\
             # button 4 back\n\
             button  4\tback # same\n\
             button 5  key cmd+shift+#  # hash"
        );
    }

    // The last line of TEXT has no newline: the new setting must not end
    // up inside its comment.
    #[test]
    fn set_appends_a_missing_setting() {
        let text = set(TEXT, "scroll-smooth", "yes");
        assert_eq!(text, format!("{TEXT}\nscroll-smooth yes\n"));
        assert_eq!(set("", "button 4", "back"), "button 4 back\n");
    }

    #[test]
    fn unset_removes_only_that_line() {
        let text = unset(TEXT, "button 4");
        assert_eq!(text, TEXT.replace("button  4\tbutton 4 # same\n", ""));
        assert_eq!(unset(TEXT, "scroll-smooth"), TEXT);
    }
}
