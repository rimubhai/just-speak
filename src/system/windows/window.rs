//! Just Speak's window and the page in it, which Windows' own Edge shows: a small
//! panel beside its icon near the clock, or a large window. It is made when it
//! is first opened; closing it leaves Just Speak running.

use std::{
    num::NonZeroIsize,
    path::PathBuf,
    ptr::null_mut,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

use raw_window_handle::{
    HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle,
};
use serde_json::Value;
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::{
        Dwm::{
            DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DEFAULT,
            DWMWCP_ROUND, DwmSetWindowAttribute,
        },
        Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromRect},
    },
    System::{
        LibraryLoader::GetModuleHandleW,
        Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW},
    },
    UI::{
        HiDpi::{AdjustWindowRectExForDpi, GetDpiForSystem, GetDpiForWindow},
        WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, GA_ROOTOWNER, GWL_STYLE, GetAncestor, GetWindowRect,
            HWND_NOTOPMOST, HWND_TOPMOST, IDC_ARROW, IsIconic, IsWindowVisible, IsZoomed,
            LoadCursorW, LoadIconW, MB_ICONWARNING, MINMAXINFO, MessageBoxW, RegisterClassW,
            SW_HIDE, SW_RESTORE, SW_SHOW, SWP_FRAMECHANGED, SWP_NOACTIVATE, SetForegroundWindow,
            SetWindowLongPtrW, SetWindowPos, ShowWindow, WA_INACTIVE, WM_ACTIVATE, WM_CLOSE,
            WM_GETMINMAXINFO, WM_SETFOCUS, WNDCLASSW, WS_BORDER, WS_CLIPCHILDREN, WS_MINIMIZEBOX,
            WS_OVERLAPPEDWINDOW, WS_POPUP,
        },
    },
};
use wry::{
    Theme, WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows,
};

use super::{wide, with};
use crate::page;

pub struct Window {
    window: HWND,
    page: WebView,
    /// What the page was told last.
    live: Value,
    /// The page is there and listens.
    ready: bool,
    /// Where the user left the large window.
    place: Option<RECT>,
    /// When it was put away.
    away: Option<Instant>,
    /// What the page shall show once it is there.
    first: Option<Value>,
}

/// It is the panel now. Windows asks this while the window is changed.
static SMALL: AtomicBool = AtomicBool::new(true);

/// The sizes of both, and how far the panel stays from the edges, on a screen
/// of 96 dots an inch.
const PANEL: (i32, i32) = (400, 580);
const LARGE: (i32, i32) = (1020, 700);
const EDGE: i32 = 12;
/// The large one cannot be made an icon in the taskbar, as it has none there.
const NORMAL: u32 = WS_OVERLAPPEDWINDOW & !WS_MINIMIZEBOX;

struct Handle(NonZeroIsize);

impl HasWindowHandle for Handle {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let handle = RawWindowHandle::Win32(Win32WindowHandle::new(self.0));
        // SAFETY: the window lives as long as the program.
        Ok(unsafe { WindowHandle::borrow_raw(handle) })
    }
}

unsafe extern "system" fn message(window: HWND, kind: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match kind {
        WM_CLOSE => {
            // SAFETY: our own window.
            super::closed();
            0
        }
        WM_ACTIVATE if w as u32 & 0xffff == WA_INACTIVE => {
            // Not for a list that the page itself opens.
            // SAFETY: plain questions; `l` is a window or nothing.
            let own = unsafe { l != 0 && GetAncestor(l as HWND, GA_ROOTOWNER) == window };
            if !own {
                super::left();
            }
            0
        }
        WM_GETMINMAXINFO if !SMALL.load(Ordering::Relaxed) => {
            // SAFETY: Windows gives this for this message.
            unsafe {
                let dots = GetDpiForWindow(window).max(96) as i32;
                let sizes = &mut *(l as *mut MINMAXINFO);
                sizes.ptMinTrackSize.x = 780 * dots / 96;
                sizes.ptMinTrackSize.y = 520 * dots / 96;
            }
            0
        }
        WM_SETFOCUS => {
            // The keyboard is for the page.
            with(|win| win.page.as_ref().map(|page| page.page.focus()));
            0
        }
        // SAFETY: the values Windows gave.
        _ => unsafe { DefWindowProcW(window, kind, w, l) },
    }
}

fn theme(look: &str) -> Theme {
    match look {
        "light" => Theme::Light,
        "dark" => Theme::Dark,
        _ => Theme::Auto,
    }
}

fn dark(look: &str) -> bool {
    match look {
        "light" => false,
        "dark" => true,
        _ => {
            let (mut light, mut size) = (1_u32, 4_u32);
            // SAFETY: the value is as large as is said.
            unsafe {
                RegGetValueW(
                    HKEY_CURRENT_USER,
                    wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize").as_ptr(),
                    wide("AppsUseLightTheme").as_ptr(),
                    RRF_RT_REG_DWORD,
                    null_mut(),
                    (&raw mut light).cast(),
                    &mut size,
                );
            }
            light == 0
        }
    }
}

impl Window {
    /// Windows calls us again while this is made, so nothing may be held.
    /// `owner`: a window that is never shown, so this one has no button in the
    /// taskbar.
    pub fn new(owner: HWND, look: &str, folder: PathBuf) -> Option<Self> {
        // SAFETY: plain calls with names that live through them.
        let window = unsafe {
            let module = GetModuleHandleW(std::ptr::null());
            let name = wide("JustSpeakPage");
            let class = WNDCLASSW {
                lpfnWndProc: Some(message),
                hInstance: module,
                hIcon: LoadIconW(module, 1 as *const u16),
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                lpszClassName: name.as_ptr(),
                ..std::mem::zeroed()
            };
            RegisterClassW(&class);
            CreateWindowExW(
                0,
                name.as_ptr(),
                wide("Just Speak").as_ptr(),
                WS_POPUP | WS_BORDER | WS_CLIPCHILDREN,
                0,
                0,
                PANEL.0,
                PANEL.1,
                owner,
                null_mut(),
                module,
                std::ptr::null(),
            )
        };
        let handle = Handle(NonZeroIsize::new(window as isize)?);
        let mut own = WebContext::new(Some(folder));
        let page = WebViewBuilder::new_with_web_context(&mut own)
            .with_theme(theme(look))
            .with_browser_accelerator_keys(false)
            .with_ipc_handler(|message| super::asked(message.body()))
            .with_html(page::HTML)
            .build(&handle);
        let Ok(page) = page else {
            // SAFETY: texts that live through the call.
            unsafe {
                MessageBoxW(
                    null_mut(),
                    wide("Just Speak's window needs Microsoft Edge WebView2. Get it from Microsoft and open Just Speak again.\n\nSpeaking in other apps works without it.").as_ptr(),
                    wide("Just Speak").as_ptr(),
                    MB_ICONWARNING,
                );
            }
            return None;
        };
        let window = Self {
            window,
            page,
            live: Value::Null,
            ready: false,
            place: None,
            away: None,
            first: None,
        };
        window.look(look);
        Some(window)
    }

    pub fn itself(&self) -> HWND {
        self.window
    }

    pub fn visible(&self) -> bool {
        // SAFETY: plain questions about our own window.
        unsafe { IsWindowVisible(self.window) != 0 && IsIconic(self.window) == 0 }
    }

    pub fn look(&self, look: &str) {
        let _ = self.page.set_theme(theme(look));
        let dark = i32::from(dark(look));
        // SAFETY: the value lives through the call.
        unsafe {
            DwmSetWindowAttribute(
                self.window,
                DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
                (&raw const dark).cast(),
                4,
            );
        }
    }

    /// Remember where the large window is, before it goes.
    pub fn keep_place(&mut self) {
        // SAFETY: our own window; the place lives through the call.
        unsafe {
            if !small() && self.visible() && IsZoomed(self.window) == 0 {
                let mut place = std::mem::zeroed();
                GetWindowRect(self.window, &mut place);
                self.place = Some(place);
            }
        }
    }

    pub fn put_away(&mut self) {
        self.keep_place();
        self.away = Some(Instant::now());
    }

    /// Just now: then the same click that put it away does not open it again.
    pub fn just_away(&self) -> bool {
        self.away
            .is_some_and(|away| away.elapsed() < Duration::from_millis(400))
    }

    pub fn place(&self) -> Option<RECT> {
        self.place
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

    fn run(&self, news: &Value) {
        let _ = self.page.evaluate_script(&format!("justSpeak({news})"));
    }

    /// Everything, once the page asks for it.
    pub fn begin(&mut self, all: Value) {
        self.ready = true;
        self.live = Value::Null;
        self.run(&serde_json::json!({ "all": all, "small": small() }));
        if let Some(first) = self.first.take() {
            self.run(&first);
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
}

pub fn small() -> bool {
    SMALL.load(Ordering::Relaxed)
}

pub fn hide(window: HWND) {
    // SAFETY: our own window.
    unsafe { ShowWindow(window, SW_HIDE) };
}

/// The panel beside the icon, or the large window where the user left it.
/// Windows calls us again in here, so nothing may be held.
pub fn show(window: HWND, panel: bool, icon: Option<RECT>, left_at: Option<RECT>) {
    let stays = !panel && !small();
    SMALL.store(panel, Ordering::Relaxed);
    // SAFETY: our own window, with values that live through the calls.
    unsafe {
        if !(stays && (IsWindowVisible(window) != 0 || IsIconic(window) != 0)) {
            if IsZoomed(window) != 0 {
                ShowWindow(window, SW_RESTORE);
            }
            let style = WS_CLIPCHILDREN | if panel { WS_POPUP | WS_BORDER } else { NORMAL };
            ShowWindow(window, SW_HIDE);
            SetWindowLongPtrW(window, GWL_STYLE, style as isize);
            // Windows 10 does not know this, and nothing happens there.
            let corner = if panel { DWMWCP_ROUND } else { DWMWCP_DEFAULT };
            DwmSetWindowAttribute(
                window,
                DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                (&raw const corner).cast(),
                4,
            );
            let dots = match GetDpiForWindow(window) {
                0 => GetDpiForSystem(),
                dots => dots,
            };
            let near = icon.unwrap_or_default();
            let mut screen = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..std::mem::zeroed()
            };
            GetMonitorInfoW(
                MonitorFromRect(&near, MONITOR_DEFAULTTOPRIMARY),
                &mut screen,
            );
            let place = if panel {
                beside(screen.rcWork, icon, dots as i32)
            } else {
                left_at.unwrap_or_else(|| {
                    let mut size = middle(screen.rcWork, dots as i32);
                    AdjustWindowRectExForDpi(&mut size, NORMAL, 0, 0, dots);
                    size
                })
            };
            SetWindowPos(
                window,
                if panel { HWND_TOPMOST } else { HWND_NOTOPMOST },
                place.left,
                place.top,
                place.right - place.left,
                place.bottom - place.top,
                SWP_FRAMECHANGED | SWP_NOACTIVATE,
            );
        }
        ShowWindow(
            window,
            if IsIconic(window) != 0 {
                SW_RESTORE
            } else {
                SW_SHOW
            },
        );
        SetForegroundWindow(window);
    }
    with(|win| {
        if let Some(page) = &win.page {
            page.tell(&serde_json::json!({ "small": panel }));
        }
    });
}

/// The place of the panel: as near to the icon as the screen lets it.
fn beside(room: RECT, icon: Option<RECT>, dots: i32) -> RECT {
    let edge = EDGE * dots / 96;
    let wide = PANEL.0 * dots / 96;
    let high = (PANEL.1 * dots / 96).min(room.bottom - room.top - 2 * edge);
    // Where the clock usually is.
    let icon = icon.unwrap_or(RECT {
        left: room.right,
        top: room.bottom,
        right: room.right,
        bottom: room.bottom,
    });
    let last = room.right - edge - wide;
    let left = ((icon.left + icon.right - wide) / 2).min(last);
    let left = left.max(room.left + edge);
    // The taskbar can also be at the top.
    let top = if icon.top + icon.bottom < room.top + room.bottom {
        room.top + edge
    } else {
        room.bottom - edge - high
    };
    RECT {
        left,
        top,
        right: left + wide,
        bottom: top + high,
    }
}

fn middle(room: RECT, dots: i32) -> RECT {
    let wide = (LARGE.0 * dots / 96).min(room.right - room.left);
    let high = (LARGE.1 * dots / 96).min(room.bottom - room.top - 40 * dots / 96);
    let left = (room.left + room.right - wide) / 2;
    let top = (room.top + room.bottom - high) / 2;
    RECT {
        left,
        top,
        right: left + wide,
        bottom: top + high,
    }
}
