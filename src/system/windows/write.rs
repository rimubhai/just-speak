//! Writing where the cursor is, as if it was typed.

use std::{
    sync::mpsc::{Sender, channel, sync_channel},
    thread,
    time::Duration,
};

use windows::Win32::{
    System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx},
    UI::Accessibility::{CUIAutomation, IUIAutomation},
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP,
    KEYEVENTF_UNICODE, SendInput, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_RSHIFT,
};

fn event(key: u16, unit: u16, flags: u32) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                wScan: unit,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn send(events: &[INPUT]) {
    // SAFETY: the list and its size are right.
    unsafe {
        SendInput(
            events.len() as u32,
            events.as_ptr(),
            size_of::<INPUT>() as i32,
        )
    };
}

/// These keys count as let go, whatever the hand does. First a key that no
/// program knows: else Windows opens Start for its own key.
pub fn let_go(held: &[u16]) {
    const NOTHING: u16 = 0xE8;
    let mut events = vec![event(NOTHING, 0, 0), event(NOTHING, 0, KEYEVENTF_KEYUP)];
    for key in held {
        // Those on the right side are extended keys, and both Windows keys.
        let more = if matches!(*key, VK_LCONTROL | VK_LMENU | VK_LSHIFT | VK_RSHIFT) {
            0
        } else {
            KEYEVENTF_EXTENDEDKEY
        };
        events.push(event(*key, 0, KEYEVENTF_KEYUP | more));
    }
    send(&events);
}

/// Writes in the right order, on a thread of its own.
pub struct Writer(Sender<String>);

impl Writer {
    pub fn new() -> Self {
        let (out, words) = channel::<String>();
        thread::spawn(move || {
            for words in words {
                for letter in words.chars() {
                    key(letter);
                    // Some apps lose letters that come all at once.
                    thread::sleep(Duration::from_millis(1));
                }
            }
        });
        Self(out)
    }

    pub fn write(&self, words: String) {
        let _ = self.0.send(words);
    }
}

fn key(letter: char) {
    let mut units = [0; 2];
    let events: Vec<INPUT> = letter
        .encode_utf16(&mut units)
        .iter()
        .flat_map(|unit| {
            [KEYEVENTF_UNICODE, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP]
                .map(|flags| event(0, *unit, flags))
        })
        .collect();
    send(&events);
}

/// Whether a password field has the keyboard. An app that does not answer
/// soon counts as no.
pub fn secret() -> bool {
    let (tell, told) = sync_channel(1);
    thread::spawn(move || {
        // SAFETY: plain calls; COM is made ready on this thread first.
        let is = unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
                .and_then(|all| all.GetFocusedElement()?.CurrentIsPassword())
        };
        let _ = tell.send(is.is_ok_and(|is| is.as_bool()));
    });
    told.recv_timeout(Duration::from_millis(250))
        .unwrap_or(false)
}
