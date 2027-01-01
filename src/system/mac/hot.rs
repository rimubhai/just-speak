//! A shortcut with a key of its own, as Option + Space: macOS keeps it for
//! Just Speak, so the program in front does not write it. No permission is needed.

use std::{
    ffi::c_void,
    ptr::{null, null_mut},
    sync::Once,
};

use super::Mac;
use crate::shortcut::Shortcut;

#[repr(C)]
struct Kind {
    class: u32,
    kind: u32,
}

#[repr(C)]
struct Id {
    ours: u32,
    number: u32,
}

type Act = extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32;

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn GetApplicationEventTarget() -> *mut c_void;
    fn InstallEventHandler(
        target: *mut c_void,
        act: Act,
        count: usize,
        kinds: *const Kind,
        data: *const c_void,
        out: *mut *mut c_void,
    ) -> i32;
    fn RegisterEventHotKey(
        key: u32,
        with: u32,
        id: Id,
        target: *mut c_void,
        options: u32,
        out: *mut *mut c_void,
    ) -> i32;
    fn UnregisterEventHotKey(hot: *mut c_void) -> i32;
}

const KEYBOARD: u32 = u32::from_be_bytes(*b"keyb");
const PRESSED: u32 = 5;
/// Control, Option, Shift and Command, as Carbon counts them.
const WITH: [u32; 4] = [1 << 12, 1 << 11, 1 << 9, 1 << 8];

extern "C" fn pressed(_: *mut c_void, _: *mut c_void, _: *mut c_void) -> i32 {
    // When it is let go is seen by looking, as for all others.
    super::with(Mac::pressed);
    0
}

/// macOS keeps the keys as long as this lives.
pub struct Hot(*mut c_void);

impl Hot {
    /// Nothing when the shortcut has no key of its own, or macOS says no.
    pub fn new(keys: &Shortcut) -> Option<Self> {
        static ACT: Once = Once::new();
        let code = keys.code()?;
        let with = keys.with().into_iter().zip(WITH);
        let with = with.filter(|(on, _)| *on).map(|(_, bit)| bit).sum();
        let id = Id {
            ours: u32::from_be_bytes(*b"JSpk"),
            number: 1,
        };
        let mut hot = null_mut();
        // SAFETY: called on the first thread, with values that live through
        // the calls; the function lives as long as the program.
        let done = unsafe {
            let target = GetApplicationEventTarget();
            ACT.call_once(|| {
                let kind = Kind {
                    class: KEYBOARD,
                    kind: PRESSED,
                };
                InstallEventHandler(target, pressed, 1, &kind, null(), null_mut());
            });
            RegisterEventHotKey(code.into(), with, id, target, 0, &mut hot)
        };
        (done == 0 && !hot.is_null()).then_some(Self(hot))
    }
}

impl Drop for Hot {
    fn drop(&mut self) {
        // SAFETY: macOS gave it, and it is given back once.
        unsafe { UnregisterEventHotKey(self.0) };
    }
}
