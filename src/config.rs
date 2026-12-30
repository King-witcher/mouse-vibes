// The configuration file: one setting per line, "#" starts a comment.
// The format is described in mvibes.conf(5).

use std::collections::BTreeMap;
use std::env;
use std::fmt;
use std::path::PathBuf;

/// Written when the user starts from nothing.
pub const SAMPLE: &str = include_str!("../mvibes.conf.sample");

const MAX_PIXELS: u32 = 1000;
const MAX_BUTTON: u8 = 32; // CoreGraphics knows no more

/// What the user asked for. A setting left out keeps macOS behaviour, so
/// the default value changes nothing.
#[derive(Debug, Default, PartialEq)]
pub struct Config {
    pub scroll_direction: Option<Direction>,
    pub scroll_smooth: bool,
    /// Fixed distance per wheel notch. None: as far as macOS says.
    pub scroll_pixels: Option<u32>,
    /// Keyed by button number, counted from 1 (left). Never holds 1.
    pub buttons: BTreeMap<u8, Action>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Direction {
    Natural,
    Traditional,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Back,
    Forward,
    Key(Shortcut),
    Button(u8),
    None,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shortcut {
    pub cmd: bool,
    pub shift: bool,
    pub ctrl: bool,
    pub option: bool,
    pub key: Key,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    /// A character; which key types it depends on the keyboard layout.
    Char(char),
    /// A virtual key code that is the same in every layout.
    Code(u16),
}

#[derive(Debug, PartialEq)]
pub struct Error {
    pub line: usize,
    pub message: String,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}: {}", self.line, self.message)
    }
}

/// ~/.config/mvibes/mvibes.conf, or None without a home directory.
pub fn default_path() -> Option<PathBuf> {
    Some(env::home_dir()?.join(".config/mvibes/mvibes.conf"))
}

/// Split a line into setting and value, without the comment. The button
/// number belongs to the setting: "button 4 back" is ("button 4", "back").
/// Returns None for a line that sets nothing.
pub fn split_line(line: &str) -> Option<(String, &str)> {
    let (keyword, rest) = split_word(strip_comment(line).trim())?;
    if keyword != "button" {
        return Some((keyword.to_string(), rest));
    }
    let (number, value) = split_word(rest).unwrap_or(("", ""));
    Some((format!("button {number}"), value))
}

/// Parse a whole file. Reports every bad line, not just the first.
pub fn parse(text: &str) -> Result<Config, Vec<Error>> {
    let mut config = Config::default();
    let mut errors = Vec::new();
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();

    for (i, line) in text.lines().enumerate() {
        let number = i + 1;
        let Some((setting, value)) = split_line(line) else {
            continue;
        };
        if let Err(message) = apply(&mut config, &setting, value) {
            errors.push(Error {
                line: number,
                message,
            });
        } else if let Some(first) = seen.insert(setting.clone(), number) {
            errors.push(Error {
                line: number,
                message: format!("{setting} is already set on line {first}"),
            });
        }
    }

    if errors.is_empty() {
        Ok(config)
    } else {
        Err(errors)
    }
}

fn apply(config: &mut Config, setting: &str, value: &str) -> Result<(), String> {
    match setting {
        "scroll-direction" => {
            config.scroll_direction = Some(match value {
                "natural" => Direction::Natural,
                "traditional" => Direction::Traditional,
                _ => return Err(format!("{setting} must be natural or traditional")),
            });
        }
        "scroll-smooth" => {
            config.scroll_smooth = match value {
                "yes" => true,
                "no" => false,
                _ => return Err(format!("{setting} must be yes or no")),
            };
        }
        "scroll-pixels" => match value.parse() {
            Ok(n) if (1..=MAX_PIXELS).contains(&n) => config.scroll_pixels = Some(n),
            _ => {
                return Err(format!("{setting} must be a number from 1 to {MAX_PIXELS}"));
            }
        },
        _ => {
            let Some(number) = setting.strip_prefix("button ") else {
                return Err(unknown_setting(setting));
            };
            let number = parse_button(number)?;
            if number == 1 {
                return Err("button 1 cannot be changed: you need it to click".to_string());
            }
            config.buttons.insert(number, parse_action(value)?);
        }
    }
    Ok(())
}

pub fn unknown_setting(name: &str) -> String {
    format!("unknown setting \"{name}\" (see \"mvibesctl set --help\")")
}

fn parse_button(word: &str) -> Result<u8, String> {
    // Only the plain spelling: "04" would hide a duplicate of "4".
    match word.parse() {
        Ok(n) if (1..=MAX_BUTTON).contains(&n) && word == n.to_string() => Ok(n),
        _ => Err(format!("button number must be from 1 to {MAX_BUTTON}")),
    }
}

fn parse_action(value: &str) -> Result<Action, String> {
    let (word, rest) = split_word(value).unwrap_or(("", ""));
    match (word, rest) {
        ("back", "") => Ok(Action::Back),
        ("forward", "") => Ok(Action::Forward),
        ("none", "") => Ok(Action::None),
        ("button", n) => Ok(Action::Button(parse_button(n)?)),
        ("key", keys) => Ok(Action::Key(parse_shortcut(keys)?)),
        _ => Err("button action must be back, forward, key, button or none".to_string()),
    }
}

/// Parse "cmd+shift+]". The key comes last and may itself be "+".
fn parse_shortcut(text: &str) -> Result<Shortcut, String> {
    let mut shortcut = Shortcut {
        cmd: false,
        shift: false,
        ctrl: false,
        option: false,
        key: Key::Code(0),
    };
    let mut name = text;
    while let Some((modifier, rest)) = name.split_once('+') {
        if modifier.is_empty() || rest.is_empty() {
            break;
        }
        match modifier {
            "cmd" => shortcut.cmd = true,
            "shift" => shortcut.shift = true,
            "ctrl" => shortcut.ctrl = true,
            "option" => shortcut.option = true,
            _ => {
                return Err(format!(
                    "unknown modifier \"{modifier}\": use cmd, shift, ctrl or option"
                ));
            }
        }
        name = rest;
    }

    let mut chars = name.chars();
    shortcut.key = match (chars.next(), chars.next()) {
        (Some(c), None) => Key::Char(c.to_lowercase().next().unwrap_or(c)),
        _ => Key::Code(key_code(name).ok_or(format!("unknown key \"{name}\""))?),
    };
    Ok(shortcut)
}

// Virtual key codes from HIToolbox/Events.h.
fn key_code(name: &str) -> Option<u16> {
    Some(match name {
        "return" => 36,
        "tab" => 48,
        "space" => 49,
        "delete" => 51,
        "escape" => 53,
        "home" => 115,
        "pageup" => 116,
        "end" => 119,
        "pagedown" => 121,
        "left" => 123,
        "right" => 124,
        "down" => 125,
        "up" => 126,
        "f1" => 122,
        "f2" => 120,
        "f3" => 99,
        "f4" => 118,
        "f5" => 96,
        "f6" => 97,
        "f7" => 98,
        "f8" => 100,
        "f9" => 101,
        "f10" => 109,
        "f11" => 103,
        "f12" => 111,
        _ => return None,
    })
}

// A "#" inside a word is not a comment, so that "key cmd+#" works.
fn strip_comment(line: &str) -> &str {
    let mut after_space = true;
    for (i, c) in line.char_indices() {
        if c == '#' && after_space {
            return &line[..i];
        }
        after_space = c.is_whitespace();
    }
    line
}

// First word and the trimmed rest, or None if there is no word.
fn split_word(text: &str) -> Option<(&str, &str)> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let end = text.find(char::is_whitespace).unwrap_or(text.len());
    Some((&text[..end], text[end..].trim()))
}

#[cfg(test)]
mod tests {
    use super::*;

    // The sample is what a new user gets; a typo in it would greet them
    // with an error.
    #[test]
    fn sample_is_valid() {
        let config = parse(SAMPLE).expect("sample parses");
        assert_eq!(config.scroll_direction, Some(Direction::Natural));
        assert_eq!(config.scroll_pixels, Some(100));
        assert_eq!(config.buttons[&4], Action::Back);
    }

    // Nobody would notice a broken example until they enable it.
    #[test]
    fn sample_examples_are_valid() {
        let examples = SAMPLE
            .lines()
            .filter_map(|line| line.strip_prefix('#'))
            .filter(|line| line.starts_with(|c: char| c.is_alphabetic()));
        for example in examples {
            assert!(parse(example).is_ok(), "{example}");
        }
    }

    #[test]
    fn reports_every_bad_line() {
        let text = "scroll-sped 3\n\
                    \n\
                    scroll-pixels 0\n\
                    button 1 back\n\
                    button 4 back\n\
                    button  4  forward # again\n\
                    button 5\n\
                    button 04 none\n\
                    scroll-smooth yes\n";
        let errors = parse(text).unwrap_err();
        let lines: Vec<usize> = errors.iter().map(|e| e.line).collect();
        assert_eq!(lines, [1, 3, 4, 6, 7, 8]);
    }

    // "+" and "#" are both syntax and keys a user may want.
    #[test]
    fn shortcuts_with_awkward_keys() {
        let key = |line: &str| match parse(line).expect(line).buttons[&4] {
            Action::Key(shortcut) => shortcut,
            other => panic!("{other:?}"),
        };
        let plus = key("button 4 key cmd++");
        assert!(plus.cmd);
        assert_eq!(plus.key, Key::Char('+'));
        assert_eq!(key("button 4 key +").key, Key::Char('+'));
        assert_eq!(key("button 4 key cmd+# # comment").key, Key::Char('#'));
        assert_eq!(key("button 4 key ctrl+up").key, Key::Code(126));
        // A capital would add shift to the shortcut.
        assert_eq!(key("button 4 key cmd+Ç").key, Key::Char('ç'));
        for bad in ["key", "key cmd+", "key cmd", "key hyper+a", "key cmd+upp"] {
            assert!(parse(&format!("button 4 {bad}")).is_err(), "{bad}");
        }
    }
}
