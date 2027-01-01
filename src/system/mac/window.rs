//! Just Speak's window and the page in it: a small panel under its icon in the menu
//! bar, or a large window. It is made when it is first opened; closing it
//! leaves Just Speak running.

use std::time::{Duration, Instant};

use objc2::{
    MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{NSObject, NSObjectProtocol, ProtocolObject},
};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
    NSApplication, NSBackingStoreType, NSColor, NSEvent, NSScreen, NSWindow, NSWindowButton,
    NSWindowCollectionBehavior, NSWindowDelegate, NSWindowStyleMask, NSWindowTitleVisibility,
};
use objc2_foundation::{
    NSNotification, NSNumber, NSObjectNSKeyValueCoding, NSPoint, NSRect, NSSize, NSString,
    ns_string,
};
use objc2_web_kit::{
    WKScriptMessage, WKScriptMessageHandler, WKUserContentController, WKWebView,
    WKWebViewConfiguration,
};
use serde_json::Value;

use crate::page;

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "JustSpeakPage"]
    struct Hears;

    // SAFETY: nothing to keep to.
    unsafe impl NSObjectProtocol for Hears {}

    // SAFETY: the method has the arguments the protocol gives.
    unsafe impl NSWindowDelegate for Hears {
        #[unsafe(method(windowWillClose:))]
        fn closes(&self, _: &NSNotification) {
            super::closed();
        }

        #[unsafe(method(windowDidResignKey:))]
        fn left(&self, _: &NSNotification) {
            super::left();
        }
    }

    // SAFETY: the method has the arguments the protocol gives.
    unsafe impl WKScriptMessageHandler for Hears {
        #[unsafe(method(userContentController:didReceiveScriptMessage:))]
        fn hears(&self, _: &WKUserContentController, message: &WKScriptMessage) {
            // SAFETY: a plain question.
            let body = unsafe { message.body() };
            if let Ok(text) = body.downcast::<NSString>() {
                super::asked(&text.to_string());
            }
        }
    }
);

pub struct Window {
    window: Retained<NSWindow>,
    page: Retained<WKWebView>,
    /// The window tells it, and does not keep it.
    _hears: Retained<Hears>,
    /// What the page was told last.
    live: Value,
    /// The page is there and listens.
    ready: bool,
    small: bool,
    /// When it was put away.
    away: Option<Instant>,
    /// What the page shall show once it is there.
    first: Option<Value>,
}

/// The size of the panel, and how far it stays from the edges.
const PANEL: NSSize = NSSize {
    width: 400.0,
    height: 580.0,
};
const EDGE: f64 = 8.0;
const LARGE: NSSize = NSSize {
    width: 1020.0,
    height: 700.0,
};
/// Where macOS keeps the place of the large window.
const NAME: &str = "JustSpeak";

impl Window {
    pub fn new(mtm: MainThreadMarker) -> Self {
        let area = NSRect::new(NSPoint::new(0.0, 0.0), PANEL);
        // SAFETY: the usual way to make a window. It is kept, so closing it
        // must not free it.
        let window = unsafe {
            let window = NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                area,
                NSWindowStyleMask::Titled
                    | NSWindowStyleMask::Closable
                    | NSWindowStyleMask::FullSizeContentView,
                NSBackingStoreType::Buffered,
                false,
            );
            window.setReleasedWhenClosed(false);
            window
        };
        window.setTitle(ns_string!("Just Speak"));
        window.setTitleVisibility(NSWindowTitleVisibility::Hidden);
        window.setTitlebarAppearsTransparent(true);
        // It has no icon in the Dock, so it comes to where the user is.
        window.setCollectionBehavior(
            NSWindowCollectionBehavior::MoveToActiveSpace
                | NSWindowCollectionBehavior::FullScreenAuxiliary,
        );
        window.setBackgroundColor(Some(&NSColor::windowBackgroundColor()));
        // SAFETY: the usual way to make a page; the names are macOS's own.
        let (page, hears) = unsafe {
            let hears: Retained<Hears> = msg_send![super(Hears::alloc(mtm).set_ivars(())), init];
            let choices = WKWebViewConfiguration::new(mtm);
            choices
                .userContentController()
                .addScriptMessageHandler_name(
                    ProtocolObject::from_ref(&*hears),
                    ns_string!("justSpeak"),
                );
            let page =
                WKWebView::initWithFrame_configuration(WKWebView::alloc(mtm), area, &choices);
            // No white flash before it is drawn.
            page.setValue_forKey(
                Some(&NSNumber::new_bool(false)),
                ns_string!("drawsBackground"),
            );
            page.loadHTMLString_baseURL(&NSString::from_str(page::HTML), None);
            (page, hears)
        };
        window.setContentView(Some(&page));
        window.setDelegate(Some(ProtocolObject::from_ref(&*hears)));
        Self {
            window,
            page,
            _hears: hears,
            live: Value::Null,
            ready: false,
            small: true,
            away: None,
            first: None,
        }
    }

    pub fn small(&self) -> bool {
        self.small
    }

    /// The panel, under the icon at this place on the screen.
    pub fn open_small(&mut self, icon: Option<NSRect>) {
        self.shape(true);
        if let Some(place) = under(icon, self.window.mtm()) {
            self.window.setFrame_display(place, true);
        }
        self.front();
    }

    pub fn open_large(&mut self) {
        if self.small || !self.visible() {
            self.shape(false);
            // Where the user left it.
            if !self.window.setFrameUsingName(&NSString::from_str(NAME)) {
                self.window.setContentSize(LARGE);
                self.window.center();
            }
        }
        self.front();
    }

    fn shape(&mut self, small: bool) {
        self.keep_place();
        self.small = small;
        // Not to be made small in the Dock, where it has no icon.
        let more = NSWindowStyleMask::Resizable;
        let mask = self.window.styleMask();
        self.window.setStyleMask(if small {
            NSWindowStyleMask(mask.0 & !more.0)
        } else {
            mask | more
        });
        for button in [
            NSWindowButton::CloseButton,
            NSWindowButton::MiniaturizeButton,
            NSWindowButton::ZoomButton,
        ] {
            if let Some(button) = self.window.standardWindowButton(button) {
                button.setHidden(small);
            }
        }
        self.window.setMovable(!small);
        // The panel is above all others, as a menu is.
        self.window.setLevel(if small { 101 } else { 0 });
        self.window.setContentMinSize(if small {
            PANEL
        } else {
            NSSize::new(760.0, 480.0)
        });
        self.tell(&serde_json::json!({ "small": small }));
    }

    /// Of the large one, for the next time.
    pub fn keep_place(&self) {
        if !self.small && self.visible() {
            self.window.saveFrameUsingName(&NSString::from_str(NAME));
        }
    }

    /// Put it away, and the program before it is in front again.
    pub fn hide(&mut self) {
        self.keep_place();
        self.window.orderOut(None);
        self.away = Some(Instant::now());
        let application = NSApplication::sharedApplication(self.window.mtm());
        if application.isActive() {
            application.hide(None);
        }
    }

    /// Just now: then the same click that put it away does not open it again.
    pub fn just_away(&self) -> bool {
        self.away
            .is_some_and(|away| away.elapsed() < Duration::from_millis(300))
    }

    /// Open this part of the page, now or when it is there.
    pub fn go_to(&mut self, part: &str) {
        let news = serde_json::json!({ "open": part });
        if self.ready {
            self.run(&news);
        } else {
            self.first = Some(news);
        }
    }

    fn front(&self) {
        let application = NSApplication::sharedApplication(self.window.mtm());
        #[allow(deprecated)]
        application.activateIgnoringOtherApps(true);
        self.window.makeKeyAndOrderFront(None);
        self.window.makeFirstResponder(Some(&self.page));
    }

    pub fn visible(&self) -> bool {
        self.window.isVisible()
    }

    /// `light`, `dark`, or anything else for the computer's own.
    pub fn look(&self, look: &str) {
        // SAFETY: names macOS gives.
        let name = unsafe {
            match look {
                "light" => Some(NSAppearanceNameAqua),
                "dark" => Some(NSAppearanceNameDarkAqua),
                _ => None,
            }
        };
        let look = name.and_then(NSAppearance::appearanceNamed);
        self.window.setAppearance(look.as_deref());
    }

    fn run(&self, news: &Value) {
        let script = NSString::from_str(&format!("justSpeak({news})"));
        // SAFETY: what the script gives back is not asked for.
        unsafe {
            self.page
                .evaluateJavaScript_completionHandler(&script, None)
        };
    }

    /// Everything, once the page asks for it.
    pub fn begin(&mut self, all: Value) {
        self.ready = true;
        self.live = Value::Null;
        self.run(&serde_json::json!({ "all": all, "small": self.small }));
        if let Some(first) = self.first.take() {
            self.run(&first);
        }
        // To try the page: what a user would do, as a script.
        #[cfg(debug_assertions)]
        if let Some(script) = std::env::var_os("JUST_SPEAK_SCRIPT")
            && let Ok(script) = std::fs::read_to_string(script)
        {
            // SAFETY: what the script gives back is not asked for.
            unsafe {
                let script = NSString::from_str(&script);
                self.page
                    .evaluateJavaScript_completionHandler(&script, None);
            }
        }
    }

    pub fn tell(&self, news: &Value) {
        if self.ready {
            self.run(news);
        }
    }

    /// Only when something is different.
    pub fn live(&mut self, live: Value) {
        if self.ready && self.live != live {
            self.run(&serde_json::json!({ "live": live }));
            self.live = live;
        }
    }

    #[cfg(debug_assertions)]
    pub fn page(&self) -> Retained<WKWebView> {
        self.page.clone()
    }

    /// The window itself, for what must not happen while Just Speak is held.
    pub fn itself(&self) -> Retained<NSWindow> {
        self.window.clone()
    }
}

/// The place of the panel: under the icon, and inside its screen.
fn under(icon: Option<NSRect>, mtm: MainThreadMarker) -> Option<NSRect> {
    let holds = |screen: &NSScreen, icon: NSRect| {
        let (all, x) = (screen.frame(), icon.origin.x);
        let top = all.origin.y + all.size.height;
        x >= all.origin.x
            && x < all.origin.x + all.size.width
            // A new icon comes from a little above the screen.
            && (top - icon.origin.y).abs() < 80.0
    };
    let found = icon.and_then(|icon| {
        let screens = NSScreen::screens(mtm);
        let screen = screens.iter().find(|screen| holds(screen, icon))?;
        Some((screen, Some(icon)))
    });
    let (screen, icon) = found.or_else(|| Some((NSScreen::mainScreen(mtm)?, None)))?;
    Some(place(screen.visibleFrame(), icon))
}

fn place(room: NSRect, icon: Option<NSRect>) -> NSRect {
    let right = room.origin.x + room.size.width - PANEL.width - EDGE;
    let x = icon.map_or(right, |icon| {
        (icon.origin.x + (icon.size.width - PANEL.width) / 2.0)
            .min(right)
            .max(room.origin.x + EDGE)
    });
    let high = PANEL.height.min(room.size.height - 2.0 * EDGE);
    let y = room.origin.y + room.size.height - high - EDGE / 2.0;
    NSRect::new(
        NSPoint::new(x.round(), y.round()),
        NSSize::new(PANEL.width, high),
    )
}

/// Follow the mouse until its button is let go.
pub fn drag(window: &NSWindow) {
    let event = NSApplication::sharedApplication(window.mtm()).currentEvent();
    if NSEvent::pressedMouseButtons() & 1 == 1
        && let Some(event) = event
    {
        window.performWindowDragWithEvent(&event);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panel_is_under_its_icon_and_on_the_screen() {
        let rect = |x, y, w, h| NSRect::new(NSPoint::new(x, y), NSSize::new(w, h));
        let room = rect(0.0, 0.0, 1440.0, 870.0);
        let at = |x| place(room, Some(rect(x, 872.0, 30.0, 24.0)));
        assert_eq!(at(700.0).origin, NSPoint::new(515.0, 286.0));
        // Near an edge it stays inside.
        assert_eq!(at(1400.0).origin.x, 1032.0);
        assert_eq!(at(20.0).origin.x, 8.0);
        assert_eq!(place(room, None).origin.x, 1032.0);
        // A low screen makes it lower.
        assert_eq!(place(rect(0.0, 0.0, 800.0, 400.0), None).size.height, 384.0);
    }
}
