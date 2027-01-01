//! Just Speak on Windows.

mod bubble;
mod keys;
mod menu;
mod window;
mod write;

use std::{
    cell::RefCell,
    path::PathBuf,
    ptr::{null, null_mut},
    time::{Duration, Instant},
};

use windows_sys::Win32::{
    Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, WPARAM},
    System::{LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
    UI::{
        HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext},
        WindowsAndMessaging::{
            ASFW_ANY, AllowSetForegroundWindow, CreateWindowExW, DefWindowProcW, DestroyWindow,
            DispatchMessageW, FindWindowW, GetForegroundWindow, GetMessageW, KillTimer, MSG,
            PostMessageW, PostQuitMessage, RegisterClassW, RegisterWindowMessageW, SetTimer,
            TranslateMessage, WM_APP, WM_CLOSE, WM_CONTEXTMENU, WM_DESTROY, WM_LBUTTONUP,
            WM_RBUTTONUP, WM_TIMER, WNDCLASSW, WS_POPUP,
        },
    },
};

use crate::{
    app::{App, Places},
    page::{self, Around, Ask, System},
};

pub const NO_SOUND: &str =
    "I hear nothing. Allow the microphone in Windows Settings, Privacy, Microphone.";
const PASSWORD: &str = "A password is being typed, so I do not listen.";
const MOVED: &str = "You changed the window. The words are in Just Speak's window.";

/// The shortcuts to choose from. The user can have any other.
pub const SHORTCUTS: [&str; 3] = ["ctrl+alt", "ctrl+win", "right-ctrl"];

/// From the watcher: one of the shortcut's keys changed, or another key went
/// down, with 1 when it is Escape.
const KEYS: u32 = WM_APP + 1;
const OTHER: u32 = WM_APP + 2;
/// From the icon near the clock.
const ICON: u32 = WM_APP + 3;
/// The user opened Just Speak while it runs.
const OPEN: u32 = WM_APP + 4;
const FRAME: usize = 1;

fn folder() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.parent()?.to_owned()))
        .unwrap_or_default()
}

fn data(name: &str) -> PathBuf {
    let data = std::env::var_os(name).map(PathBuf::from);
    data.unwrap_or_default().join("Just Speak")
}

/// The languages are large, so they do not go with the user to other
/// computers.
pub fn places() -> Places {
    let languages = std::env::var_os("JUST_SPEAK_MODELS_DIR")
        .map_or_else(|| data("LOCALAPPDATA").join("languages"), PathBuf::from);
    Places {
        settings: data("APPDATA").join("settings.txt"),
        words: data("APPDATA").join("words.json"),
        languages,
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// All that lives on the first thread.
struct Win {
    app: App,
    start: Instant,
    window: HWND,
    ticks: bool,
    bubble: bubble::Bubble,
    /// The window that the words go to, from the first word on.
    front: Option<isize>,
    /// The keys are down, as it was last seen.
    down: bool,
    writer: write::Writer,
    icon: menu::Icon,
    /// Made when it is first opened.
    page: Option<window::Window>,
}

thread_local! {
    static WIN: RefCell<Option<Win>> = const { RefCell::new(None) };
}

fn with<T>(what: impl FnOnce(&mut Win) -> T) -> Option<T> {
    // Windows calls us again inside some calls: that one is let go.
    WIN.with(|win| win.try_borrow_mut().ok()?.as_mut().map(what))
}

impl Win {
    fn now(&self) -> Duration {
        self.start.elapsed()
    }

    fn note(&mut self, words: &str) {
        let now = self.now();
        self.app.note(words, now);
        self.wake();
    }

    fn wake(&mut self) {
        if !self.ticks && self.app.busy() {
            self.ticks = true;
            // SAFETY: our own window.
            unsafe { SetTimer(self.window, FRAME, 30, None) };
        }
    }

    /// Look at the keys.
    fn look(&mut self) {
        let down = keys::shortcut_down(&self.app.shortcut());
        // Else Start or a menu opens when they are let go.
        let ours = down && !self.down && self.app.takes_keys();
        if (ours || self.app.records()) && keys::opens() {
            write::let_go(&[]);
        }
        self.down = down;
        self.app.keys(down, self.now());
    }

    fn frame(&mut self) {
        let now = self.now();
        let heard = self.app.hears();
        if keys::clicks() {
            self.app.click();
        }
        self.look();
        let front = front();
        let own = self.page.as_ref().map(|page| page.itself() as isize);
        // Then the words are for Just Speak's own window.
        let ours = self.app.by_hand() || own == Some(front);
        let words = self.app.tick(now, || {
            if !ours && write::secret() {
                Err(PASSWORD.into())
            } else {
                Ok(())
            }
        });
        if self.app.hears() && !heard {
            // Else what is written while they are held becomes shortcuts.
            if self.down {
                keys::lift();
            }
            self.front = Some(front);
        }
        if let Some(words) = words
            && !ours
        {
            let why = if self.front != Some(front) {
                Some(MOVED)
            } else if write::secret() {
                Some(PASSWORD)
            } else {
                None
            };
            if let Some(why) = why {
                self.app.stop();
                self.app.note(why, now);
            } else {
                self.writer.write(words);
            }
        }
        let visible = self.page.as_ref().is_some_and(window::Window::visible);
        let shown = self.app.shown().filter(|_| !(ours && visible));
        self.bubble.show(shown.as_ref());
        self.icon.look(self.app.hears(), self.app.settings.on);
        self.show();
        if !self.app.busy() && self.ticks {
            self.ticks = false;
            // SAFETY: our own window and timer.
            unsafe { KillTimer(self.window, FRAME) };
        }
    }

    /// Tell the page what is new.
    fn show(&mut self) {
        let news = self.app.news();
        if let Some(page) = &mut self.page {
            for one in news {
                page.tell(&one);
            }
            page.live(page::live(&self.app));
        }
    }

    fn take_keys(&self) {
        keys::choose(self.app.takes_keys().then(|| self.app.shortcut()));
    }

    /// Show the choices as they are now.
    fn refresh(&mut self) {
        self.take_keys();
        self.icon.look(self.app.hears(), self.app.settings.on);
        if let Some(page) = &self.page {
            page.look(&self.app.settings.look);
            let choices = page::choices(&self.app, &around());
            page.tell(&serde_json::json!({ "choices": choices }));
        }
    }
}

fn around() -> Around {
    Around {
        name: "windows",
        shortcuts: &SHORTCUTS,
        starts: menu::starts_with_computer(),
        missing: None,
    }
}

/// Just Speak's own window, made when there is none yet. Not while anything is
/// held: Windows calls us again in here.
fn window() -> Option<HWND> {
    let (there, owner, look) = with(|win| {
        let there = win.page.as_ref().map(window::Window::itself);
        (there, win.window, win.app.settings.look.clone())
    })?;
    there.or_else(|| {
        thread_local! {
            static MAKING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
        }
        if MAKING.replace(true) {
            return None;
        }
        let page = window::Window::new(owner, &look, data("LOCALAPPDATA").join("web"));
        MAKING.set(false);
        let page = page?;
        let window = page.itself();
        with(|win| win.page = Some(page));
        // The page may have asked before it was kept.
        asked(r#"{"do":"ready"}"#);
        Some(window)
    })
}

/// The large window if it is there, else the panel beside the icon.
fn open() {
    let visible = with(|win| win.page.as_ref().is_some_and(window::Window::visible));
    open_as(window::small() || visible != Some(true));
}

fn open_as(panel: bool) {
    let Some(window) = window() else {
        return;
    };
    let places = with(|win| {
        let place = win.page.as_mut().and_then(|page| {
            page.keep_place();
            page.place()
        });
        (win.icon.place(), place)
    });
    let (icon, place) = places.unwrap_or_default();
    window::show(window, panel, icon, place);
    with(Win::refresh);
}

/// A click on the icon.
fn icon_clicked() {
    let page = with(|win| {
        win.page
            .as_ref()
            .map(|page| (page.visible(), page.just_away()))
    });
    match page.flatten() {
        Some((true, _)) if window::small() => closed(),
        Some((false, true)) => {}
        _ => open(),
    }
}

/// The user closed the window or the panel. If they spoke into it, what was
/// said is still written.
fn closed() {
    let window = with(|win| {
        if win.app.by_hand() {
            win.app.ask(Ask::End, win.now());
        }
        win.app.record(false);
        win.take_keys();
        win.wake();
        win.page.as_mut().map(|page| {
            page.put_away();
            page.itself()
        })
    });
    if let Some(window) = window.flatten() {
        window::hide(window);
    }
}

/// Another window is in front now: the panel goes away, as a menu does. It
/// stays while it hears.
fn left() {
    let goes = with(|win| {
        let visible = win.page.as_ref().is_some_and(window::Window::visible);
        visible && !win.app.by_hand()
    });
    if window::small() && goes == Some(true) {
        closed();
    }
}

/// The user did something on the page.
fn asked(text: &str) {
    let Ok(ask) = serde_json::from_str::<Ask>(text) else {
        return;
    };
    let ready = matches!(ask, Ask::Ready);
    let chosen = matches!(
        ask,
        Ask::Language { .. }
            | Ask::Auto
            | Ask::Get { .. }
            | Ask::On
            | Ask::Free
            | Ask::Record { .. }
            | Ask::Shortcut { .. }
            | Ask::Microphone { .. }
            | Ask::Look { .. }
            | Ask::Idle { .. }
            | Ask::Updates
            | Ask::Later
    );
    let left = with(|win| {
        let left = win.app.ask(ask, win.now());
        if ready && let Some(page) = &mut win.page {
            // All of it is new to the page.
            win.app.news();
            page.begin(page::all(&win.app, &around()));
        }
        if chosen {
            win.refresh();
        }
        win.wake();
        win.show();
        (left, win.window)
    });
    let Some((left, window)) = left else {
        return;
    };
    match left {
        // Windows moves the window by its own title.
        None | Some(System::Drag | System::Allow) => {}
        Some(System::Copy { text }) => menu::copy(window, &text),
        Some(System::Update) => menu::browse(crate::newer::SITE),
        Some(System::Resize) => open_as(!window::small()),
        Some(System::Close) => closed(),
        Some(System::Start) => {
            menu::start_with_computer(!menu::starts_with_computer());
            with(Win::refresh);
        }
        // SAFETY: our own window.
        Some(System::Quit) => unsafe {
            DestroyWindow(window);
        },
    }
}

fn front() -> isize {
    // SAFETY: a plain question.
    unsafe { GetForegroundWindow() as isize }
}

unsafe extern "system" fn message(window: HWND, kind: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match kind {
        KEYS => {
            with(|win| {
                win.look();
                win.wake();
            });
        }
        OTHER => {
            with(|win| win.app.other_key(w == 1));
        }
        WM_TIMER if w == FRAME => {
            with(Win::frame);
        }
        ICON if l as u32 == WM_LBUTTONUP => icon_clicked(),
        ICON if matches!(l as u32, WM_RBUTTONUP | WM_CONTEXTMENU) => menu::open(window),
        OPEN => open(),
        WM_CLOSE => {
            // SAFETY: our own window.
            unsafe { DestroyWindow(window) };
        }
        WM_DESTROY => {
            with(|win| win.icon.remove());
            // SAFETY: a plain call.
            unsafe { PostQuitMessage(0) };
        }
        // Explorer started again and forgot the icon.
        _ if kind != 0 && kind == menu::taskbar_made() => {
            with(|win| win.icon.add());
        }
        // SAFETY: the values Windows gave.
        _ => return unsafe { DefWindowProcW(window, kind, w, l) },
    }
    0
}

pub fn run() {
    // SAFETY: plain calls with names that live through them. The mutex and
    // the window live as long as the program.
    let window = unsafe {
        CreateMutexW(null(), 0, wide("Local\\JustSpeak").as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            // It runs already: show its window.
            let window = FindWindowW(wide("JustSpeakWindow").as_ptr(), null());
            AllowSetForegroundWindow(ASFW_ANY);
            PostMessageW(window, OPEN, 0, 0);
            return;
        }
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let module = GetModuleHandleW(null());
        let name = wide("JustSpeakWindow");
        let class = WNDCLASSW {
            lpfnWndProc: Some(message),
            hInstance: module,
            lpszClassName: name.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassW(&class);
        CreateWindowExW(
            0,
            name.as_ptr(),
            wide("Just Speak").as_ptr(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            module,
            null(),
        )
    };
    if window.is_null() {
        return;
    }
    let mut win = Win {
        app: App::new(places()),
        start: Instant::now(),
        window,
        ticks: false,
        bubble: bubble::Bubble::new(),
        front: None,
        down: false,
        writer: write::Writer::new(),
        icon: menu::Icon::new(window),
        page: None,
    };
    win.app.bring();
    if !win.app.settings.known && menu::installed() {
        menu::start_with_computer(true);
        win.app.settings.known = true;
        win.app.save();
    }
    // One from before opened the window each time the computer started.
    if menu::installed() && menu::starts_with_computer() {
        menu::start_with_computer(true);
    }
    win.icon.add();
    win.take_keys();
    let quiet = std::env::args().any(|word| word == "--quiet");
    if !keys::watch(window) {
        win.note("I cannot see the shortcut. Start Just Speak again.");
    } else if quiet {
        win.note(&format!("Just Speak is ready. {}.", win.app.how()));
    }
    win.wake();
    WIN.with(|all| *all.borrow_mut() = Some(win));
    if !quiet {
        open();
    }
    // SAFETY: the message is owned and lives through each call.
    unsafe {
        let mut message: MSG = std::mem::zeroed();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

fn registered(name: &str) -> u32 {
    // SAFETY: the name ends in zero.
    unsafe { RegisterWindowMessageW(wide(name).as_ptr()) }
}
