//! The small bubble with the words, low in the middle of the screen. It never
//! takes the keyboard, and clicks go through it.

use std::{
    cell::RefCell,
    ptr::{null, null_mut},
};

use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::{
        Dwm::{DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute},
        Gdi::{
            BeginPaint, BitBlt, CLEARTYPE_QUALITY, CreateCompatibleBitmap, CreateCompatibleDC,
            CreateFontW, CreateRoundRectRgn, CreateSolidBrush, DEFAULT_CHARSET, DT_CALCRECT,
            DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DeleteDC, DeleteObject, DrawTextW, EndPaint,
            FillRect, GetDC, GetMonitorInfoW, HDC, HFONT, InvalidateRect, MONITOR_DEFAULTTONEAREST,
            MONITORINFO, MonitorFromPoint, PAINTSTRUCT, ReleaseDC, SRCCOPY, SelectObject,
            SetBkMode, SetTextColor, SetWindowRgn, TRANSPARENT,
        },
    },
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
        WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, GetCursorPos, HWND_TOPMOST, LWA_ALPHA, RegisterClassW,
            SW_HIDE, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetLayeredWindowAttributes, SetWindowPos,
            ShowWindow, WM_ERASEBKGND, WM_PAINT, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
            WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
        },
    },
};

use super::wide;
use crate::app::Shown;

const HIGH: i32 = 44;
const SIDE: i32 = 18;
const BARS: [f32; 4] = [0.55, 1.0, 0.75, 0.4];
const BARS_WIDE: i32 = 34;
/// The bars alone.
const ONLY_BARS: i32 = 21;

/// Windows writes colours as blue, green, red.
const BLACK: u32 = 0x000A_0A0A;
const WHITE: u32 = 0x00FF_FFFF;
const BARS_COLOR: u32 = 0x00FA_FAFA;

/// What is painted when Windows asks.
struct Paint {
    words: Vec<u16>,
    bars: bool,
    level: f32,
    scale: f32,
    font: HFONT,
}

thread_local! {
    static PAINT: RefCell<Option<Paint>> = const { RefCell::new(None) };
}

pub struct Bubble {
    window: HWND,
    shown: Option<Shown>,
    level: f32,
    /// The screen's free part, and how big things are there.
    area: RECT,
    scale: f32,
    round: bool,
}

unsafe extern "system" fn message(window: HWND, kind: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match kind {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            PAINT.with(|paint| {
                if let Ok(paint) = paint.try_borrow() {
                    draw(window, paint.as_ref());
                }
            });
            0
        }
        // SAFETY: the values Windows gave.
        _ => unsafe { DefWindowProcW(window, kind, w, l) },
    }
}

/// One line of text, drawn or measured. Beside the bars there is often none:
/// then Windows is not asked, as it may look at the first letter even when it
/// is told that there are no letters, and an empty list points nowhere.
fn text(on: HDC, words: &[u16], place: &mut RECT, how: u32) {
    if words.is_empty() {
        return;
    }
    // SAFETY: the letters and their number are right.
    unsafe {
        DrawTextW(
            on,
            words.as_ptr(),
            words.len() as i32,
            place,
            DT_SINGLELINE | DT_NOPREFIX | how,
        )
    };
}

fn draw(window: HWND, paint: Option<&Paint>) {
    // SAFETY: everything made here is used and given back here.
    unsafe {
        let mut state: PAINTSTRUCT = std::mem::zeroed();
        let screen = BeginPaint(window, &mut state);
        let mut all: RECT = std::mem::zeroed();
        windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect(window, &mut all);
        // First beside the screen, so nothing blinks.
        let ours = CreateCompatibleDC(screen);
        let picture = CreateCompatibleBitmap(screen, all.right, all.bottom);
        let before = SelectObject(ours, picture);
        let fill = |area: &RECT, color| {
            let brush = CreateSolidBrush(color);
            FillRect(ours, area, brush);
            DeleteObject(brush);
        };
        fill(&all, BLACK);
        if let Some(paint) = paint {
            let px = |n: f32| (n * paint.scale).round() as i32;
            let mut left = px(SIDE as f32);
            if paint.bars {
                for (i, part) in BARS.iter().enumerate() {
                    let high = px(4.0 + paint.level * part * 18.0);
                    let x = left + px(i as f32 * 6.0);
                    let top = (all.bottom - high) / 2;
                    let bar = RECT {
                        left: x,
                        top,
                        right: x + px(3.0),
                        bottom: top + high,
                    };
                    fill(&bar, BARS_COLOR);
                }
                left += px(BARS_WIDE as f32);
            }
            let old = SelectObject(ours, paint.font);
            SetBkMode(ours, TRANSPARENT as i32);
            SetTextColor(ours, WHITE);
            let mut place = RECT { left, ..all };
            text(ours, &paint.words, &mut place, DT_VCENTER);
            SelectObject(ours, old);
        }
        BitBlt(screen, 0, 0, all.right, all.bottom, ours, 0, 0, SRCCOPY);
        SelectObject(ours, before);
        DeleteObject(picture);
        DeleteDC(ours);
        EndPaint(window, &state);
    }
}

impl Bubble {
    pub fn new() -> Self {
        // SAFETY: names that live through the calls; our own window.
        let (window, round) = unsafe {
            let module = GetModuleHandleW(null());
            let name = wide("JustSpeakBubble");
            let class = WNDCLASSW {
                lpfnWndProc: Some(message),
                hInstance: module,
                lpszClassName: name.as_ptr(),
                ..std::mem::zeroed()
            };
            RegisterClassW(&class);
            let window = CreateWindowExW(
                WS_EX_LAYERED
                    | WS_EX_TRANSPARENT
                    | WS_EX_TOPMOST
                    | WS_EX_NOACTIVATE
                    | WS_EX_TOOLWINDOW,
                name.as_ptr(),
                null(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                module,
                null(),
            );
            SetLayeredWindowAttributes(window, 0, 246, LWA_ALPHA);
            // Smooth corners, from Windows 11 on.
            let kind = DWMWCP_ROUND;
            let round = DwmSetWindowAttribute(
                window,
                DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                (&raw const kind).cast(),
                size_of_val(&kind) as u32,
            ) == 0;
            (window, round)
        };
        Self {
            window,
            shown: None,
            level: 0.0,
            // SAFETY: four numbers.
            area: unsafe { std::mem::zeroed() },
            scale: 1.0,
            round,
        }
    }

    pub fn show(&mut self, shown: Option<&Shown>) {
        let Some(shown) = shown else {
            if self.shown.take().is_some() {
                self.level = 0.0;
                // SAFETY: our own window.
                unsafe { ShowWindow(self.window, SW_HIDE) };
            }
            return;
        };
        if self.shown.is_none() {
            self.find_screen();
        }
        let bars = shown.level.is_some();
        self.level = shown.level.unwrap_or(0.0).max(self.level * 0.85);
        let other = |old: &Shown| old.words != shown.words || old.level.is_some() != bars;
        if self.shown.as_ref().is_none_or(other) {
            self.place(shown, bars);
        } else {
            PAINT.with(|paint| {
                if let Some(paint) = paint.borrow_mut().as_mut() {
                    paint.level = self.level;
                }
            });
        }
        // SAFETY: our own window, all of it.
        unsafe { InvalidateRect(self.window, null(), 0) };
        self.shown = Some(shown.clone());
    }

    /// The one with the mouse.
    fn find_screen(&mut self) {
        // SAFETY: plain questions into values of our own.
        unsafe {
            let mut at: POINT = std::mem::zeroed();
            GetCursorPos(&mut at);
            let monitor = MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST);
            let mut info: MONITORINFO = std::mem::zeroed();
            info.cbSize = size_of::<MONITORINFO>() as u32;
            GetMonitorInfoW(monitor, &mut info);
            self.area = info.rcWork;
            let (mut x, mut y) = (96, 96);
            GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y);
            self.scale = x as f32 / 96.0;
        }
    }

    fn place(&self, shown: &Shown, bars: bool) {
        let px = |n: i32| (n as f32 * self.scale).round() as i32;
        let words: Vec<u16> = shown.words.encode_utf16().collect();
        // SAFETY: what is made is kept in PAINT or given back.
        unsafe {
            // It has Bangla and Latin letters, on every Windows since 8.
            let name = wide("Nirmala UI");
            let font = CreateFontW(
                -px(16),
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                0,
                0,
                CLEARTYPE_QUALITY as u32,
                0,
                name.as_ptr(),
            );
            let screen = GetDC(self.window);
            let old = SelectObject(screen, font);
            let mut size: RECT = std::mem::zeroed();
            text(screen, &words, &mut size, DT_CALCRECT);
            SelectObject(screen, old);
            ReleaseDC(self.window, screen);
            let wide = if words.is_empty() {
                px(2 * SIDE + ONLY_BARS)
            } else {
                px(2 * SIDE + if bars { BARS_WIDE } else { 0 }) + size.right
            };
            let high = px(HIGH);
            PAINT.with(|paint| {
                let new = Paint {
                    words,
                    bars,
                    level: self.level,
                    scale: self.scale,
                    font,
                };
                if let Some(old) = paint.borrow_mut().replace(new) {
                    DeleteObject(old.font);
                }
            });
            if !self.round {
                // Windows owns it from here.
                let shape = CreateRoundRectRgn(0, 0, wide + 1, high + 1, high, high);
                SetWindowRgn(self.window, shape, 0);
            }
            let area = &self.area;
            SetWindowPos(
                self.window,
                HWND_TOPMOST,
                area.left + (area.right - area.left - wide) / 2,
                area.bottom - px(72) - high,
                wide,
                high,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    }
}
