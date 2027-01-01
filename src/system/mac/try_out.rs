//! By hand, only in a build for testing: `just-speak --try-writing` opens a small
//! window, holds Control and Option as a hand would, and writes into it.

use std::{thread, time::Duration};

use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSTextView, NSWindow,
    NSWindowStyleMask,
};
use objc2_core_graphics::{CGEvent, CGEventFlags, CGEventTapLocation};
use objc2_foundation::{NSDate, NSPoint, NSRect, NSRunLoop, NSSize, ns_string};

use super::{every, shortcut_down, write};
use crate::shortcut::Shortcut;

const WORDS: &str = "তোমার দেশের জন্য কি করতে পারো ঘণ্টায় ক্রেডিট ";

fn hold(down: bool) {
    let both = CGEventFlags::MaskControl | CGEventFlags::MaskAlternate;
    for (code, flags) in [(59, CGEventFlags::MaskControl), (58, both)] {
        let Some(event) = CGEvent::new_keyboard_event(None, code, down) else {
            return;
        };
        let flags = if down { flags } else { CGEventFlags::empty() };
        CGEvent::set_flags(Some(&event), flags);
        CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
    }
}

/// With `JUST_SPEAK_PICTURES` set to a folder: a picture of the page each second.
pub fn pictures() {
    let Some(folder) = std::env::var_os("JUST_SPEAK_PICTURES").map(std::path::PathBuf::from) else {
        return;
    };
    let number = std::cell::Cell::new(0);
    let timer = every(1.0, move || {
        number.set(number.get() + 1);
        let file = folder.join(format!("{}.tiff", number.get()));
        let Some(Some(page)) = super::with(|mac| mac.window.as_ref().map(|one| one.page())) else {
            return;
        };
        let done = block2::RcBlock::new(
            move |picture: *mut objc2_app_kit::NSImage, _: *mut objc2_foundation::NSError| {
                // SAFETY: macOS gives a picture or nothing.
                if let Some(data) =
                    unsafe { picture.as_ref() }.and_then(|one| one.TIFFRepresentation())
                {
                    let _ = std::fs::write(&file, data.to_vec());
                }
            },
        );
        // SAFETY: the block has the arguments macOS gives.
        unsafe { page.takeSnapshotWithConfiguration_completionHandler(None, &done) };
    });
    std::mem::forget(timer);
}

pub fn run() {
    let mtm = MainThreadMarker::new().expect("main runs on the first thread");
    if !write::allowed() {
        println!("not allowed here");
        return;
    }
    let application = NSApplication::sharedApplication(mtm);
    application.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    let area = NSRect::new(NSPoint::new(200.0, 300.0), NSSize::new(420.0, 90.0));
    // SAFETY: the usual way to make a window; it lives to the end of this.
    let window = unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(mtm),
            area,
            NSWindowStyleMask::Titled,
            NSBackingStoreType::Buffered,
            false,
        )
    };
    window.setTitle(ns_string!("Just Speak writes a test, 2 seconds"));
    let text = NSTextView::initWithFrame(NSTextView::alloc(mtm), area);
    window.setContentView(Some(&text));
    window.makeKeyAndOrderFront(None);
    window.makeFirstResponder(Some(&text));
    #[allow(deprecated)]
    application.activateIgnoringOtherApps(true);
    let timer = every(0.8, move || {
        static STEP: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        match STEP.fetch_add(1, std::sync::atomic::Ordering::Relaxed) {
            0 => {
                if !NSApplication::sharedApplication(MainThreadMarker::new().unwrap()).isActive() {
                    println!("the window is not in front");
                    std::process::exit(1);
                }
                hold(true);
                let writer = write::Writer::new();
                writer.write(WORDS.into());
                thread::spawn(move || {
                    thread::sleep(Duration::from_millis(500));
                    println!(
                        "held while writing: {}",
                        shortcut_down(&Shortcut::chosen("control+option"))
                    );
                    hold(false);
                    drop(writer);
                });
            }
            1 => {
                let got = text.string().to_string();
                println!("right: {}\n{got}", got == WORDS);
                std::process::exit(0);
            }
            _ => {}
        }
    });
    let _ = (&timer, &window, NSRunLoop::currentRunLoop(), NSDate::now());
    application.run();
}
