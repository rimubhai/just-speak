//! Just Speak on the Mac.

mod bubble;
mod hot;
mod launch;
mod menu;
#[cfg(debug_assertions)]
pub mod try_out;
mod window;
mod write;

use std::{
    cell::RefCell,
    path::PathBuf,
    ptr::NonNull,
    time::{Duration, Instant},
};

use block2::RcBlock;
use objc2::{
    MainThreadMarker,
    rc::Retained,
    runtime::{AnyObject, ProtocolObject},
};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSEvent, NSEventMask, NSEventType,
    NSRunningApplication, NSWorkspace,
};
use objc2_core_graphics::{CGEventFlags, CGEventSource, CGEventSourceStateID};
use objc2_foundation::{NSBundle, NSRunLoop, NSRunLoopCommonModes, NSTimer};

use crate::{
    app::{App, Places},
    page::{self, Around, Ask, System},
    shortcut::{GLOBE, KEY, Shortcut},
};

pub const NO_SOUND: &str = "I hear nothing. Allow Just Speak in System Settings, Microphone.";
const CONTROL: &str = "Allow Just Speak in System Settings, Accessibility.";
const PASSWORD: &str = "A password is being typed, so I do not listen.";
const MOVED: &str = "You changed the window. The words are in Just Speak's window.";
const FRAME: f64 = 0.03;
/// So long after the start the panel stays while something is to be allowed.
const ASKS: Duration = Duration::from_secs(120);

/// The shortcuts to choose from. The user can have any other.
pub const SHORTCUTS: [&str; 4] = ["control+option", "right-option", "right-command", "fn"];

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn IsSecureEventInputEnabled() -> u8;
}

fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default()
}

/// All in one folder of the user's own, with a fallback warning if a legacy
/// config folder exists.
pub fn places() -> Places {
    let support = home().join("Library/Application Support");
    let folder = support.join("Just Speak");
    // To try things without touching the user's own.
    #[cfg(debug_assertions)]
    let folder = std::env::var_os("JUST_SPEAK_FOLDER").map_or(folder, PathBuf::from);
    if !folder.exists() {
        let legacy = support.join(concat!("Bo", "lo"));
        if legacy.exists() {
            eprintln!(
                "Warning: legacy config folder found at {}. Just Speak uses {}.",
                legacy.display(),
                folder.display()
            );
        }
    }
    let languages = std::env::var_os("JUST_SPEAK_MODELS_DIR")
        .map_or_else(|| folder.join("languages"), PathBuf::from);
    Places {
        settings: folder.join("settings.txt"),
        words: folder.join("words.json"),
        languages,
    }
}

/// All that lives on the first thread.
struct Mac {
    app: App,
    start: Instant,
    /// Runs only while something happens.
    timer: Option<Retained<NSTimer>>,
    /// Lightweight modifier poll fallback so Control+Option works reliably even
    /// when WKWebView holds focus or macOS drops a FlagsChanged event.
    _poll: Option<Retained<NSTimer>>,
    monitor: Option<Retained<AnyObject>>,
    /// The same for keys pressed in Just Speak's own window.
    _own: Option<Retained<AnyObject>>,
    /// The shortcut that macOS keeps for Just Speak, if it has a key of its own.
    hot: Option<(Shortcut, Option<hot::Hot>)>,
    bubble: bubble::Bubble,
    menu: menu::Menu,
    /// Made when it is first opened.
    window: Option<window::Window>,
    writer: write::Writer,
    /// The program that the words go to, from the first word on.
    front: Option<i32>,
}

thread_local! {
    static MAC: RefCell<Option<Mac>> = const { RefCell::new(None) };
}

fn with<T>(what: impl FnOnce(&mut Mac) -> T) -> Option<T> {
    // Nothing in here waits for macOS to call us again, but if it does, that
    // call is let go.
    MAC.with(|mac| mac.try_borrow_mut().ok()?.as_mut().map(what))
}

impl Mac {
    fn now(&self) -> Duration {
        self.start.elapsed()
    }

    fn note(&mut self, words: &str) {
        let now = self.now();
        self.app.note(words, now);
        self.wake();
    }

    /// Look at the keys and draw, until nothing happens any more.
    fn wake(&mut self) {
        if self.timer.is_none() && self.app.busy() {
            self.timer = Some(every(FRAME, || {
                with(Mac::frame);
            }));
        }
    }

    fn frame(&mut self) {
        let now = self.now();
        if NSEvent::pressedMouseButtons() != 0 {
            self.app.click();
        }
        self.app.keys(shortcut_down(&self.app.shortcut()), now);
        let heard = self.app.hears();
        let front = front();
        // Then the words are for Just Speak's own window.
        let ours = self.app.by_hand() || front == Some(std::process::id() as i32);
        let words = self.app.tick(now, || ready(ours));
        if self.app.hears() && !heard {
            self.front = front;
        }
        if let Some(words) = words
            && !ours
        {
            let why = if self.front != front {
                Some(MOVED)
            } else if secret() {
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
        let shown = self.app.shown().filter(|_| !(ours && self.visible()));
        self.bubble.show(shown.as_ref());
        self.menu.hears(self.app.hears());
        self.show();
        if !self.app.busy()
            && let Some(timer) = self.timer.take()
        {
            timer.invalidate();
        }
    }

    fn visible(&self) -> bool {
        self.window.as_ref().is_some_and(window::Window::visible)
    }

    /// Tell the page what is new.
    fn show(&mut self) {
        let news = self.app.news();
        if let Some(window) = &mut self.window {
            for one in news {
                window.tell(&one);
            }
            window.live(page::live(&self.app));
        }
    }

    fn window(&mut self, mtm: MainThreadMarker) -> &mut window::Window {
        self.window.get_or_insert_with(|| {
            let window = window::Window::new(mtm);
            window.look(&self.app.settings.look);
            window
        })
    }

    /// The large window if it is there, else the panel under the icon.
    fn open(&mut self, mtm: MainThreadMarker) {
        let icon = self.menu.place();
        let window = self.window(mtm);
        if window.visible() && !window.small() {
            window.open_large();
        } else {
            window.open_small(icon);
        }
        self.refresh();
    }

    fn open_large(&mut self, mtm: MainThreadMarker) {
        self.window(mtm).open_large();
        self.refresh();
    }

    /// A click on the icon.
    fn icon_clicked(&mut self, mtm: MainThreadMarker) {
        match &self.window {
            Some(window) if window.small() && window.visible() => self.put_away(),
            Some(window) if window.just_away() => {}
            _ => self.open(mtm),
        }
    }

    /// Close the panel. If the user spoke into it, what was said is still
    /// written.
    fn put_away(&mut self) {
        if let Some(window) = &mut self.window {
            window.hide();
        }
        self.done_with_window();
    }

    fn done_with_window(&mut self) {
        if self.app.by_hand() {
            self.app.ask(Ask::End, self.now());
        }
        self.app.record(false);
        self.take_keys();
        self.wake();
    }

    /// Show the choices as they are now.
    fn refresh(&mut self) {
        self.take_keys();
        self.menu.look(self.app.settings.on);
        if let Some(window) = &self.window {
            window.look(&self.app.settings.look);
            let choices = page::choices(&self.app, &around());
            window.tell(&serde_json::json!({ "choices": choices }));
        }
    }

    /// Have macOS keep the shortcut for Just Speak, or give it back.
    fn take_keys(&mut self) {
        let keys = self.app.takes_keys().then(|| self.app.shortcut());
        if self.hot.as_ref().map(|(keys, _)| *keys) == keys {
            return;
        }
        // The old one first.
        self.hot = None;
        self.hot = keys.map(|keys| (keys, hot::Hot::new(&keys)));
        if let Some((keys, None)) = &self.hot
            && keys.code().is_some()
        {
            self.note("Another program has these keys. Choose others.");
        }
    }

    /// The shortcut's own key went down, with all that belongs to it.
    fn pressed(&mut self) {
        self.app.keys(true, self.now());
        self.wake();
    }

    fn keys_changed(&mut self, event: &NSEvent) {
        // Which key it was is not asked, only whether it is Escape.
        if event.r#type() == NSEventType::KeyDown {
            const ESCAPE: u16 = 53;
            self.app.other_key(event.keyCode() == ESCAPE);
        } else {
            // As they were then: a short press may be over by now.
            let flags = event.modifierFlags().0 as u64;
            let hand = hand(CGEventFlags(flags), |place| flags & SIDES[place] != 0);
            let keys = self.app.shortcut();
            if keys.code().is_none() {
                self.app.keys(keys.held(hand), self.now());
            }
        }
        self.wake();
    }

    /// Lightweight 50ms modifier check so modifier-only shortcuts (Control+Option)
    /// always trigger reliably, including inside WKWebView and when Accessibility
    /// is missing (where it surfaces the permission hint instead of failing silently).
    fn poll_shortcut(&mut self) {
        if !self.app.takes_keys() || self.timer.is_some() {
            return;
        }
        let keys = self.app.shortcut();
        if keys.code().is_some() {
            return;
        }
        let down = shortcut_down(&keys);
        if down {
            let ours = front() == Some(std::process::id() as i32);
            if !ours && !write::allowed() {
                self.note(CONTROL);
                self.wake();
                return;
            }
            self.app.keys(true, self.now());
            self.wake();
        }
    }

    /// The keys can be seen as soon as Accessibility is allowed.
    fn watch(&mut self) -> bool {
        if self.monitor.is_none() && write::allowed() {
            let block = RcBlock::new(|event: NonNull<NSEvent>| {
                // SAFETY: macOS gives a live event.
                let event = unsafe { event.as_ref() };
                // What Just Speak writes comes by here too.
                if !write::is_ours(event) {
                    with(|mac| mac.keys_changed(event));
                }
            });
            self.monitor = NSEvent::addGlobalMonitorForEventsMatchingMask_handler(KEYS, &block);
        } else if self.monitor.is_none() && shortcut_down(&self.app.shortcut()) {
            // Even before Accessibility is granted, surface a clear permission
            // hint when the user presses their shortcut instead of failing silently.
            self.note(CONTROL);
            self.wake();
        }
        self.monitor.is_some()
    }
}

const KEYS: NSEventMask = NSEventMask(NSEventMask::FlagsChanged.0 | NSEventMask::KeyDown.0);

/// The shortcut also works in Just Speak's own window, with no permission.
fn watch_own() -> Option<Retained<AnyObject>> {
    let block = RcBlock::new(|event: NonNull<NSEvent>| {
        // SAFETY: macOS gives a live event.
        with(|mac| mac.keys_changed(unsafe { event.as_ref() }));
        event.as_ptr()
    });
    // SAFETY: each event is given back as it came.
    unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(KEYS, &block) }
}

fn around() -> Around {
    Around {
        name: "mac",
        shortcuts: &SHORTCUTS,
        starts: menu::starts_with_computer(),
        missing: menu::missing().map(|(what, _)| what),
    }
}

/// The user closed the large window.
fn closed() {
    with(Mac::put_away);
}

/// Another window is in front now: the panel goes away, as a menu does. It
/// stays while it hears, and while macOS asks the user to allow something.
fn left() {
    with(|mac| {
        let small = mac.window.as_ref().is_some_and(|one| one.small());
        let asks = mac.now() < ASKS && menu::asks();
        if small && mac.visible() && !mac.app.by_hand() && !asks {
            mac.put_away();
        }
    });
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
    let left = with(|mac| {
        let left = mac.app.ask(ask, mac.now());
        if ready && let Some(window) = &mut mac.window {
            // All of it is new to the page.
            mac.app.news();
            window.begin(page::all(&mac.app, &around()));
        }
        if chosen {
            mac.refresh();
        }
        mac.wake();
        mac.show();
        left
    });
    // Outside, as macOS may call us again in these.
    match left.flatten() {
        None => {}
        Some(System::Copy { text }) => menu::copy(&text),
        Some(System::Start) => {
            menu::start_with_computer(!menu::starts_with_computer());
            with(|mac| mac.refresh());
        }
        Some(System::Allow) => menu::allow_next(),
        Some(System::Update) => menu::browse(crate::newer::SITE),
        Some(System::Drag) => {
            let window = with(|mac| mac.window.as_ref().map(window::Window::itself));
            if let Some(window) = window.flatten() {
                window::drag(&window);
            }
        }
        Some(System::Resize) => {
            if let Some(mtm) = MainThreadMarker::new() {
                with(|mac| {
                    let large = mac.window.as_ref().is_some_and(|one| !one.small());
                    if large {
                        let icon = mac.menu.place();
                        mac.window(mtm).open_small(icon);
                    } else {
                        mac.open_large(mtm);
                    }
                });
            }
        }
        Some(System::Close) => {
            with(Mac::put_away);
        }
        Some(System::Quit) => {
            if let Some(mtm) = MainThreadMarker::new() {
                NSApplication::sharedApplication(mtm).terminate(None);
            }
        }
    }
}

fn every(seconds: f64, what: impl Fn() + 'static) -> Retained<NSTimer> {
    let block = RcBlock::new(move |_: NonNull<NSTimer>| what());
    // SAFETY: made and called on the first thread only.
    unsafe {
        let timer = NSTimer::timerWithTimeInterval_repeats_block(seconds, true, &block);
        // Also while a menu is open.
        NSRunLoop::currentRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes);
        timer
    }
}

/// For the left and the right Control, Option, Shift and Command: its bit in
/// an event, and its number on the keyboard.
const SIDES: [u64; 8] = [0x1, 0x2000, 0x20, 0x40, 0x2, 0x4, 0x8, 0x10];
const CODES: [u16; 8] = [59, 62, 58, 61, 56, 60, 55, 54];

/// What is held, as `Shortcut` counts it. `down`: whether the one at this
/// place of `SIDES` is.
fn hand(flags: CGEventFlags, down: impl Fn(usize) -> bool) -> u16 {
    let kinds = [
        CGEventFlags::MaskControl,
        CGEventFlags::MaskAlternate,
        CGEventFlags::MaskShift,
        CGEventFlags::MaskCommand,
    ];
    let mut hand = 0;
    for (place, kind) in kinds.into_iter().enumerate() {
        if flags & kind == kind {
            let left = u16::from(down(2 * place));
            let right = u16::from(down(2 * place + 1));
            // One that a program made has no side.
            let side = (left | right << 1).max(1);
            hand |= side << (2 * place);
        }
    }
    if flags & CGEventFlags::MaskSecondaryFn == CGEventFlags::MaskSecondaryFn {
        hand |= GLOBE;
    }
    hand
}

/// Whether the keys of the shortcut are down, and no other such key.
fn shortcut_down(keys: &Shortcut) -> bool {
    const HAND: CGEventSourceStateID = CGEventSourceStateID::HIDSystemState;
    let down = |code| CGEventSource::key_state(HAND, code);
    let mut hand = hand(CGEventSource::flags_state(HAND), |place| down(CODES[place]));
    if keys.code().is_some_and(down) {
        hand |= KEY;
    }
    keys.held(hand)
}

fn secret() -> bool {
    // SAFETY: a plain question.
    unsafe { IsSecureEventInputEnabled() != 0 }
}

/// Why it may not hear now. `ours`: the words stay in Just Speak's window.
fn ready(ours: bool) -> Result<(), String> {
    if !ours && !write::allowed() {
        return Err(CONTROL.into());
    }
    if !ours && secret() {
        return Err(PASSWORD.into());
    }
    if menu::microphone_refused() {
        return Err(NO_SOUND.into());
    }
    Ok(())
}

fn front() -> Option<i32> {
    let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
    Some(app.processIdentifier())
}

/// This one takes the place of a Just Speak instance that runs from another folder.
/// older one does after an update.
fn end_others() {
    let Some(id) = NSBundle::mainBundle().bundleIdentifier() else {
        return;
    };
    let ours = std::process::id() as i32;
    let others = || {
        let all = NSRunningApplication::runningApplicationsWithBundleIdentifier(&id);
        all.iter()
            .filter(|one| one.processIdentifier() != ours)
            .collect::<Vec<_>>()
    };
    for one in others() {
        one.terminate();
    }
    for _ in 0..30 {
        if others().is_empty() {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    for one in others() {
        one.forceTerminate();
    }
}

pub fn run() {
    let mtm = MainThreadMarker::new().expect("main runs on the first thread");
    end_others();
    let application = NSApplication::sharedApplication(mtm);
    // It lives in the menu bar and has no icon in the Dock.
    application.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let start = launch::Start::new(mtm);
    application.setDelegate(Some(ProtocolObject::from_ref(&*start)));
    application.run();
}

/// Only once macOS is done with starting us: an icon made before that is
/// never shown.
fn launched(mtm: MainThreadMarker) {
    let app = App::new(places());
    let first = !app.settings.known;
    app.bring();
    let mut mac = Mac {
        app,
        start: Instant::now(),
        timer: None,
        _poll: Some(every(0.05, || {
            with(Mac::poll_shortcut);
        })),
        monitor: None,
        _own: watch_own(),
        hot: None,
        bubble: bubble::Bubble::new(mtm),
        menu: menu::Menu::new(mtm),
        window: None,
        writer: write::Writer::new(),
        front: None,
    };
    if menu::installed() && (first || menu::starts_with_computer()) {
        // Also after an update, as its place may be new.
        menu::start_with_computer(true);
    }
    if first && menu::installed() {
        mac.app.settings.known = true;
        mac.app.save();
    }
    mac.menu.look(mac.app.settings.on);
    mac.take_keys();
    menu::ask_microphone();
    let quiet = std::env::args().any(|word| word == "--quiet");
    let seen = mac.watch();
    if !seen {
        write::ask();
    }
    if !quiet {
        // A moment later, when its icon has its place.
        let timer: std::rc::Rc<RefCell<Option<Retained<NSTimer>>>> = std::rc::Rc::default();
        let own = timer.clone();
        *timer.borrow_mut() = Some(every(0.3, move || {
            if let Some(timer) = own.borrow_mut().take() {
                timer.invalidate();
            }
            with(|mac| mac.open(mtm));
        }));
    } else if seen {
        hello(&mut mac);
    } else {
        mac.note(CONTROL);
    }
    mac.wake();
    #[cfg(debug_assertions)]
    try_out::pictures();
    MAC.with(|all| *all.borrow_mut() = Some(mac));
    if !seen {
        wait_for_permission();
    }
}

/// Permission status for CLI diagnostics (`--test-hotkey`).
pub fn permissions_summary() -> String {
    let ax = if write::allowed() {
        "granted"
    } else {
        "missing (System Settings > Privacy & Security > Accessibility)"
    };
    let mic = if menu::microphone_refused() {
        "denied (System Settings > Privacy & Security > Microphone)"
    } else {
        "allowed or prompt pending"
    };
    format!("Accessibility: {ax}\nMicrophone:    {mic}")
}

/// The user opened Just Speak while it runs.
fn opened_again(mtm: MainThreadMarker) {
    with(|mac| mac.open(mtm));
}

fn hello(mac: &mut Mac) {
    mac.note(&format!("Just Speak is ready. {}.", mac.app.how()));
}

/// Look once a second until it is allowed, then never again.
fn wait_for_permission() {
    let timer: std::rc::Rc<RefCell<Option<Retained<NSTimer>>>> = std::rc::Rc::default();
    let own = timer.clone();
    *timer.borrow_mut() = Some(every(1.0, move || {
        let seen = with(|mac| {
            let seen = mac.watch();
            if seen {
                hello(mac);
                mac.refresh();
            }
            seen
        });
        if seen == Some(true)
            && let Some(timer) = own.borrow_mut().take()
        {
            timer.invalidate();
        }
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_side_of_a_key_is_seen() {
        let seen = |kinds: CGEventFlags, bits: u64| {
            let flags = CGEventFlags(kinds.0 | bits);
            hand(flags, |place| flags.0 & SIDES[place] != 0)
        };
        let (option, control) = (CGEventFlags::MaskAlternate, CGEventFlags::MaskControl);
        let held = |name, hand| Shortcut::chosen(name).held(hand);
        assert!(held("right-option", seen(option, 0x40)));
        assert!(!held("right-option", seen(option, 0x20)));
        assert!(held("left-option", seen(option, 0x20)));
        assert!(held("control+option", seen(control | option, 0x2020)));
        // Made by a program, with no side.
        assert!(held("option", seen(option, 0)));
        assert!(held("fn", seen(CGEventFlags::MaskSecondaryFn, 0)));
        assert_eq!(seen(CGEventFlags::empty(), 0x20), 0);
    }
}
