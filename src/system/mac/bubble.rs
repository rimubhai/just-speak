//! The small bubble with the words, low in the middle of the screen. It never
//! takes the keyboard, and clicks go through it.

use objc2::{MainThreadMarker, MainThreadOnly, rc::Retained};
use objc2_app_kit::{
    NSBackingStoreType, NSBox, NSBoxType, NSColor, NSEvent, NSFont, NSPanel, NSScreen, NSTextField,
    NSTitlePosition, NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

use crate::app::Shown;

const HIGH: f64 = 44.0;
const SIDE: f64 = 18.0;
const BAR: f64 = 3.0;
const BARS: [f32; 4] = [0.55, 1.0, 0.75, 0.4];
/// The bars and the room after them.
const BARS_WIDE: f64 = 34.0;
/// The bars alone.
const ONLY_BARS: f64 = 21.0;

pub struct Bubble {
    panel: Retained<NSPanel>,
    bars: Vec<Retained<NSBox>>,
    words: Retained<NSTextField>,
    shown: Option<Shown>,
    level: f32,
}

fn rect(x: f64, y: f64, wide: f64, high: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(wide, high))
}

fn filled(mtm: MainThreadMarker, color: &NSColor, corner: f64) -> Retained<NSBox> {
    let one = NSBox::initWithFrame(NSBox::alloc(mtm), rect(0.0, 0.0, 1.0, 1.0));
    one.setBoxType(NSBoxType::Custom);
    one.setTitlePosition(NSTitlePosition::NoTitle);
    one.setBorderWidth(0.0);
    one.setContentViewMargins(NSSize::new(0.0, 0.0));
    one.setCornerRadius(corner);
    one.setFillColor(color);
    one
}

impl Bubble {
    pub fn new(mtm: MainThreadMarker) -> Self {
        let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
            NSPanel::alloc(mtm),
            rect(0.0, 0.0, 100.0, HIGH),
            NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
            NSBackingStoreType::Buffered,
            false,
        );
        panel.setOpaque(false);
        panel.setBackgroundColor(Some(&NSColor::clearColor()));
        panel.setHasShadow(true);
        panel.setIgnoresMouseEvents(true);
        panel.setHidesOnDeactivate(false);
        // It stays when Just Speak's window is put away.
        panel.setCanHide(false);
        // Above full-screen apps.
        panel.setLevel(1000);
        panel.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::Stationary,
        );
        let black = NSColor::colorWithSRGBRed_green_blue_alpha(0.04, 0.04, 0.04, 0.96);
        let back = filled(mtm, &black, HIGH / 2.0);
        panel.setContentView(Some(&back));
        let white = NSColor::colorWithSRGBRed_green_blue_alpha(0.98, 0.98, 0.98, 1.0);
        let bars: Vec<_> = BARS
            .iter()
            .map(|_| filled(mtm, &white, BAR / 2.0))
            .collect();
        let words = NSTextField::labelWithString(&NSString::from_str(""), mtm);
        words.setFont(Some(&NSFont::systemFontOfSize(16.0)));
        words.setTextColor(Some(&NSColor::whiteColor()));
        for bar in &bars {
            back.addSubview(bar);
        }
        back.addSubview(&words);
        Self {
            panel,
            bars,
            words,
            shown: None,
            level: 0.0,
        }
    }

    pub fn show(&mut self, shown: Option<&Shown>) {
        let Some(shown) = shown else {
            if self.shown.take().is_some() {
                self.panel.orderOut(None);
                self.level = 0.0;
            }
            return;
        };
        let new = self.shown.is_none();
        self.draw(shown);
        if new {
            self.panel.orderFrontRegardless();
        }
    }

    pub fn draw(&mut self, shown: &Shown) {
        let new = self.shown.is_none();
        let bars = shown.level.is_some();
        // Up at once, down slowly.
        self.level = shown.level.unwrap_or(0.0).max(self.level * 0.85);
        let other = |old: &Shown| old.words != shown.words || old.level.is_some() != bars;
        if self.shown.as_ref().is_none_or(other) {
            self.words.setStringValue(&NSString::from_str(&shown.words));
            self.words.sizeToFit();
            let size = self.words.frame().size;
            let left = SIDE + if bars { BARS_WIDE } else { 0.0 };
            let wide = if shown.words.is_empty() {
                2.0 * SIDE + ONLY_BARS
            } else {
                left + size.width + SIDE
            };
            self.words.setHidden(shown.words.is_empty());
            self.words.setFrame(rect(
                left,
                ((HIGH - size.height) / 2.0).round(),
                size.width,
                size.height,
            ));
            self.place(wide, new);
        }
        for (i, (bar, part)) in self.bars.iter().zip(BARS).enumerate() {
            bar.setHidden(!bars);
            let high = 4.0 + f64::from(self.level * part) * 18.0;
            bar.setFrame(rect(SIDE + i as f64 * 6.0, (HIGH - high) / 2.0, BAR, high));
        }
        self.shown = Some(shown.clone());
    }

    /// In the middle of the screen with the mouse; it stays there.
    fn place(&self, wide: f64, new: bool) {
        let mtm = self.panel.mtm();
        let mouse = NSEvent::mouseLocation();
        let old = self.panel.frame();
        let middle = NSPoint::new(old.origin.x + old.size.width / 2.0, old.origin.y + 1.0);
        let at = if new { mouse } else { middle };
        let inside = |area: NSRect| {
            at.x >= area.origin.x
                && at.x < area.origin.x + area.size.width
                && at.y >= area.origin.y
                && at.y <= area.origin.y + area.size.height
        };
        let screens = NSScreen::screens(mtm);
        let screen = screens.iter().find(|screen| inside(screen.frame()));
        let Some(area) = screen
            .or_else(|| screens.firstObject())
            .map(|s| s.visibleFrame())
        else {
            return;
        };
        let x = (area.origin.x + (area.size.width - wide) / 2.0).round();
        let frame = rect(x, area.origin.y + 72.0, wide, HIGH);
        self.panel.setFrame_display(frame, true);
        self.panel.invalidateShadow();
    }
}
