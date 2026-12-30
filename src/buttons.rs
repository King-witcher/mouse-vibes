// What happens to a mouse button: pass it through, swallow it, or send
// another button or a keyboard shortcut in its place.

use std::collections::BTreeMap;

use crate::config::{Action, Key, Shortcut};
use crate::sys::{self, ButtonEvent, Verdict};

/// Applications that ignore mouse buttons 4 and 5 but have cmd+[ and
/// cmd+] for back and forward. Everywhere else, games included, the
/// buttons themselves work.
const SHORTCUT_APPS: &[&str] = &["com.apple.Safari", "com.apple.finder"];

/// What a button press was turned into.
#[derive(Clone, Copy)]
enum Press {
    Swallowed,
    Button(u8),
}

/// The buttons now held down whose press did not pass through. The
/// release must match the press, even if the frontmost application or the
/// config changed in between.
#[derive(Default)]
pub struct Buttons {
    held: BTreeMap<u8, Press>,
}

impl Buttons {
    pub fn held(&self) -> impl Iterator<Item = u8> {
        self.held.keys().copied()
    }

    pub fn forget(&mut self) {
        self.held.clear();
    }

    /// Let go of the buttons we pressed. For when we stop: the user's own
    /// release would be of another button and leave ours down.
    pub fn release(&mut self) {
        for press in self.held.values() {
            if let Press::Button(number) = press {
                sys::release_button(*number);
            }
        }
        self.forget();
    }

    /// Err means that the action failed; the event must pass through.
    pub fn handle(
        &mut self,
        event: &ButtonEvent,
        action: Option<Action>,
    ) -> Result<Verdict, String> {
        let before = self.held.remove(&event.number);
        let press = if event.down {
            match action {
                Some(action) => start(event, action)?,
                None => None,
            }
        } else {
            before
        };
        let Some(press) = press else {
            return Ok(Verdict::Pass);
        };
        if let Press::Button(number) = press
            && !sys::post_button(event, number)
        {
            return Err(format!("cannot send button {number}"));
        }
        if event.down {
            self.held.insert(event.number, press);
        }
        Ok(Verdict::Swallow)
    }
}

// Decide what a press becomes, and send the shortcut if it is one. None
// leaves the button as it is.
fn start(event: &ButtonEvent, action: Action) -> Result<Option<Press>, String> {
    let (key, button) = match action {
        Action::None => return Ok(Some(Press::Swallowed)),
        Action::Key(shortcut) => {
            send(shortcut)?;
            return Ok(Some(Press::Swallowed));
        }
        Action::Button(number) => return Ok(other_button(event, number)),
        Action::Back => ('[', 4),
        Action::Forward => (']', 5),
    };
    let app = sys::frontmost_app().unwrap_or_default();
    if !SHORTCUT_APPS.contains(&app.as_str()) {
        return Ok(other_button(event, button));
    }
    send(Shortcut {
        cmd: true,
        shift: false,
        ctrl: false,
        option: false,
        key: Key::Char(key),
    })?;
    Ok(Some(Press::Swallowed))
}

fn other_button(event: &ButtonEvent, number: u8) -> Option<Press> {
    if number == event.number {
        None
    } else {
        Some(Press::Button(number))
    }
}

fn send(mut shortcut: Shortcut) -> Result<(), String> {
    let code = match shortcut.key {
        Key::Code(code) => code,
        Key::Char(c) => {
            let key = sys::find_key(c, shortcut.cmd)
                .ok_or_else(|| format!("no key types \"{c}\" in the current keyboard layout"))?;
            shortcut.shift |= key.shift;
            shortcut.option |= key.option;
            key.code
        }
    };
    if !sys::post_key(code, &shortcut) {
        return Err("cannot send a keyboard shortcut".to_string());
    }
    Ok(())
}
