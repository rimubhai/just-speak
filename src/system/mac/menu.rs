//! The icon in the menu bar and its menu, made new each time it opens.

use std::{fs, path::PathBuf, process::Command};

use block2::RcBlock;
use objc2::{
    AnyThread, MainThreadMarker, MainThreadOnly, class, define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, Bool, NSObject, NSObjectProtocol, ProtocolObject, Sel},
    sel,
};
use objc2_app_kit::{
    NSApplication, NSControlStateValueOff, NSControlStateValueOn, NSEventMask,
    NSEventModifierFlags, NSEventType, NSImage, NSMenu, NSMenuDelegate, NSMenuItem, NSPasteboard,
    NSPasteboardTypeString, NSStatusBar, NSStatusItem,
};
use objc2_foundation::{NSBundle, NSData, NSRect, NSSize, NSString, ns_string};

use super::{Mac, home, with, write};
use crate::settings::Settings;

#[link(name = "AVFoundation", kind = "framework")]
unsafe extern "C" {}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "JustSpeakMenu"]
    struct Target;

    // SAFETY: nothing to keep to.
    unsafe impl NSObjectProtocol for Target {}

    // SAFETY: the method has the arguments the protocol gives.
    unsafe impl NSMenuDelegate for Target {
        #[unsafe(method(menuNeedsUpdate:))]
        fn update(&self, menu: &NSMenu) {
            with(|mac| fill(mac, menu, self));
        }
    }

    impl Target {
        #[unsafe(method(turn:))]
        fn turn(&self, _: &AnyObject) {
            choose(|settings| settings.on = !settings.on);
        }

        #[unsafe(method(toggleMode:))]
        fn toggle_mode(&self, _: &AnyObject) {
            choose(|settings| settings.hands_free = !settings.hands_free);
        }

        #[unsafe(method(copyLast:))]
        fn copy_last(&self, _: &AnyObject) {
            if let Some(words) = with(|mac| mac.app.last().to_owned()) {
                copy(&words);
            }
        }

        /// The icon was clicked.
        #[unsafe(method(icon:))]
        fn icon(&self, _: &AnyObject) {
            let event = NSApplication::sharedApplication(self.mtm()).currentEvent();
            let other = event.is_some_and(|event| {
                event.r#type() == NSEventType::RightMouseDown
                    || event.modifierFlags().contains(NSEventModifierFlags::Control)
            });
            if other {
                // Outside, as macOS asks what is in the menu.
                if let Some(show) = with(|mac| mac.menu.opener()) {
                    show();
                }
            } else {
                with(|mac| mac.icon_clicked(self.mtm()));
            }
        }

        #[unsafe(method(large:))]
        fn large(&self, _: &AnyObject) {
            with(|mac| mac.open_large(self.mtm()));
        }

        #[unsafe(method(settings:))]
        fn settings(&self, _: &AnyObject) {
            with(|mac| {
                mac.open(self.mtm());
                mac.window(self.mtm()).go_to("choices");
            });
        }

        #[unsafe(method(open:))]
        fn open(&self, _: &AnyObject) {
            with(|mac| mac.open(self.mtm()));
        }

        #[unsafe(method(allow:))]
        fn allow(&self, item: &NSMenuItem) {
            allow(&word(item));
        }

        #[unsafe(method(quit:))]
        fn quit(&self, _: &AnyObject) {
            NSApplication::sharedApplication(self.mtm()).terminate(None);
        }
    }
);

fn choose(what: impl FnOnce(&mut Settings)) {
    with(|mac| {
        what(&mut mac.app.settings);
        mac.app.save();
        mac.refresh();
    });
}

pub fn copy(words: &str) {
    let board = NSPasteboard::generalPasteboard();
    board.clearContents();
    // SAFETY: a name macOS gives.
    let kind = unsafe { NSPasteboardTypeString };
    board.setString_forType(&NSString::from_str(words), kind);
}

pub fn allow_next() {
    if let Some((_, page)) = missing() {
        allow(page);
    }
}

/// What is not allowed yet, and its page in System Settings.
pub fn missing() -> Option<(&'static str, &'static str)> {
    if !write::allowed() {
        Some((
            "Just Speak cannot write in other apps yet.",
            "Privacy_Accessibility",
        ))
    } else if microphone_refused() {
        Some(("Just Speak cannot hear you yet.", "Privacy_Microphone"))
    } else {
        None
    }
}

/// Opens a page in the user's browser.
pub fn browse(page: &str) {
    let _ = Command::new("/usr/bin/open").arg(page).status();
}

fn allow(page: &str) {
    if page == "Privacy_Accessibility" {
        write::ask();
    }
    let _ = Command::new("/usr/bin/open")
        .arg(format!(
            "x-apple.systempreferences:com.apple.preference.security?{page}"
        ))
        .status();
}

/// What the item stands for.
fn word(item: &NSMenuItem) -> String {
    item.representedObject()
        .and_then(|object| object.downcast::<NSString>().ok())
        .map(|text| text.to_string())
        .unwrap_or_default()
}

pub struct Menu {
    item: Retained<NSStatusItem>,
    /// For the right button of the mouse.
    menu: Retained<NSMenu>,
    /// The menu asks it, and macOS does not keep it.
    target: Retained<Target>,
    pictures: [Option<Retained<NSImage>>; 2],
    hears: bool,
}

impl Menu {
    pub fn new(mtm: MainThreadMarker) -> Self {
        // SAFETY: the usual way to make an object.
        let target: Retained<Target> =
            unsafe { msg_send![super(Target::alloc(mtm).set_ivars(())), init] };
        // -1: as wide as the picture.
        let item = NSStatusBar::systemStatusBar().statusItemWithLength(-1.0);
        let menu = NSMenu::new(mtm);
        menu.setAutoenablesItems(false);
        menu.setDelegate(Some(ProtocolObject::from_ref(&*target)));
        if let Some(button) = item.button(mtm) {
            // SAFETY: the target has this action, and lives as long.
            unsafe {
                button.setTarget(Some(&target));
                button.setAction(Some(sel!(icon:)));
            }
            button.sendActionOn(NSEventMask::LeftMouseDown | NSEventMask::RightMouseDown);
        }
        let application = NSApplication::sharedApplication(mtm);
        application.setMainMenu(Some(&at_the_top(mtm)));
        let pictures = [
            ("menu", &include_bytes!("../../../assets/menu@2x.png")[..]),
            ("menu-on", &include_bytes!("../../../assets/menu-on@2x.png")[..]),
        ]
        .map(|(name, bytes)| {
            let picture = NSImage::imageNamed(&NSString::from_str(name)).or_else(|| {
                let data = NSData::with_bytes(bytes);
                NSImage::initWithData(NSImage::alloc(), &data)
            })?;
            picture.setSize(NSSize::new(18.0, 18.0));
            // Black or white, as the menu bar needs.
            picture.setTemplate(true);
            Some(picture)
        });
        let this = Self {
            item,
            menu,
            target,
            pictures,
            hears: false,
        };
        this.draw(mtm);
        this
    }

    /// Where the icon is on the screen.
    pub fn place(&self) -> Option<NSRect> {
        let window = self.item.button(self.target.mtm())?.window()?;
        Some(window.frame())
    }

    /// Opens the menu under the icon. It ends when the menu is closed.
    fn opener(&self) -> impl FnOnce() + use<> {
        let (item, menu) = (self.item.clone(), self.menu.clone());
        let mtm = self.target.mtm();
        move || {
            item.setMenu(Some(&menu));
            if let Some(button) = item.button(mtm) {
                // SAFETY: a plain call.
                unsafe { button.performClick(None) };
            }
            // Else the left button would open it too.
            item.setMenu(None);
        }
    }

    fn draw(&self, mtm: MainThreadMarker) {
        let Some(button) = self.item.button(mtm) else {
            return;
        };
        match &self.pictures[usize::from(self.hears)] {
            Some(picture) => button.setImage(Some(picture)),
            None => button.setTitle(ns_string!("JS")),
        }
        button.setToolTip(Some(ns_string!("Just Speak")));
    }

    pub fn hears(&mut self, hears: bool) {
        if self.hears != hears {
            self.hears = hears;
            self.draw(self.target.mtm());
        }
    }

    /// Pale while it is off.
    pub fn look(&self, on: bool) {
        if let Some(button) = self.item.button(self.target.mtm()) {
            button.setAppearsDisabled(!on);
        }
    }
}

/// The menu at the top of the screen. Without it Copy, Paste and Undo do not
/// work in the window.
fn at_the_top(mtm: MainThreadMarker) -> Retained<NSMenu> {
    let all = NSMenu::new(mtm);
    type Item = (&'static str, Sel, &'static str);
    let groups: [(&str, &[Item]); 3] = [
        (
            "Just Speak",
            &[
                ("Hide Just Speak", sel!(hide:), "h"),
                ("Quit Just Speak", sel!(terminate:), "q"),
            ],
        ),
        (
            "Edit",
            &[
                ("Undo", sel!(undo:), "z"),
                ("Redo", sel!(redo:), "Z"),
                ("Cut", sel!(cut:), "x"),
                ("Copy", sel!(copy:), "c"),
                ("Paste", sel!(paste:), "v"),
                ("Select All", sel!(selectAll:), "a"),
            ],
        ),
        ("Window", &[("Close", sel!(performClose:), "w")]),
    ];
    for (title, items) in groups {
        let group = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(title));
        for (title, action, key) in items {
            // SAFETY: macOS finds who does each of these.
            unsafe {
                group.addItemWithTitle_action_keyEquivalent(
                    &NSString::from_str(title),
                    Some(*action),
                    &NSString::from_str(key),
                );
            }
        }
        let item = NSMenuItem::new(mtm);
        item.setSubmenu(Some(&group));
        all.addItem(&item);
    }
    all
}

fn fill(mac: &mut Mac, menu: &NSMenu, target: &Target) {
    let mtm = target.mtm();
    let object: &AnyObject = target;
    let add = |menu: &NSMenu, title: &str, action: Option<Sel>, word: &str, on: bool| {
        let item = NSMenuItem::new(mtm);
        item.setTitle(&NSString::from_str(title));
        // SAFETY: the target has each action used below, and lives on.
        unsafe {
            item.setAction(action);
            item.setTarget(Some(object));
            item.setRepresentedObject(Some(&NSString::from_str(word)));
        }
        item.setEnabled(action.is_some());
        item.setState(if on {
            NSControlStateValueOn
        } else {
            NSControlStateValueOff
        });
        menu.addItem(&item);
        item
    };
    let line = |menu: &NSMenu| menu.addItem(&NSMenuItem::separatorItem(mtm));
    menu.removeAllItems();
    add(menu, &mac.app.how(), None, "", false);
    line(menu);
    add(menu, "Open Just Speak", Some(sel!(open:)), "", false);
    add(menu, "Open the large window", Some(sel!(large:)), "", false);
    let copy = (!mac.app.last().is_empty()).then_some(sel!(copyLast:));
    add(menu, "Copy last words", copy, "", false);
    line(menu);
    for (title, page, lacks) in [
        (
            "Allow writing (Accessibility)…",
            "Privacy_Accessibility",
            !write::allowed(),
        ),
        (
            "Allow the microphone…",
            "Privacy_Microphone",
            microphone_refused(),
        ),
    ] {
        if lacks {
            add(menu, title, Some(sel!(allow:)), page, false);
        }
    }
    let on = mac.app.settings.on;
    add(menu, "Enable global shortcut", Some(sel!(turn:)), "", on);
    let tap = mac.app.settings.hands_free;
    add(menu, "Tap to toggle (off: Hold to talk)", Some(sel!(toggleMode:)), "", tap);
    add(menu, "Settings…", Some(sel!(settings:)), "", false);
    line(menu);
    add(menu, "Quit Just Speak", Some(sel!(quit:)), "", false);
}

const AGENT: &str = "dev.rimubhai.just-speak.start";

fn agent() -> PathBuf {
    home().join(format!("Library/LaunchAgents/{AGENT}.plist"))
}

fn bundle() -> String {
    NSBundle::mainBundle().bundlePath().to_string()
}

/// In its lasting place, not on the disk image or where it was built.
pub fn installed() -> bool {
    let path = bundle();
    path.ends_with(".app")
        && (path.starts_with("/Applications/")
            || path.starts_with(&*home().join("Applications").to_string_lossy()))
}

pub fn starts_with_computer() -> bool {
    agent().is_file()
}

pub fn start_with_computer(on: bool) {
    let file = agent();
    if !on {
        let _ = fs::remove_file(file);
        return;
    }
    if let Some(folder) = file.parent() {
        let _ = fs::create_dir_all(folder);
    }
    let path = bundle().replace('&', "&amp;").replace('<', "&lt;");
    let _ = fs::write(
        file,
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>Label</key><string>{AGENT}</string>
<key>ProgramArguments</key><array><string>/usr/bin/open</string><string>{path}</string><string>--args</string><string>--quiet</string></array>
<key>RunAtLoad</key><true/>
</dict></plist>
"#
        ),
    );
}

/// macOS asks the user now, or something is still to be allowed.
pub fn asks() -> bool {
    microphone() == 0 || missing().is_some()
}

/// 0 not asked yet, 1 or 2 refused, 3 allowed.
fn microphone() -> isize {
    // SAFETY: the class and its method are there since macOS 10.14; "soun"
    // is macOS's own name for sound.
    unsafe {
        msg_send![class!(AVCaptureDevice), authorizationStatusForMediaType: ns_string!("soun")]
    }
}

pub fn microphone_refused() -> bool {
    matches!(microphone(), 1 | 2)
}

pub fn ask_microphone() {
    if microphone() == 0 {
        let block = RcBlock::new(|_: Bool| {});
        // SAFETY: as above; macOS keeps its own copy of the block.
        unsafe {
            let _: () = msg_send![
                class!(AVCaptureDevice),
                requestAccessForMediaType: ns_string!("soun"),
                completionHandler: &*block
            ];
        }
    }
}
