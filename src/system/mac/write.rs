//! Writing where the cursor is, as if it was typed.

use std::{
    sync::mpsc::{Sender, channel},
    thread,
    time::Duration,
};

use objc2_app_kit::NSEvent;
use objc2_core_foundation::{CFBoolean, CFDictionary, CFString, CFType};
use objc2_core_graphics::{
    CGEvent, CGEventField, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation,
};

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> u8;
    fn AXIsProcessTrustedWithOptions(options: *const CFDictionary<CFString, CFType>) -> u8;
}

pub fn allowed() -> bool {
    // SAFETY: a plain question.
    unsafe { AXIsProcessTrusted() != 0 }
}

/// macOS shows its own question, and puts Just Speak in the list.
pub fn ask() {
    let ask = CFString::from_static_str("AXTrustedCheckOptionPrompt");
    let yes: &CFType = CFBoolean::new(true);
    let options = CFDictionary::from_slices(&[&*ask], &[yes]);
    // SAFETY: the options live through the call.
    unsafe { AXIsProcessTrustedWithOptions(&*options) };
}

/// On each event Just Speak sends, to know it again.
const MARK: i64 = 0x4a53_706b;

pub fn is_ours(event: &NSEvent) -> bool {
    event.CGEvent().is_some_and(|event| {
        CGEvent::integer_value_field(Some(&event), CGEventField::EventSourceUserData) == MARK
    })
}

/// Writes in the right order, on a thread of its own.
pub struct Writer(Sender<String>);

impl Writer {
    pub fn new() -> Self {
        let (out, words) = channel::<String>();
        thread::spawn(move || {
            // A keyboard of its own: the keys the user holds are not on it.
            let own = CGEventSource::new(CGEventSourceStateID::Private);
            for words in words {
                for letter in words.chars() {
                    key(own.as_deref(), letter);
                    // Some apps lose letters that come all at once.
                    thread::sleep(Duration::from_micros(1500));
                }
            }
        });
        Self(out)
    }

    pub fn write(&self, words: String) {
        let _ = self.0.send(words);
    }
}

fn key(own: Option<&CGEventSource>, letter: char) {
    let mut units = [0; 2];
    let units = letter.encode_utf16(&mut units);
    for down in [true, false] {
        let Some(event) = CGEvent::new_keyboard_event(own, 0, down) else {
            return;
        };
        CGEvent::set_flags(Some(&event), CGEventFlags::empty());
        CGEvent::set_integer_value_field(Some(&event), CGEventField::EventSourceUserData, MARK);
        // SAFETY: the length is that of the units passed.
        unsafe {
            CGEvent::keyboard_set_unicode_string(Some(&event), units.len() as _, units.as_ptr());
        }
        // Behind the real keyboard's place, so its held keys stay as they are.
        CGEvent::post(CGEventTapLocation::SessionEventTap, Some(&event));
    }
}
