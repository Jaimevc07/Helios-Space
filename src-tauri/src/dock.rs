//! The dock window: in desktop mode the dock is its own transparent, always-on-top window along the bottom of
//! the primary monitor, so app windows never cover it (the desktop window itself lives under every app).
//!
//! - It is taller than the dock so tooltips and the bounce have room above it. Everywhere except the dock itself
//!   it is click-through: a poller follows the cursor and only catches the mouse while it is over the dock
//!   (the page reports the dock's rect with `set_dock_hit`).
//! - It never takes focus (WS_EX_NOACTIVATE), so the app you were using stays in front when you click the dock.
//! - Auto-hide: while an app window occupies the dock's place, the dock slides down leaving a sliver; touching
//!   the bottom edge brings it back. Apps get the whole screen (no space is reserved for the dock).
//! - When the app in front is truly full screen (video, presentation, game) the dock hides until it is not.
//!
//! The top bar (logo, clock, power) gets the same treatment: its own always-on-top window along the top edge,
//! registered as an AppBar so maximized apps start right below it, like the macOS menu bar.

use std::sync::Mutex;
use tauri::{AppHandle, Runtime};

pub const LABEL: &str = "dock";
/// Height of the dock window in CSS px: the dock itself (≈80) plus room above it for tooltips and the list of an
/// app's windows (click-through everywhere but the dock and that list).
const HEIGHT: f64 = 400.0;

/// Top bar windows: "topbar" on the primary monitor, "topbar-N" on the others.
pub const TOPBAR_LABEL: &str = "topbar";
/// Height of the top bar in CSS px (must match `.topbar` in styles.css).
pub const TOPBAR_HEIGHT: f64 = 34.0;
/// Where each top bar window must be (label, physical px: x, y, w, h).
static TOPBAR_PLACES: Mutex<Vec<(String, (i32, i32, i32, i32))>> = Mutex::new(Vec::new());

/// Dock geometry in CSS px (must match `.dock` in styles.css): its height and its gap to the bottom edge.
const DOCK_TALL: f64 = 66.0;
const DOCK_BOTTOM: f64 = 12.0;
/// Extra catch area around the dock.
const HIT_MARGIN: f64 = 6.0;

/// Dock rect inside the window, CSS px (x, y, w, h), as reported by the page.
static HIT: Mutex<Option<(f64, f64, f64, f64)>> = Mutex::new(None);
/// Dock window origin (physical px) and scale factor.
static ORIGIN: Mutex<(i32, i32, f64)> = Mutex::new((0, 0, 1.0));
/// Where the dock window must be (physical px: x, y, w, h). Windows pushes windows out of the AppBar strip we
/// reserve for the dock — exactly where the dock lives — so the poller keeps putting it back.
static PLACE: Mutex<Option<(i32, i32, i32, i32)>> = Mutex::new(None);

/// The open list of an app's windows above the dock, CSS px (x, y, w, h), while it shows.
static MENU: Mutex<Option<(f64, f64, f64, f64)>> = Mutex::new(None);

#[tauri::command]
pub fn set_dock_hit(x: f64, y: f64, w: f64, h: f64) {
    *HIT.lock().unwrap() = Some((x, y, w, h));
}

/// The page reports the windows list's rect while it is open (None when it closes): it catches the mouse too.
#[tauri::command]
pub fn set_dock_menu_hit(rect: Option<(f64, f64, f64, f64)>) {
    *MENU.lock().unwrap() = rect;
}

/// Create (or move) the dock window on `monitor`. Worker thread only: it may create a window.
#[cfg(windows)]
pub fn ensure<R: Runtime>(app: &AppHandle<R>, monitor: &tauri::Monitor) -> tauri::Result<()> {
    use tauri::{Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder};

    let scale = monitor.scale_factor();
    let (p, s) = (monitor.position(), monitor.size());
    let h = (HEIGHT * scale).round() as i32;
    let (x, y) = (p.x, p.y + s.height as i32 - h);

    let w = match app.get_webview_window(LABEL) {
        Some(w) => w,
        None => WebviewWindowBuilder::new(app, LABEL, WebviewUrl::default())
            .title("Helios Dock")
            .transparent(true)
            .decorations(false)
            .shadow(false)
            .resizable(false)
            .skip_taskbar(true)
            .always_on_top(true)
            .focused(false)
            .visible(false)
            .disable_drag_drop_handler()
            .build()?,
    };
    w.set_position(PhysicalPosition::new(x, y))?;
    w.set_size(PhysicalSize::new(s.width, h as u32))?;
    *ORIGIN.lock().unwrap() = (x, y, scale);
    *PLACE.lock().unwrap() = Some((x, y, s.width as i32, h));
    imp::no_activate(w.hwnd()?.0 as isize);
    imp::tool_window(w.hwnd()?.0 as isize);
    imp::click_through(w.hwnd()?.0 as isize, true);
    imp::show(w.hwnd()?.0 as isize);
    imp::start_poller(app.clone());
    Ok(())
}

/// Create (or move) a top bar window (`label`) along the top of `monitor`. Returns it as an AppBar to register.
/// Worker thread only: it may create a window.
#[cfg(windows)]
pub fn ensure_topbar<R: Runtime>(app: &AppHandle<R>, label: &str, monitor: &tauri::Monitor) -> tauri::Result<crate::taskbar::Bar> {
    use tauri::{Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder};

    let (p, s) = (monitor.position(), monitor.size());
    let h = (TOPBAR_HEIGHT * monitor.scale_factor()).round() as i32;
    let w = match app.get_webview_window(label) {
        Some(w) => w,
        None => WebviewWindowBuilder::new(app, label, WebviewUrl::default())
            .title("Helios Top Bar")
            // Transparent: the page draws frosted glass (the wallpaper behind it, blurred).
            .transparent(true)
            .decorations(false)
            .shadow(false)
            .resizable(false)
            .skip_taskbar(true)
            .always_on_top(true)
            .focused(false)
            .visible(false)
            .build()?,
    };
    w.set_position(PhysicalPosition::new(p.x, p.y))?;
    w.set_size(PhysicalSize::new(s.width, h as u32))?;
    {
        let mut places = TOPBAR_PLACES.lock().unwrap();
        places.retain(|(l, _)| l != label);
        places.push((label.to_string(), (p.x, p.y, s.width as i32, h)));
    }
    let raw = w.hwnd()?.0 as isize;
    imp::no_activate(raw);
    imp::tool_window(raw);
    imp::show(raw);
    imp::start_poller(app.clone());
    Ok(crate::taskbar::Bar { hwnd: raw, x: p.x, y: p.y, w: s.width as i32, px: h })
}

/// Close the top bars whose monitor is gone (labels not in `keep`).
pub fn close_topbars_except<R: Runtime>(app: &AppHandle<R>, keep: &[String]) {
    use tauri::Manager;
    for (label, w) in app.webview_windows() {
        if label.starts_with(TOPBAR_LABEL) && !keep.contains(&label) {
            let _ = w.destroy();
        }
    }
    TOPBAR_PLACES.lock().unwrap().retain(|(l, _)| keep.contains(l));
}

/// Remove the dock and top bar windows (back to windowed mode: both are drawn inside the main window again).
pub fn close<R: Runtime>(app: &AppHandle<R>) {
    use tauri::Manager;
    for (label, w) in app.webview_windows() {
        if label == LABEL || label.starts_with(TOPBAR_LABEL) {
            let _ = w.destroy();
        }
    }
    TOPBAR_PLACES.lock().unwrap().clear();
}

#[cfg(windows)]
pub(crate) mod imp {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;
    use tauri::Manager;
    use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, POINT, RECT, TRUE};
    use windows::core::BOOL;
    use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GWL_EXSTYLE, GetClassNameW, GetCursorPos, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect,
        GetWindowTextLengthW, IsIconic, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW, GWL_STYLE, WS_CAPTION,
        GetWindowThreadProcessId, HWND_TOPMOST, IsWindowVisible, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE,
        SetWindowLongPtrW, SetWindowPos, ShowWindow, WS_EX_NOACTIVATE, WS_EX_TOPMOST, WS_EX_LAYERED, WS_EX_TRANSPARENT,
        SetLayeredWindowAttributes, LWA_ALPHA,
    };

    fn hwnd(raw: isize) -> HWND {
        HWND(raw as *mut _)
    }

    pub fn no_activate(raw: isize) {
        unsafe {
            let ex = GetWindowLongPtrW(hwnd(raw), GWL_EXSTYLE);
            SetWindowLongPtrW(hwnd(raw), GWL_EXSTYLE, ex | WS_EX_NOACTIVATE.0 as isize);
        }
    }

    /// Mark a Helios surface (dock, top bar, widget, card, panel) as part of the shell, not an app: Tauri creates
    /// every window with WS_EX_APPWINDOW, so Windows tied each one to the virtual desktop where it first showed
    /// (cloaked on the others) and "Show desktop" (Win+D) hid the widgets for good. Tool windows are on every
    /// virtual desktop and Win+D leaves them alone.
    pub fn tool_window(raw: isize) {
        unsafe {
            let ex = GetWindowLongPtrW(hwnd(raw), GWL_EXSTYLE);
            let next = (ex | WS_EX_TOOLWINDOW.0 as isize) & !(WS_EX_APPWINDOW.0 as isize);
            if next != ex {
                SetWindowLongPtrW(hwnd(raw), GWL_EXSTYLE, next);
            }
        }
    }

    pub fn show(raw: isize) {
        unsafe {
            let _ = ShowWindow(hwnd(raw), SW_SHOWNOACTIVATE);
        }
    }

    /// Let clicks through (`on`) or catch them, by flipping only WS_EX_TRANSPARENT. Tauri's own
    /// `set_ignore_cursor_events` also toggles WS_EX_LAYERED and forces a frame change, which repaints the whole
    /// window: that was the flicker when the mouse entered or left the dock. The window keeps WS_EX_LAYERED (set
    /// once, fully opaque); without it WS_EX_TRANSPARENT would not let clicks through.
    pub fn click_through(raw: isize, on: bool) {
        unsafe {
            let ex = GetWindowLongPtrW(hwnd(raw), GWL_EXSTYLE);
            let mut next = ex | WS_EX_LAYERED.0 as isize;
            if on {
                next |= WS_EX_TRANSPARENT.0 as isize;
            } else {
                next &= !(WS_EX_TRANSPARENT.0 as isize);
            }
            if next != ex {
                if ex & WS_EX_LAYERED.0 as isize == 0 {
                    SetWindowLongPtrW(hwnd(raw), GWL_EXSTYLE, next);
                    let _ = SetLayeredWindowAttributes(hwnd(raw), COLORREF(0), 255, LWA_ALPHA);
                } else {
                    SetWindowLongPtrW(hwnd(raw), GWL_EXSTYLE, next);
                }
            }
        }
    }

    /// Back to its place, and still topmost (some apps take topmost for themselves).
    fn keep_in_place(raw: isize, place: Option<(i32, i32, i32, i32)>) {
        let Some((x, y, w, h)) = place else { return };
        unsafe {
            let mut r = RECT::default();
            let _ = GetWindowRect(hwnd(raw), &mut r);
            let topmost = GetWindowLongPtrW(hwnd(raw), GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0;
            if r.left != x || r.top != y || r.right - r.left != w || r.bottom - r.top != h || !topmost {
                let _ = SetWindowPos(hwnd(raw), Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE);
            }
        }
    }

    /// Is the cursor (screen px) over the dock? Horizontal extent from the page (it changes with the apps);
    /// vertical extent fixed — the dock always sits DOCK_BOTTOM above the window's bottom edge, so a stale or
    /// mid-animation report can never move it.
    fn cursor_over_dock() -> bool {
        let Some((x, _, w, _)) = *HIT.lock().unwrap() else { return false };
        let (y, h) = (HEIGHT - DOCK_BOTTOM - DOCK_TALL - HIT_MARGIN, DOCK_TALL + DOCK_BOTTOM + HIT_MARGIN);
        let (ox, oy, scale) = *ORIGIN.lock().unwrap();
        let mut pt = POINT::default();
        if unsafe { GetCursorPos(&mut pt) }.is_err() {
            return false;
        }
        let (cx, cy) = ((pt.x - ox) as f64 / scale, (pt.y - oy) as f64 / scale);
        let inside = |(x, y, w, h): (f64, f64, f64, f64)| cx >= x && cx <= x + w && cy >= y && cy <= y + h;
        inside((x, y, w, h)) || MENU.lock().unwrap().is_some_and(inside)
    }

    /// The foreground window belongs to another process and covers its whole monitor (true full screen).
    fn foreground_is_fullscreen() -> bool {
        unsafe {
            let fg = GetForegroundWindow();
            if fg.is_invalid() {
                return false;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(fg, Some(&mut pid));
            if pid == std::process::id() {
                return false;
            }
            let mut cls = [0u16; 32];
            let n = GetClassNameW(fg, &mut cls);
            let class = String::from_utf16_lossy(&cls[..n.max(0) as usize]);
            if class == "Progman" || class == "WorkerW" {
                return false;
            }
            // A maximized window also covers the screen (its invisible borders even overflow it): only windows
            // without a caption — video players, presentations, games, F11 — are true full screen.
            if GetWindowLongPtrW(fg, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0 {
                return false;
            }
            let mut r = RECT::default();
            if GetWindowRect(fg, &mut r).is_err() {
                return false;
            }
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            if !GetMonitorInfoW(MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST), &mut mi).as_bool() {
                return false;
            }
            let m = mi.rcMonitor;
            r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
        }
    }

    fn cursor() -> Option<POINT> {
        let mut pt = POINT::default();
        unsafe { GetCursorPos(&mut pt) }.ok().map(|_| pt)
    }

    /// The cursor touches the bottom edge of the dock's monitor (the "reveal" gesture).
    fn at_bottom_edge(pt: POINT) -> bool {
        let Some((x, y, w, h)) = *PLACE.lock().unwrap() else { return false };
        pt.x >= x && pt.x < x + w && pt.y >= y + h - 4 && pt.y <= y + h
    }

    /// The dock's rect on screen (physical px), when shown.
    fn dock_rect() -> Option<RECT> {
        let (x, _, w, _) = (*HIT.lock().unwrap())?;
        let (y, h) = (HEIGHT - DOCK_BOTTOM - DOCK_TALL, DOCK_TALL);
        let (ox, oy, s) = *ORIGIN.lock().unwrap();
        Some(RECT {
            left: ox + (x * s) as i32,
            top: oy + (y * s) as i32,
            right: ox + ((x + w) * s) as i32,
            bottom: oy + ((y + h) * s) as i32,
        })
    }

    struct Probe {
        area: RECT,
        me: u32,
        hit: bool,
    }

    unsafe extern "system" fn probe(h: HWND, lp: LPARAM) -> BOOL {
        let p = unsafe { &mut *(lp.0 as *mut Probe) };
        unsafe {
            if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() || GetWindowTextLengthW(h) == 0 {
                return TRUE;
            }
            let mut cloaked = 0u32;
            if DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut _, 4).is_ok() && cloaked != 0 {
                return TRUE;
            }
            if GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0 {
                return TRUE;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(h, Some(&mut pid));
            if pid == p.me {
                return TRUE;
            }
            let mut cls = [0u16; 32];
            let n = GetClassNameW(h, &mut cls);
            let class = String::from_utf16_lossy(&cls[..n.max(0) as usize]);
            if ["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd"].contains(&class.as_str()) {
                return TRUE;
            }
            // The visible frame (GetWindowRect includes invisible resize borders).
            let mut r = RECT::default();
            if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as *mut _, std::mem::size_of::<RECT>() as u32).is_err() {
                let _ = GetWindowRect(h, &mut r);
            }
            let a = &p.area;
            if r.left < a.right && r.right > a.left && r.top < a.bottom && r.bottom > a.top {
                p.hit = true;
                return BOOL(0); // stop
            }
        }
        TRUE
    }

    /// Some app window (not minimized, not ours) is where the dock is drawn.
    fn app_overlaps_dock() -> bool {
        let Some(area) = dock_rect() else { return false };
        let mut p = Probe { area, me: std::process::id(), hit: false };
        unsafe {
            let _ = EnumWindows(Some(probe), LPARAM(&mut p as *mut _ as isize));
        }
        p.hit
    }

    /// Auto-hide: the dock slides down (only a sliver shows) while an app window occupies its place, and comes
    /// back when the cursor touches the bottom edge; it stays while the cursor is on it, and leaves ~0.7 s after.
    pub fn start_poller<R: Runtime>(app: AppHandle<R>) {
        use std::time::Instant;
        use tauri::Emitter;
        static STARTED: AtomicBool = AtomicBool::new(false);
        if STARTED.swap(true, Ordering::SeqCst) {
            return;
        }
        std::thread::spawn(move || {
            let mut shown = true;
            let mut overlap = false;
            let mut last_near = Instant::now();
            let mut tick = 0u32;
            let mut was_over = false;
            loop {
                std::thread::sleep(Duration::from_millis(30));
                let Some(w) = app.get_webview_window(LABEL) else { continue };
                tick += 1;
                let pt = cursor();
                let edge = pt.is_some_and(at_bottom_edge);
                let over = shown && cursor_over_dock();
                if edge || over {
                    last_near = Instant::now();
                }
                // The page may not see the mouse leave once the window turns click-through: tell it.
                if over != was_over {
                    was_over = over;
                    let _ = app.emit_to(LABEL, "dock-over", over);
                }

                if tick % 5 == 0 {
                    overlap = app_overlaps_dock();
                    let hide = foreground_is_fullscreen();
                    let mut bars = vec![(Some(w.clone()), *PLACE.lock().unwrap())];
                    for (label, place) in TOPBAR_PLACES.lock().unwrap().iter() {
                        bars.push((app.get_webview_window(label), Some(*place)));
                    }
                    for (bar, place) in bars {
                        let Some(Ok(h)) = bar.map(|b| b.hwnd()) else { continue };
                        let raw = h.0 as isize;
                        let visible = unsafe { IsWindowVisible(hwnd(raw)) }.as_bool();
                        keep_in_place(raw, place);
                        tool_window(raw); // Tauri may rewrite the styles
                        if hide && visible {
                            unsafe {
                                let _ = ShowWindow(hwnd(raw), SW_HIDE);
                            }
                        } else if !hide && !visible {
                            show(raw);
                        }
                    }
                }

                let want = !overlap || edge || (shown && last_near.elapsed() < Duration::from_millis(700));
                if want != shown || tick % 33 == 0 {
                    shown = want;
                    let _ = app.emit_to(LABEL, "dock-autohide", !shown);
                    // An app is behind the dock: its glass must not show the wallpaper (the page switches to a
                    // plain dark tint, like the Windows taskbar over apps).
                    let _ = app.emit_to(LABEL, "dock-over-app", overlap);
                }
                // Click-through everywhere except over the (shown) dock. Set every tick: cheap, and it also undoes
                // Tauri re-applying its own window styles.
                if let Ok(h) = w.hwnd() {
                    click_through(h.0 as isize, !(shown && over));
                }
            }
        });
    }
}
