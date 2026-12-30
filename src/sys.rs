// The macOS system layer: event taps, posting events, permissions,
// keyboard layouts and signals. All unsafe code of mvibes is here, behind
// functions that are safe to call.

use std::ffi::{c_int, c_void};
use std::ptr::{self, NonNull};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use objc2::MainThreadMarker;
use objc2::rc::autoreleasepool;
use objc2_app_kit::NSWorkspace;
use objc2_core_foundation::{
    CFBoolean, CFData, CFDictionary, CFMachPort, CFRetained, CFRunLoop, CFRunLoopMode,
    CFRunLoopRunResult, CFString, CFType, kCFRunLoopDefaultMode,
};
use objc2_core_graphics::{
    CGEvent, CGEventField, CGEventFlags, CGEventTapLocation, CGEventTapOptions,
    CGEventTapPlacement, CGEventTapProxy, CGEventType, CGMouseButton, CGScrollEventUnit,
};

use crate::config::Shortcut;

/// Marks the events we post, so that we never handle them again.
const MAGIC: i64 = 0x6d76_6962_6573; // "mvibes"

/// Not in Apple's headers. 1 when macOS has already turned the event
/// around: "natural scrolling" is on in System Settings.
const SCROLL_INVERTED: CGEventField = CGEventField(137);

/// NX_SUBTYPE_MOUSE_TOUCH in IOLLEvent.h: a click made on a trackpad.
const SUBTYPE_TOUCH: i64 = 3;

const SIGINT: c_int = 2;
const SIGTERM: c_int = 15;

// Values of UCKeyTranslate, from UnicodeUtilities.h and Events.h.
const KEY_ACTION_DISPLAY: u16 = 3;
const NO_DEAD_KEYS: u32 = 1;
const CMD: u32 = 0x01;
const SHIFT: u32 = 0x02;
const OPTION: u32 = 0x08;

unsafe extern "C" {
    fn signal(signal: c_int, handler: extern "C" fn(c_int)) -> usize;
    fn getuid() -> u32;
}

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    static kAXTrustedCheckOptionPrompt: &'static CFString;
    fn AXIsProcessTrusted() -> u8;
    fn AXIsProcessTrustedWithOptions(options: &CFDictionary<CFString, CFBoolean>) -> u8;
}

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    static kTISPropertyUnicodeKeyLayoutData: &'static CFString;
    fn TISCopyCurrentKeyboardLayoutInputSource() -> Option<NonNull<CFType>>;
    fn TISGetInputSourceProperty(source: &CFType, key: &CFString) -> *const CFData;
    fn LMGetKbdType() -> u8;
    fn UCKeyTranslate(
        layout: *const c_void,
        code: u16,
        action: u16,
        modifiers: u32,
        keyboard_type: u32,
        options: u32,
        dead_keys: *mut u32,
        max_length: usize,
        length: *mut usize,
        text: *mut u16,
    ) -> i32;
}

static TERMINATED: AtomicBool = AtomicBool::new(false);

extern "C" fn on_signal(_signal: c_int) {
    TERMINATED.store(true, Ordering::Relaxed);
}

/// Make SIGTERM and SIGINT set the flag that terminated() reads.
pub fn catch_signals() {
    // SAFETY: the handler only stores to an atomic, which is allowed in a
    // signal handler.
    unsafe {
        signal(SIGTERM, on_signal);
        signal(SIGINT, on_signal);
    }
}

pub fn terminated() -> bool {
    TERMINATED.load(Ordering::Relaxed)
}

/// The number of the user running us.
pub fn user_id() -> u32 {
    // SAFETY: takes no arguments and cannot fail.
    unsafe { getuid() }
}

/// Whether the user granted the Accessibility permission.
pub fn has_permission() -> bool {
    // SAFETY: takes no arguments and may be called at any time.
    unsafe { AXIsProcessTrusted() != 0 }
}

/// Have macOS show its dialog about the Accessibility permission.
pub fn ask_permission() {
    // SAFETY: the constant is set when the framework is loaded, before
    // main, and never changes.
    let prompt = unsafe { kAXTrustedCheckOptionPrompt };
    let options = CFDictionary::from_slices(&[prompt], &[CFBoolean::new(true)]);
    // SAFETY: the option takes a boolean, as given. The call does not wait
    // for the user.
    unsafe { AXIsProcessTrustedWithOptions(&options) };
}

fn run_loop_mode() -> Option<&'static CFRunLoopMode> {
    // SAFETY: a constant of CoreFoundation that never changes.
    unsafe { kCFRunLoopDefaultMode }
}

/// Handle events for the given time.
pub fn run_loop(time: Duration) {
    let result =
        autoreleasepool(|_| CFRunLoop::run_in_mode(run_loop_mode(), time.as_secs_f64(), false));
    // Without a tap there is nothing to wait for and it returns at once.
    if result == CFRunLoopRunResult::Finished {
        thread::sleep(time);
    }
}

/// The kinds of events a tap receives.
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Events {
    pub scroll: bool,
    pub right_button: bool,
    pub other_buttons: bool,
}

impl Events {
    fn mask(self) -> u64 {
        let mut mask = 0;
        if self.scroll {
            mask |= 1 << CGEventType::ScrollWheel.0;
        }
        if self.right_button {
            mask |= 1 << CGEventType::RightMouseDown.0;
            mask |= 1 << CGEventType::RightMouseUp.0;
        }
        if self.other_buttons {
            mask |= 1 << CGEventType::OtherMouseDown.0;
            mask |= 1 << CGEventType::OtherMouseUp.0;
        }
        mask
    }
}

pub enum Input<'a> {
    Wheel(Wheel),
    Button(ButtonEvent<'a>),
}

/// One event of a notched wheel. Never comes from a trackpad.
pub struct Wheel {
    /// Whole lines, for the log.
    pub lines: i64,
    /// The same with its fraction: a slow notch may be less than a line.
    pub exact_lines: f64,
    pub horizontal: bool,
    /// Cmd, shift, ctrl or option is held.
    pub modifier: bool,
    /// The deltas are already turned around for natural scrolling.
    pub natural: bool,
}

pub struct ButtonEvent<'a> {
    /// Counted from 1 (left).
    pub number: u8,
    pub down: bool,
    event: &'a CGEvent,
}

pub enum Verdict {
    Pass,
    Swallow,
}

/// Fn, not FnMut: should an event ever arrive while another is being
/// handled, there is no exclusive reference to break.
type Handler = Box<dyn Fn(Input) -> Verdict>;

/// Receives mouse events before anyone else, for as long as it exists.
/// The handler must not drop its own tap.
pub struct Tap {
    port: CFRetained<CFMachPort>,
    /// Owned; freed on drop. A raw pointer because the callback uses it too.
    handler: *mut Handler,
}

impl Tap {
    /// The handler is called from run_loop() on this thread. None if macOS
    /// refuses, normally for lack of permission.
    pub fn new(events: Events, handler: Handler) -> Option<Tap> {
        let handler = Box::into_raw(Box::new(handler));
        // SAFETY: the callback has the required signature, and what the
        // pointer refers to lives until the tap is gone.
        let port = unsafe {
            CGEvent::tap_create(
                CGEventTapLocation::HIDEventTap,
                CGEventTapPlacement::HeadInsertEventTap,
                CGEventTapOptions::Default,
                events.mask(),
                Some(callback),
                handler.cast(),
            )
        };
        let Some(port) = port else {
            // SAFETY: no tap was created, so the pointer from into_raw
            // above is ours alone.
            drop(unsafe { Box::from_raw(handler) });
            return None;
        };
        // From here on, dropping the tap cleans up.
        let tap = Tap { port, handler };
        let source = CFMachPort::new_run_loop_source(None, Some(&tap.port), 0)?;
        CFRunLoop::current()?.add_source(Some(&source), run_loop_mode());
        Some(tap)
    }

    /// macOS switches a tap off when it was too slow to answer. Switch it
    /// on again.
    pub fn keep_enabled(&self) {
        if !CGEvent::tap_is_enabled(&self.port) {
            CGEvent::tap_enable(&self.port, true);
        }
    }
}

impl Drop for Tap {
    fn drop(&mut self) {
        CGEvent::tap_enable(&self.port, false);
        // Also takes the source out of the run loop.
        self.port.invalidate();
        // SAFETY: the pointer came from Box::into_raw. The callback runs
        // only from this thread's run loop, which no longer has the source.
        drop(unsafe { Box::from_raw(self.handler) });
    }
}

unsafe extern "C-unwind" fn callback(
    _proxy: CGEventTapProxy,
    kind: CGEventType,
    event: NonNull<CGEvent>,
    handler: *mut c_void,
) -> *mut CGEvent {
    let button_down = match kind {
        CGEventType::ScrollWheel => None,
        CGEventType::RightMouseDown | CGEventType::OtherMouseDown => Some(true),
        CGEventType::RightMouseUp | CGEventType::OtherMouseUp => Some(false),
        // The tap was disabled. The main loop enables it again, after
        // checking that we still have the permission: a tap without it can
        // freeze all input.
        _ => return event.as_ptr(),
    };
    // SAFETY: the event is valid until the callback returns.
    let cg_event = unsafe { event.as_ref() };
    let input = match button_down {
        None => read_wheel(cg_event).map(Input::Wheel),
        Some(down) => read_button(cg_event, down).map(Input::Button),
    };
    let Some(input) = input else {
        return event.as_ptr();
    };
    // SAFETY: Tap::new passed this pointer, and Tap keeps it alive for as
    // long as the callback can run. It is only ever shared.
    let handler = unsafe { &*handler.cast::<Handler>() };
    match handler(input) {
        Verdict::Pass => event.as_ptr(),
        Verdict::Swallow => ptr::null_mut(),
    }
}

// None for events that are not ours to touch: from a trackpad, or posted
// by ourselves.
fn read_wheel(event: &CGEvent) -> Option<Wheel> {
    if field(event, CGEventField::EventSourceUserData) == MAGIC
        || field(event, CGEventField::ScrollWheelEventIsContinuous) != 0
        || field(event, CGEventField::ScrollWheelEventScrollPhase) != 0
        || field(event, CGEventField::ScrollWheelEventMomentumPhase) != 0
    {
        return None;
    }
    let modifiers = CGEventFlags::MaskCommand
        | CGEventFlags::MaskShift
        | CGEventFlags::MaskControl
        | CGEventFlags::MaskAlternate;
    Some(Wheel {
        lines: field(event, CGEventField::ScrollWheelEventDeltaAxis1),
        exact_lines: CGEvent::double_value_field(
            Some(event),
            CGEventField::ScrollWheelEventFixedPtDeltaAxis1,
        ),
        horizontal: field(event, CGEventField::ScrollWheelEventDeltaAxis2) != 0
            || field(event, CGEventField::ScrollWheelEventPointDeltaAxis2) != 0,
        modifier: CGEvent::flags(Some(event)).intersects(modifiers),
        natural: field(event, SCROLL_INVERTED) != 0,
    })
}

// None as in read_wheel. A two-finger click looks like button 2.
fn read_button(event: &CGEvent, down: bool) -> Option<ButtonEvent<'_>> {
    if field(event, CGEventField::EventSourceUserData) == MAGIC
        || field(event, CGEventField::MouseEventSubtype) == SUBTYPE_TOUCH
    {
        return None;
    }
    let number = field(event, CGEventField::MouseEventButtonNumber) + 1;
    Some(ButtonEvent {
        number: u8::try_from(number).ok()?,
        down,
        event,
    })
}

fn field(event: &CGEvent, field: CGEventField) -> i64 {
    CGEvent::integer_value_field(Some(event), field)
}

fn post(event: &CGEvent) {
    CGEvent::set_integer_value_field(Some(event), CGEventField::EventSourceUserData, MAGIC);
    CGEvent::post(CGEventTapLocation::SessionEventTap, Some(event));
}

/// Scroll vertically. False if macOS cannot create the event.
pub fn post_scroll(pixels: i32) -> bool {
    let event = CGEvent::new_scroll_wheel_event2(None, CGScrollEventUnit::Pixel, 1, pixels, 0, 0);
    let Some(event) = event else {
        return false;
    };
    post(&event);
    true
}

/// Repeat a button event as if it came from button `number`. False if
/// macOS cannot create the event.
pub fn post_button(original: &ButtonEvent, number: u8) -> bool {
    let Some(event) = new_button_event(original.event, number, original.down) else {
        return false;
    };
    CGEvent::set_flags(Some(&event), CGEvent::flags(Some(original.event)));
    CGEvent::set_integer_value_field(
        Some(&event),
        CGEventField::MouseEventClickState,
        field(original.event, CGEventField::MouseEventClickState),
    );
    post(&event);
    true
}

/// Release button `number` where the pointer is now.
pub fn release_button(number: u8) {
    // An event made from nothing has the current position.
    let Some(here) = CGEvent::new(None) else {
        return;
    };
    if let Some(event) = new_button_event(&here, number, false) {
        post(&event);
    }
}

// An event of button `number` in the same place as another event.
fn new_button_event(place: &CGEvent, number: u8, down: bool) -> Option<CFRetained<CGEvent>> {
    let kind = match (number, down) {
        (1, true) => CGEventType::LeftMouseDown,
        (1, false) => CGEventType::LeftMouseUp,
        (2, true) => CGEventType::RightMouseDown,
        (2, false) => CGEventType::RightMouseUp,
        (_, true) => CGEventType::OtherMouseDown,
        (_, false) => CGEventType::OtherMouseUp,
    };
    let location = CGEvent::location(Some(place));
    let button = CGMouseButton(u32::from(number) - 1);
    CGEvent::new_mouse_event(None, kind, location, button)
}

/// Press and release the key `code` with the modifiers of the shortcut;
/// its own key is not looked at. False if macOS cannot create the events.
pub fn post_key(code: u16, shortcut: &Shortcut) -> bool {
    // Both are created before either is posted, so a key never stays down.
    let down = CGEvent::new_keyboard_event(None, code, true);
    let up = CGEvent::new_keyboard_event(None, code, false);
    let (Some(down), Some(up)) = (down, up) else {
        return false;
    };
    for event in [down, up] {
        // macOS has set flags for arrow and function keys, without which
        // system shortcuts such as ctrl+up do not work. Add to them.
        let mut flags = CGEvent::flags(Some(&event));
        if shortcut.cmd {
            flags |= CGEventFlags::MaskCommand;
        }
        if shortcut.shift {
            flags |= CGEventFlags::MaskShift;
        }
        if shortcut.ctrl {
            flags |= CGEventFlags::MaskControl;
        }
        if shortcut.option {
            flags |= CGEventFlags::MaskAlternate;
        }
        CGEvent::set_flags(Some(&event), flags);
        post(&event);
    }
    true
}

/// Bundle identifier of the application that receives the keyboard.
pub fn frontmost_app() -> Option<String> {
    let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
    Some(app.bundleIdentifier()?.to_string())
}

/// A key, and what must be held with it to type some character.
pub struct LayoutKey {
    pub code: u16,
    pub shift: bool,
    pub option: bool,
}

/// Find the key that types `c` in the current keyboard layout, for a
/// shortcut with or without cmd. Only works on the main thread.
pub fn find_key(c: char, cmd: bool) -> Option<LayoutKey> {
    // The input source functions may only be called there.
    MainThreadMarker::new()?;
    // SAFETY: we are on the main thread. The name says "Copy", so the
    // reference is ours to release, which CFRetained does.
    let source = unsafe { CFRetained::from_raw(TISCopyCurrentKeyboardLayoutInputSource()?) };
    // SAFETY: as above; the property is a CFData or null, and it lives as
    // long as the source.
    let data =
        unsafe { TISGetInputSourceProperty(&source, kTISPropertyUnicodeKeyLayoutData).as_ref()? };
    // Some layouts change while cmd is held: Russian then types Latin
    // letters. Only the plain key is looked up that way, because with cmd
    // most layouts ignore shift, and "+" would not be found.
    let first = if cmd { CMD } else { 0 };
    for modifiers in [first, 0, SHIFT, OPTION, SHIFT | OPTION] {
        for code in 0..128 {
            if !is_keypad(code) && types(data, code, modifiers, c) {
                return Some(LayoutKey {
                    code,
                    shift: modifiers & SHIFT != 0,
                    option: modifiers & OPTION != 0,
                });
            }
        }
    }
    None
}

// Shortcuts expect the main keys: "+" is shift+= and not the keypad's.
fn is_keypad(code: u16) -> bool {
    matches!(code, 65..=92 | 95)
}

fn types(layout: &CFData, code: u16, modifiers: u32, c: char) -> bool {
    let mut dead_keys = 0;
    let mut text = [0u16; 4];
    let mut length = 0;
    // SAFETY: the data is a keyboard layout and is not changed by the call.
    // The other pointers are to locals, and max_length is the size of text.
    let error = unsafe {
        UCKeyTranslate(
            layout.byte_ptr().cast(),
            code,
            KEY_ACTION_DISPLAY,
            modifiers,
            u32::from(LMGetKbdType()),
            NO_DEAD_KEYS,
            &mut dead_keys,
            text.len(),
            &mut length,
            text.as_mut_ptr(),
        )
    };
    error == 0 && text.get(..length) == Some(&*c.encode_utf16(&mut [0; 2]))
}
