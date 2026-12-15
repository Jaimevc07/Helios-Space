//! The quick settings card: one floating window ("flyout") that opens under a top bar icon, sized to its card.
//! It closes on a click anywhere outside it (a small poller watches the mouse buttons — no reliance on focus,
//! since the top bar never takes focus), on Esc, or when its icon is clicked again.

use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, Runtime};

pub const LABEL: &str = "flyout";
/// Card width in CSS px.
const WIDTH: f64 = 340.0;
/// 4 icons of 32 px + gaps + padding + border.
const TRAY_WIDTH: f64 = 4.0 * 32.0 + 3.0 * 2.0 + 2.0 * 5.0 + 2.0;
const GAP: f64 = 6.0;
const MARGIN: f64 = 8.0;

struct Open {
    kind: String,
    /// Physical px: x, y, w, h.
    rect: (i32, i32, i32, i32),
    scale: f64,
}

static OPEN: Mutex<Option<Open>> = Mutex::new(None);

/// Show the `kind` card ("wifi" | "bluetooth" | "sound" | "battery" | "widgets") under the icon centred at `x` (CSS px in the
/// calling window). Clicking the same icon again closes it. Returns whether the card is now open.
#[tauri::command]
pub async fn open_flyout<R: Runtime>(app: AppHandle<R>, window: tauri::Window<R>, kind: String, x: f64) -> Result<bool, String> {
    if OPEN.lock().unwrap().as_ref().is_some_and(|o| o.kind == kind) {
        close(&app);
        return Ok(false);
    }
    let e = |e: tauri::Error| e.to_string();
    let scale = window.scale_factor().map_err(e)?;
    // Inner position: the client area (in windowed mode the main window has a title bar above it).
    let origin = window.inner_position().map_err(e)?;
    let monitor = window.current_monitor().map_err(e)?.ok_or("Sin monitor")?;
    let (mp, ms) = (monitor.position(), monitor.size());

    // The hidden icons card is a small grid, like Windows' own.
    let width = if kind == "tray" { TRAY_WIDTH } else { WIDTH };
    let w = (width * scale).round() as i32;
    let h = (200.0 * scale).round() as i32; // the page reports its real height right after rendering
    let cx = origin.x + (x * scale).round() as i32;
    let margin = (MARGIN * scale).round() as i32;
    let left = (cx - w / 2).clamp(mp.x + margin, mp.x + ms.width as i32 - w - margin);
    let top = origin.y + ((crate::dock::TOPBAR_HEIGHT + GAP) * scale).round() as i32;

    let fly = match app.get_webview_window(LABEL) {
        Some(f) => f,
        None => {
            let fly = tauri::WebviewWindowBuilder::new(&app, LABEL, tauri::WebviewUrl::default())
                .title("Helios")
                .transparent(true)
                .decorations(false)
                .shadow(false)
                .resizable(false)
                .skip_taskbar(true)
                .always_on_top(true)
                .visible(false)
                .theme(Some(tauri::Theme::Dark))
                // A real blur of whatever is behind the card (an app or the wallpaper). "Blur behind", not acrylic:
                // Windows 11 lays a near-opaque grey over acrylic that cannot be changed, so the card looked solid;
                // here the page's own tint decides how much shows through.
                .build()
                .map_err(e)?;
            #[cfg(windows)]
            if let Ok(h) = fly.hwnd() {
                imp::acrylic(h.0 as isize);
                imp::round_corners(h.0 as isize);
            }
            fly
        }
    };
    fly.set_position(tauri::PhysicalPosition::new(left, top)).map_err(e)?;
    fly.set_size(tauri::PhysicalSize::new(w as u32, h as u32)).map_err(e)?;
    *OPEN.lock().unwrap() = Some(Open { kind: kind.clone(), rect: (left, top, w, h), scale });
    let _ = fly.emit_to(LABEL, "flyout-show", kind);
    #[cfg(windows)]
    if let Ok(h) = fly.hwnd() {
        crate::dock::imp::tool_window(h.0 as isize); // on every virtual desktop
    }
    fly.show().map_err(e)?;
    let _ = fly.set_focus();
    imp::start_outside_click_watch(app.clone());
    Ok(true)
}

/// The card page reports its height (CSS px) so the window fits it exactly (no invisible area catching clicks).
#[tauri::command]
pub fn flyout_size<R: Runtime>(window: tauri::Window<R>, height: f64) {
    let mut open = OPEN.lock().unwrap();
    let Some(o) = open.as_mut() else { return };
    let h = (height * o.scale).ceil() as i32;
    o.rect.3 = h;
    let _ = window.set_size(tauri::PhysicalSize::new(o.rect.2 as u32, h as u32));
}

/// The card that should be showing (the page asks on load: the first "flyout-show" event can arrive before
/// the page is listening, when the window was just created).
#[tauri::command]
pub fn flyout_kind() -> Option<String> {
    OPEN.lock().unwrap().as_ref().map(|o| o.kind.clone())
}

#[tauri::command]
pub fn close_flyout<R: Runtime>(app: AppHandle<R>) {
    close(&app);
}

/// Close the card only if it is the `kind` one (e.g. the arrangements card when edit mode ends).
pub fn close_if<R: Runtime>(app: &AppHandle<R>, kind: &str) {
    let open = OPEN.lock().unwrap().as_ref().is_some_and(|o| o.kind == kind);
    if open {
        close(app);
    }
}

pub fn close<R: Runtime>(app: &AppHandle<R>) {
    *OPEN.lock().unwrap() = None;
    if let Some(f) = app.get_webview_window(LABEL) {
        let _ = f.hide();
        let _ = f.emit_to(LABEL, "flyout-hide", ());
    }
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

    #[repr(C)]
    struct AccentPolicy {
        state: u32,
        flags: u32,
        /// AABBGGRR.
        color: u32,
        animation: u32,
    }

    #[repr(C)]
    struct CompositionData {
        attribute: u32,
        data: *mut std::ffi::c_void,
        size: usize,
    }

    /// A real blur of whatever is behind the card (an app or the wallpaper), with our own, light tint: the
    /// classic acrylic accent. Tauri's effects did not do: Windows 11's acrylic lays a near-opaque grey on top
    /// (the card looked solid) and "blur behind" painted the window black here.
    /// SetWindowCompositionAttribute is undocumented (not in user32's import library): looked up at run time.
    pub fn acrylic(raw: isize) {
        use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
        use windows::core::{s, w};
        type SetAttr = unsafe extern "system" fn(isize, *mut CompositionData) -> i32;
        const WCA_ACCENT_POLICY: u32 = 19;
        const ACCENT_ENABLE_ACRYLICBLURBEHIND: u32 = 4;
        unsafe {
            let Ok(user32) = GetModuleHandleW(w!("user32.dll")) else { return };
            let Some(f) = GetProcAddress(user32, s!("SetWindowCompositionAttribute")) else { return };
            let set: SetAttr = std::mem::transmute(f);
            let mut policy = AccentPolicy { state: ACCENT_ENABLE_ACRYLICBLURBEHIND, flags: 2, color: 0x3A1A_1612, animation: 0 };
            let mut data = CompositionData { attribute: WCA_ACCENT_POLICY, data: &mut policy as *mut _ as *mut _, size: std::mem::size_of::<AccentPolicy>() };
            set(raw, &mut data);
        }
    }

    /// Windows 11 rounds the card window's corners (8 px), the blur included; the card's CSS matches them.
    pub fn round_corners(raw: isize) {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::Graphics::Dwm::{DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute};
        let pref = DWMWCP_ROUND;
        unsafe {
            let _ = DwmSetWindowAttribute(HWND(raw as *mut _), DWMWA_WINDOW_CORNER_PREFERENCE, &pref as *const _ as *const _, std::mem::size_of_val(&pref) as u32);
        }
    }

    fn inside(p: POINT, (x, y, w, h): (i32, i32, i32, i32)) -> bool {
        p.x >= x && p.x < x + w && p.y >= y && p.y < y + h
    }

    /// Close the card on a mouse press outside it. Presses on a top bar are left to the top bar (its icons open
    /// another card or close this one).
    pub fn start_outside_click_watch<R: Runtime>(app: AppHandle<R>) {
        static STARTED: AtomicBool = AtomicBool::new(false);
        if STARTED.swap(true, Ordering::SeqCst) {
            return;
        }
        std::thread::spawn(move || {
            let mut was_down = false;
            loop {
                std::thread::sleep(Duration::from_millis(25));
                let down = unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0 || GetAsyncKeyState(VK_RBUTTON.0 as i32) < 0 };
                let pressed = down && !was_down;
                was_down = down;
                if !pressed {
                    continue;
                }
                let Some(rect) = OPEN.lock().unwrap().as_ref().map(|o| o.rect) else { continue };
                let mut p = POINT::default();
                if unsafe { GetCursorPos(&mut p) }.is_err() || inside(p, rect) {
                    continue;
                }
                let on_topbar = app.webview_windows().iter().any(|(label, w)| {
                    label.starts_with(crate::dock::TOPBAR_LABEL)
                        && match (w.outer_position(), w.outer_size()) {
                            (Ok(pos), Ok(s)) => inside(p, (pos.x, pos.y, s.width as i32, s.height as i32)),
                            _ => false,
                        }
                });
                if !on_topbar {
                    close(&app);
                }
            }
        });
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;
    pub fn start_outside_click_watch<R: Runtime>(_: AppHandle<R>) {}
}
