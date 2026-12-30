// Finds mouse buttons that macOS itself uses for a system shortcut, such
// as Mission Control on button 4 (System Settings, Desktop & Dock,
// Shortcuts). Such a shortcut can fire besides, or instead of, what
// mvibes does with the button, and nothing on screen tells why.

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_foundation::{NSArray, NSDictionary, NSNumber, NSString, NSUserDefaults, ns_string};

/// Button numbers, counted from 1, in ascending order.
///
/// The format of this preference is not documented. Anything unexpected
/// in it is skipped: this only feeds a warning.
pub fn system_mouse_buttons() -> Vec<u8> {
    let defaults = NSUserDefaults::standardUserDefaults();
    let mut buttons = Vec::new();
    let Some(hotkeys) = defaults
        .persistentDomainForName(ns_string!("com.apple.symbolichotkeys"))
        .and_then(|domain| dictionary(domain.objectForKey(ns_string!("AppleSymbolicHotKeys"))?))
    else {
        return buttons;
    };
    for id in hotkeys.allKeys().to_vec() {
        let Some(button) = id
            .downcast::<NSString>()
            .ok()
            .and_then(|id| dictionary(hotkeys.objectForKey(&id)?))
            .and_then(|hotkey| button_of(&hotkey))
        else {
            continue;
        };
        buttons.push(button);
    }
    buttons.sort_unstable();
    buttons.dedup();
    buttons
}

// { enabled = 1; value = { type = button; parameters = (8, 8, 0); }; }
// The first parameter is a bit mask: 4 is button 3, 8 is button 4.
fn button_of(hotkey: &NSDictionary) -> Option<u8> {
    let enabled = hotkey.objectForKey(ns_string!("enabled"))?;
    if !enabled.downcast::<NSNumber>().ok()?.boolValue() {
        return None;
    }
    let value = dictionary(hotkey.objectForKey(ns_string!("value"))?)?;
    let kind = value.objectForKey(ns_string!("type"))?;
    if kind.downcast::<NSString>().ok()?.to_string() != "button" {
        return None;
    }
    let parameters = value.objectForKey(ns_string!("parameters"))?;
    let parameters = parameters.downcast::<NSArray>().ok()?;
    let mask = parameters.firstObject()?.downcast::<NSNumber>().ok()?;
    let mask = mask.unsignedIntValue();
    if !mask.is_power_of_two() {
        return None;
    }
    u8::try_from(mask.trailing_zeros() + 1).ok()
}

fn dictionary(object: Retained<AnyObject>) -> Option<Retained<NSDictionary>> {
    object.downcast::<NSDictionary>().ok()
}
