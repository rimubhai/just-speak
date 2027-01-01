//! Sees the user's own keys, on a thread that does nothing else: Windows
//! drops a watcher that is slow. Only "a key of the shortcut", "Escape" or
//! "another key" is passed on, never which one.

use std::{
    ptr::{null, null_mut},
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicIsize, AtomicU16, Ordering},
        mpsc::sync_channel,
    },
    thread,
};

use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Input::KeyboardAndMouse::{
            GetAsyncKeyState, VIRTUAL_KEY, VK_ESCAPE, VK_LBUTTON, VK_LCONTROL, VK_LMENU, VK_LSHIFT,
            VK_LWIN, VK_RBUTTON, VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_RWIN,
        },
        WindowsAndMessaging::{
            CallNextHookEx, GetMessageW, HC_ACTION, KBDLLHOOKSTRUCT, LLKHF_EXTENDED,
            LLKHF_INJECTED, MSG, PostMessageW, SetWindowsHookExW, WH_KEYBOARD_LL, WM_KEYDOWN,
            WM_SYSKEYDOWN,
        },
    },
};

use crate::shortcut::{KEY, Shortcut};

static WINDOW: AtomicIsize = AtomicIsize::new(0);

/// The keys that are held with others, in the order of `Shortcut`'s bits.
const OURS: [VIRTUAL_KEY; 8] = [
    VK_LCONTROL,
    VK_RCONTROL,
    VK_LMENU,
    VK_RMENU,
    VK_LSHIFT,
    VK_RSHIFT,
    VK_LWIN,
    VK_RWIN,
];
/// Which of them the hand holds, one bit each, and `KEY`.
static HAND: AtomicU16 = AtomicU16::new(0);
/// Windows was told that they are let go, while the hand still holds them.
static LIFTED: AtomicBool = AtomicBool::new(false);
/// The shortcut, while the keys belong to Just Speak.
static SHORTCUT: Mutex<Option<Shortcut>> = Mutex::new(None);

pub fn choose(keys: Option<Shortcut>) {
    let mut now = SHORTCUT.lock().unwrap_or_else(|e| e.into_inner());
    if *now != keys {
        *now = keys;
        HAND.fetch_and(!KEY, Ordering::Relaxed);
    }
}

unsafe extern "system" fn key(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // SAFETY: Windows gives this for this kind of watcher.
        let key = unsafe { &*(l as *const KBDLLHOOKSTRUCT) };
        if key.flags & LLKHF_INJECTED == 0 && passed(key, w as u32) {
            return 1;
        }
    }
    // SAFETY: the values Windows gave: every other key goes on to its app.
    unsafe { CallNextHookEx(null_mut(), code, w, l) }
}

/// Tells our window. Gives whether no program may see this key.
fn passed(key: &KBDLLHOOKSTRUCT, what: u32) -> bool {
    let goes_down = matches!(what, WM_KEYDOWN | WM_SYSKEYDOWN);
    let tell = |what, more| {
        let window = WINDOW.load(Ordering::Relaxed) as HWND;
        // SAFETY: it only leaves a message at our own window.
        unsafe { PostMessageW(window, what, more, 0) };
    };
    if let Some(place) = OURS.iter().position(|one| u32::from(*one) == key.vkCode) {
        let bit = 1 << place;
        let before = if goes_down {
            HAND.fetch_or(bit, Ordering::Relaxed)
        } else {
            HAND.fetch_and(!bit, Ordering::Relaxed)
        };
        // A held key says so again and again: that would press it anew.
        if goes_down && before & bit != 0 && LIFTED.load(Ordering::Relaxed) {
            return true;
        }
        tell(super::KEYS, 0);
        return false;
    }
    let shortcut = *SHORTCUT.lock().unwrap_or_else(|e| e.into_inner());
    let own = shortcut.filter(|one| {
        one.code().map(u32::from) == Some(key.scanCode) && key.flags & LLKHF_EXTENDED == 0
    });
    if let Some(keys) = own {
        if !goes_down {
            // Whoever saw it go down also sees it come up.
            let before = HAND.fetch_and(!KEY, Ordering::Relaxed);
            tell(super::KEYS, 0);
            return before & KEY != 0;
        }
        let again = HAND.load(Ordering::Relaxed) & KEY != 0;
        if again || keys.held(holds() | KEY) {
            HAND.fetch_or(KEY, Ordering::Relaxed);
            tell(super::KEYS, 0);
            return true;
        }
    }
    if goes_down {
        let escape = key.vkCode == u32::from(VK_ESCAPE);
        tell(super::OTHER, usize::from(escape));
    }
    false
}

pub fn watch(window: HWND) -> bool {
    WINDOW.store(window as isize, Ordering::Relaxed);
    let (tell, told) = sync_channel(1);
    thread::spawn(move || {
        // SAFETY: the function lives as long as the program; the message is
        // owned.
        unsafe {
            let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(key), GetModuleHandleW(null()), 0);
            let _ = tell.send(!hook.is_null());
            let mut message: MSG = std::mem::zeroed();
            while !hook.is_null() && GetMessageW(&mut message, null_mut(), 0, 0) > 0 {}
        }
    });
    told.recv().unwrap_or(false)
}

pub fn down(key: VIRTUAL_KEY) -> bool {
    // SAFETY: a plain question.
    unsafe { GetAsyncKeyState(key.into()) < 0 }
}

pub fn clicks() -> bool {
    down(VK_LBUTTON) || down(VK_RBUTTON)
}

/// Which of our keys the hand holds. Until they are lifted Windows is asked,
/// as a letting go can be missed while the screen is locked.
fn holds() -> u16 {
    let hand = HAND.load(Ordering::Relaxed);
    if LIFTED.load(Ordering::Relaxed) {
        hand
    } else {
        hand & KEY | asked()
    }
}

/// What Windows says is held.
fn asked() -> u16 {
    let keys = OURS.iter().enumerate();
    keys.filter(|(_, key)| down(**key))
        .fold(0, |all, (place, _)| all | 1 << place)
}

/// From now on what is written is not made into shortcuts, though the hand
/// still holds the keys. It ends when they are all let go.
pub fn lift() {
    let bits = asked();
    HAND.store(HAND.load(Ordering::Relaxed) & KEY | bits, Ordering::Relaxed);
    LIFTED.store(true, Ordering::Relaxed);
    let held = OURS.iter().enumerate();
    let held = held.filter(|(place, _)| bits & 1 << place != 0);
    let held: Vec<_> = held.map(|(_, key)| *key).collect();
    super::write::let_go(&held);
}

/// Whether the keys of the shortcut are down, and no other such key.
pub fn shortcut_down(keys: &Shortcut) -> bool {
    let hand = holds();
    if hand & !KEY == 0 {
        LIFTED.store(false, Ordering::Relaxed);
    }
    keys.held(hand)
}

/// Whether the Windows key or Alt is held: pressed alone, they open Start or
/// a menu.
pub fn opens() -> bool {
    [VK_LMENU, VK_RMENU, VK_LWIN, VK_RWIN].into_iter().any(down)
}
