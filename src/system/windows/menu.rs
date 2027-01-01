//! The icon near the clock and its menu, made new each time it opens.

use std::{
    ptr::{null, null_mut},
    sync::OnceLock,
};

use windows_sys::Win32::{
    Foundation::{GlobalFree, HWND, POINT, RECT},
    System::{
        DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData},
        LibraryLoader::GetModuleHandleW,
        Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
        Registry::{
            HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW,
            RegSetKeyValueW,
        },
    },
    UI::{
        Shell::{
            NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
            NOTIFYICONIDENTIFIER, Shell_NotifyIconGetRect, Shell_NotifyIconW, ShellExecuteW,
        },
        WindowsAndMessaging::{
            AppendMenuW, CreatePopupMenu, DestroyMenu, DestroyWindow, GetCursorPos, HICON, HMENU,
            LoadIconW, MF_CHECKED, MF_GRAYED, MF_SEPARATOR, MF_STRING, PostMessageW, SW_SHOWNORMAL,
            SetForegroundWindow, TPM_BOTTOMALIGN, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON,
            TrackPopupMenu, WM_NULL,
        },
    },
};

use super::{ICON, folder, registered, wide, with};

const TURN: usize = 1;
const COPY: usize = 2;
const SETTINGS: usize = 3;
const QUIT: usize = 4;
const OPEN: usize = 5;
const LARGE: usize = 6;

pub struct Icon {
    window: HWND,
    pictures: [HICON; 2],
    /// Hears, is on.
    now: (bool, bool),
}

impl Icon {
    pub fn new(window: HWND) -> Self {
        // SAFETY: the two pictures are in our own program.
        let load =
            |number: usize| unsafe { LoadIconW(GetModuleHandleW(null()), number as *const u16) };
        Self {
            window,
            pictures: [load(1), load(2)],
            now: (false, true),
        }
    }

    fn tell(&self, what: u32) {
        let (hears, on) = self.now;
        // SAFETY: zero is right for what is not set.
        let mut data: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        data.hWnd = self.window;
        data.uID = 1;
        data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        data.uCallbackMessage = ICON;
        data.hIcon = self.pictures[usize::from(hears)];
        let tip = if on { "Just Speak" } else { "Just Speak (off)" };
        for (place, unit) in data.szTip.iter_mut().zip(tip.encode_utf16()) {
            *place = unit;
        }
        // SAFETY: the data lives through the call.
        unsafe { Shell_NotifyIconW(what, &data) };
    }

    /// Where it is on the screen.
    pub fn place(&self) -> Option<RECT> {
        // SAFETY: zero is right for what is not set; both live through the
        // call.
        unsafe {
            let mut icon: NOTIFYICONIDENTIFIER = std::mem::zeroed();
            icon.cbSize = size_of::<NOTIFYICONIDENTIFIER>() as u32;
            icon.hWnd = self.window;
            icon.uID = 1;
            let mut place = std::mem::zeroed();
            (Shell_NotifyIconGetRect(&icon, &mut place) == 0).then_some(place)
        }
    }

    pub fn add(&self) {
        self.tell(NIM_ADD);
    }

    pub fn remove(&self) {
        self.tell(NIM_DELETE);
    }

    pub fn look(&mut self, hears: bool, on: bool) {
        if self.now != (hears, on) {
            self.now = (hears, on);
            self.tell(NIM_MODIFY);
        }
    }
}

/// The message when Explorer makes the taskbar anew.
pub fn taskbar_made() -> u32 {
    static NAME: OnceLock<u32> = OnceLock::new();
    *NAME.get_or_init(|| registered("TaskbarCreated"))
}

fn add(menu: HMENU, id: usize, title: &str, on: bool, can: bool) {
    let mut flags = MF_STRING;
    if on {
        flags |= MF_CHECKED;
    }
    if !can {
        flags |= MF_GRAYED;
    }
    // A single & would underline a letter.
    let title = wide(&title.replace('&', "&&"));
    // SAFETY: the title is copied.
    unsafe { AppendMenuW(menu, flags, id, title.as_ptr()) };
}

pub fn open(window: HWND) {
    let Some((on, last, how)) = with(|win| {
        let app = &win.app;
        (app.settings.on, app.last().to_owned(), app.how())
    }) else {
        return;
    };
    // SAFETY: the menu is ours; the last call takes it away.
    let chosen = unsafe {
        let menu = CreatePopupMenu();
        let line = || AppendMenuW(menu, MF_SEPARATOR, 0, null());
        add(menu, 0, &how, false, false);
        line();
        add(menu, OPEN, "Open Just Speak", false, true);
        add(menu, LARGE, "Open the large window", false, true);
        add(menu, COPY, "Copy last words", false, !last.is_empty());
        line();
        add(menu, TURN, "Speak in other apps", on, true);
        add(menu, SETTINGS, "Settings…", false, true);
        line();
        add(menu, QUIT, "Quit Just Speak", false, true);
        let mut at: POINT = std::mem::zeroed();
        GetCursorPos(&mut at);
        // Else it stays open when the user clicks beside it.
        SetForegroundWindow(window);
        let chosen = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
            at.x,
            at.y,
            0,
            window,
            null(),
        );
        PostMessageW(window, WM_NULL, 0, 0);
        DestroyMenu(menu);
        usize::try_from(chosen).unwrap_or(0)
    };
    match chosen {
        TURN => {
            with(|win| {
                win.app.settings.on = !win.app.settings.on;
                win.app.save();
                win.refresh();
            });
        }
        OPEN => super::open(),
        LARGE => super::open_as(false),
        COPY => copy(window, &last),
        SETTINGS => {
            super::open();
            with(|win| {
                if let Some(page) = &mut win.page {
                    page.go_to("choices");
                }
            });
        }
        // SAFETY: our own window.
        QUIT => unsafe {
            DestroyWindow(window);
        },
        _ => {}
    }
}

pub fn copy(window: HWND, words: &str) {
    const UNICODE_TEXT: u32 = 13;
    let words = wide(words);
    // SAFETY: the memory is as long as the words, and Windows owns it once
    // the clipboard took it.
    unsafe {
        if OpenClipboard(window) == 0 {
            return;
        }
        EmptyClipboard();
        let memory = GlobalAlloc(GMEM_MOVEABLE, size_of_val(&words[..]));
        let place = GlobalLock(memory).cast::<u16>();
        if !place.is_null() {
            place.copy_from_nonoverlapping(words.as_ptr(), words.len());
            GlobalUnlock(memory);
            if SetClipboardData(UNICODE_TEXT, memory).is_null() {
                GlobalFree(memory);
            }
        }
        CloseClipboard();
    }
}

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// Opens a page in the user's browser.
pub fn browse(page: &str) {
    // SAFETY: the names live through the call.
    unsafe {
        ShellExecuteW(
            null_mut(),
            wide("open").as_ptr(),
            wide(page).as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
}

/// In its lasting place, not where it was built.
pub fn installed() -> bool {
    folder().join("Uninstall.exe").is_file()
}

pub fn starts_with_computer() -> bool {
    // SAFETY: names that live through the call; only whether it is there.
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(RUN).as_ptr(),
            wide("Just Speak").as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            null_mut(),
            null_mut(),
        ) == 0
    }
}

pub fn start_with_computer(on: bool) {
    let (key, name) = (wide(RUN), wide("Just Speak"));
    let path = format!("\"{}\" --quiet", folder().join("just-speak.exe").display());
    let path = wide(&path);
    // SAFETY: names and value live through the calls.
    unsafe {
        if on {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                REG_SZ,
                path.as_ptr().cast(),
                size_of_val(&path[..]) as u32,
            );
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr());
        }
    }
}
