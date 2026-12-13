//! Desktop widgets (desktop mode): batteries, sound, brightness, internet, weather, timer, to-do and notes. Each one is a
//! small transparent window ("widget-<kind>") exactly the size of its card, pinned to the Windows desktop: unlike
//! the dock and the top bar it lives *under* every app — owned by the desktop window (Progman) so "Show desktop"
//! (Win+D) keeps it, and forced to the bottom of the z-order. Only the widgets you type in (to-do, notes) can take
//! the keyboard; the rest never take focus. Edit mode (pencil on any card) is for all of them at once: every
//! widget can be dragged anywhere on its monitor or removed, and "Organizar" puts them back in a tidy arrangement;
//! the gallery card in the top bar turns them on and off. Which widgets are on and where
//! they are lives in %APPDATA%\Helios\widgets.json.
//!
//! In windowed mode the widgets are drawn inside the main Helios window instead.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Emitter, Manager, Runtime};

pub const LABEL_PREFIX: &str = "widget-";

/// Every widget, in gallery order.
pub const KINDS: [&str; 8] = ["battery", "sound", "brightness", "internet", "weather", "timer", "todo", "notes"];

/// Card size in CSS px (must match WIDGET_SIZES in src/lib/widgets.ts).
fn size(kind: &str) -> (f64, f64) {
    match kind {
        "battery" => (310.0, 114.0),
        "todo" | "notes" => (310.0, 220.0),
        _ => (149.0, 149.0),
    }
}

/// Widgets with a text field: they can take the keyboard.
fn focusable(kind: &str) -> bool {
    matches!(kind, "todo" | "notes")
}

const MARGIN: f64 = 20.0;
const GAP: f64 = 12.0;

/// Width of a layout column: a wide card, or two small ones side by side.
const COLUMN: f64 = 310.0;
/// Room kept free at the bottom for the dock (66 tall, 12 from the edge) plus a gap.
const DOCK_RESERVE: f64 = 90.0;

/// The tidy default arrangement of `kinds` (in gallery order) on a monitor `mw`×`mh` CSS px: columns from the
/// right edge, under the top bar and above the dock. Small cards pair up two per row; when a card doesn't fit in
/// the column's height, a new column starts to the left. Returns each widget's place (offset from the monitor's
/// top-left, CSS px).
fn arrange(kinds: &[&'static str], mw: f64, mh: f64) -> Vec<(&'static str, Place)> {
    let top = crate::dock::TOPBAR_HEIGHT + MARGIN;
    let bottom = mh - DOCK_RESERVE;
    let mut x = mw - MARGIN - COLUMN;
    let mut y = top;
    // A small card waiting for a partner on its right: the row's y.
    let mut half: Option<f64> = None;
    let mut out = Vec::new();
    for &kind in kinds {
        let (w, h) = size(kind);
        let small = w < COLUMN;
        if small && let Some(row) = half.take() {
            out.push((kind, Place { x: x + COLUMN - w, y: row }));
            continue;
        }
        half = None;
        if y + h > bottom && y > top {
            x -= COLUMN + GAP;
            y = top;
        }
        out.push((kind, Place { x, y }));
        if small {
            half = Some(y);
        }
        y += h + GAP;
    }
    out
}

/// Where a widget sits: offset of its top-left corner from the monitor's, CSS px.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
struct Place {
    x: f64,
    y: f64,
}

#[derive(Serialize, Deserialize, Default)]
struct Config {
    /// None until the user changes it: every widget on.
    enabled: Option<Vec<String>>,
    #[serde(default)]
    places: HashMap<String, Place>,
}

impl Config {
    fn enabled(&self) -> Vec<&'static str> {
        KINDS.into_iter().filter(|k| self.enabled.as_ref().is_none_or(|e| e.iter().any(|x| x == k))).collect()
    }
}

static CONFIG: Mutex<Option<Config>> = Mutex::new(None);

fn config_dir() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("Helios"))
}

fn with_config<T>(f: impl FnOnce(&mut Config) -> T) -> T {
    let mut guard = CONFIG.lock().unwrap();
    let cfg = guard.get_or_insert_with(|| {
        let dir = config_dir();
        let read = |name: &str| dir.as_ref().and_then(|d| std::fs::read_to_string(d.join(name)).ok());
        let mut cfg: Config = read("widgets.json").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        // The first version had only the batteries widget, with its place in widget.json. Migrate it once and
        // delete the file: kept, it brought the old place back at every start, undoing "Organizar".
        if let Some(d) = dir.as_ref() {
            let old = d.join("widget.json");
            if let Some(s) = read("widget.json") {
                if let Ok(p) = serde_json::from_str::<Place>(&s) {
                    if !d.join("widgets.json").exists() {
                        cfg.places.entry("battery".into()).or_insert(p);
                        if let Ok(json) = serde_json::to_string_pretty(&cfg) {
                            let _ = std::fs::write(d.join("widgets.json"), json);
                        }
                    }
                }
                let _ = std::fs::remove_file(old);
            }
        }
        cfg
    });
    f(cfg)
}

fn save_config() {
    let Some(dir) = config_dir() else { return };
    let _ = std::fs::create_dir_all(&dir);
    let json = with_config(|c| serde_json::to_string_pretty(c).ok());
    if let Some(json) = json {
        let _ = std::fs::write(dir.join("widgets.json"), json);
    }
}

/// The monitor the widgets are on (physical px: x, y, w, h) and its scale factor.
static MONITOR: Mutex<Option<(i32, i32, i32, i32, f64)>> = Mutex::new(None);

/// Physical screen position for `kind` at `p` (kept fully on the monitor, below the top bar).
fn to_screen(kind: &str, p: Place) -> Option<(i32, i32)> {
    let (mx, my, mw, mh, s) = (*MONITOR.lock().unwrap())?;
    let (w, h) = size(kind);
    let (mw, mh) = (mw as f64 / s, mh as f64 / s);
    let top = crate::dock::TOPBAR_HEIGHT;
    let (x, y) = (p.x.clamp(0.0, (mw - w).max(0.0)), p.y.clamp(top, (mh - h).max(top)));
    Some((mx + (x * s).round() as i32, my + (y * s).round() as i32))
}

/// Where `kind` goes when it has no saved place: its spot in the tidy arrangement of the enabled widgets.
fn default_place(kind: &'static str, mw: f64, mh: f64) -> Place {
    let enabled = with_config(|c| c.enabled());
    let kinds: Vec<&'static str> = KINDS.into_iter().filter(|k| *k == kind || enabled.contains(k)).collect();
    arrange(&kinds, mw, mh).into_iter().find(|(k, _)| *k == kind).map(|(_, p)| p).unwrap_or(Place { x: MARGIN, y: MARGIN })
}

fn kind_of(label: &str) -> Option<&'static str> {
    let k = label.strip_prefix(LABEL_PREFIX)?;
    KINDS.into_iter().find(|x| *x == k)
}

/// Create (or move) the enabled widgets on `monitor` and close the others. Worker thread only: creates windows.
#[cfg(windows)]
pub fn ensure<R: Runtime>(app: &AppHandle<R>, monitor: &tauri::Monitor) -> tauri::Result<()> {
    let (p, s) = (monitor.position(), monitor.size());
    *MONITOR.lock().unwrap() = Some((p.x, p.y, s.width as i32, s.height as i32, monitor.scale_factor()));
    let enabled = with_config(|c| c.enabled());
    for kind in KINDS {
        if enabled.contains(&kind) {
            ensure_one(app, kind)?;
        } else if let Some(w) = app.get_webview_window(&format!("{LABEL_PREFIX}{kind}")) {
            let _ = w.destroy();
        }
    }
    Ok(())
}

#[cfg(windows)]
fn ensure_one<R: Runtime>(app: &AppHandle<R>, kind: &'static str) -> tauri::Result<()> {
    use tauri::{PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder};

    let Some((mx, my, mw, mh, scale)) = *MONITOR.lock().unwrap() else { return Ok(()) };
    let saved = with_config(|c| c.places.get(kind).copied());
    let place = saved.unwrap_or_else(|| default_place(kind, mw as f64 / scale, mh as f64 / scale));
    let (x, y) = to_screen(kind, place).unwrap_or((mx, my));
    let (w, h) = size(kind);

    let label = format!("{LABEL_PREFIX}{kind}");
    let win = match app.get_webview_window(&label) {
        Some(w) => w,
        None => WebviewWindowBuilder::new(app, &label, WebviewUrl::default())
            .title(format!("Helios Widget {kind}"))
            .transparent(true)
            .decorations(false)
            .shadow(false)
            .resizable(false)
            .skip_taskbar(true)
            .focused(false)
            .visible(false)
            .disable_drag_drop_handler()
            .build()?,
    };
    win.set_position(PhysicalPosition::new(x, y))?;
    win.set_size(PhysicalSize::new((w * scale).round() as u32, (h * scale).round() as u32))?;
    let raw = win.hwnd()?.0 as isize;
    if !focusable(kind) {
        crate::dock::imp::no_activate(raw);
    }
    // Click-through until the page shows its card (see `widget_interactive`).
    crate::dock::imp::click_through(raw, true);
    // Subclassing must happen on the window's own thread.
    app.run_on_main_thread(move || imp::pin_to_desktop(raw))?;
    Ok(())
}

/// Remove every widget window (back to windowed mode).
pub fn close<R: Runtime>(app: &AppHandle<R>) {
    for (label, w) in app.webview_windows() {
        if label.starts_with(LABEL_PREFIX) {
            let _ = w.destroy();
        }
    }
    set_widgets_editing(app.clone(), false);
}

/// Edit mode is one for all the widgets (like iOS): every card can be dragged or removed, and the top bar shows
/// "Organizar" and "Listo".
static EDITING: AtomicBool = AtomicBool::new(false);

#[tauri::command]
pub fn widgets_editing() -> bool {
    EDITING.load(Ordering::SeqCst)
}

/// Enter or leave edit mode; every window hears "widgets-editing".
#[tauri::command]
pub fn set_widgets_editing<R: Runtime>(app: AppHandle<R>, on: bool) {
    if EDITING.swap(on, Ordering::SeqCst) != on {
        let _ = app.emit("widgets-editing", on);
    }
}

/// "Organizar": forget where the widgets were moved and put them all back in the tidy default arrangement.
#[tauri::command]
pub fn arrange_widgets<R: Runtime>(app: AppHandle<R>) {
    with_config(|c| c.places.clear());
    save_config();
    let Some((_, _, mw, mh, s)) = *MONITOR.lock().unwrap() else { return };
    let enabled = with_config(|c| c.enabled());
    for (kind, place) in arrange(&enabled, mw as f64 / s, mh as f64 / s) {
        let (Some(w), Some((x, y))) = (app.get_webview_window(&format!("{LABEL_PREFIX}{kind}")), to_screen(kind, place)) else { continue };
        let _ = w.set_position(tauri::PhysicalPosition::new(x, y));
    }
}

/// The enabled widgets, in gallery order.
#[tauri::command]
pub fn widgets_config() -> Vec<&'static str> {
    with_config(|c| c.enabled())
}

/// Turn a widget on or off (gallery, or ✕ in edit mode). Every window hears "widgets-changed".
#[tauri::command]
pub async fn set_widget_enabled<R: Runtime>(app: AppHandle<R>, kind: String, on: bool) -> Result<Vec<&'static str>, String> {
    let kind = KINDS.into_iter().find(|k| *k == kind).ok_or("Widget desconocido")?;
    let enabled = with_config(|c| {
        let mut list: Vec<String> = c.enabled().iter().map(|k| k.to_string()).collect();
        list.retain(|k| k != kind);
        if on {
            list.push(kind.to_string());
        }
        c.enabled = Some(list);
        c.enabled()
    });
    save_config();
    #[cfg(windows)]
    if crate::desktop::is_desktop_mode() {
        if on {
            ensure_one(&app, kind).map_err(|e| e.to_string())?;
        } else if let Some(w) = app.get_webview_window(&format!("{LABEL_PREFIX}{kind}")) {
            let _ = w.destroy();
        }
    }
    let _ = app.emit("widgets-changed", &enabled);
    Ok(enabled)
}

/// The calling widget's card catches the mouse (`on`), or its window lets every click through (nothing to show).
#[tauri::command]
pub fn widget_interactive<R: Runtime>(window: tauri::WebviewWindow<R>, on: bool) {
    #[cfg(windows)]
    if let Ok(h) = window.hwnd() {
        crate::dock::imp::click_through(h.0 as isize, !on);
    }
}

/// Edit mode: move the calling widget with the mouse (call on mouse down). When the button is released the widget
/// is kept on its monitor and its place is remembered.
#[tauri::command]
pub fn widget_drag<R: Runtime>(app: AppHandle<R>, window: tauri::WebviewWindow<R>) {
    #[cfg(windows)]
    {
        let Some(kind) = kind_of(window.label()) else { return };
        let Ok(h) = window.hwnd() else { return };
        let raw = h.0 as isize;
        // The move loop runs on the window's thread and returns when the button is released.
        let _ = app.run_on_main_thread(move || {
            let Some((x, y)) = imp::drag(raw) else { return };
            let Some((mx, my, _, _, s)) = *MONITOR.lock().unwrap() else { return };
            let wanted = Place { x: (x - mx) as f64 / s, y: (y - my) as f64 / s };
            if let Some((cx, cy)) = to_screen(kind, wanted) {
                imp::move_to(raw, cx, cy);
                let place = Place { x: (cx - mx) as f64 / s, y: (cy - my) as f64 / s };
                with_config(|c| c.places.insert(kind.to_string(), place));
                save_config();
            }
        });
    }
}

#[cfg(windows)]
mod imp {
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
    use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, GWLP_HWNDPARENT, GetWindowRect, HTCAPTION, HWND_BOTTOM, SW_SHOWNOACTIVATE, SWP_NOACTIVATE,
        SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SendMessageW, SetWindowLongPtrW, SetWindowPos, ShowWindow, WINDOWPOS,
        WM_NCLBUTTONDOWN, WM_WINDOWPOSCHANGING, GWL_EXSTYLE, STYLESTRUCT, WM_STYLECHANGING, WS_EX_APPWINDOW,
        WS_EX_TOOLWINDOW,
    };
    use windows::core::w;

    fn hwnd(raw: isize) -> HWND {
        HWND(raw as *mut _)
    }

    /// Whatever asks to move a widget in the z-order (including clicking it), it stays at the bottom.
    unsafe extern "system" fn subclass(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _id: usize, _data: usize) -> LRESULT {
        if msg == WM_WINDOWPOSCHANGING && lp.0 != 0 {
            let pos = unsafe { &mut *(lp.0 as *mut WINDOWPOS) };
            if pos.flags & SWP_NOZORDER != SWP_NOZORDER {
                pos.hwndInsertAfter = HWND_BOTTOM;
            }
        }
        // Whoever rewrites the extended styles (Tauri does), it stays a tool window.
        if msg == WM_STYLECHANGING && wp.0 as i32 == GWL_EXSTYLE.0 && lp.0 != 0 {
            let s = unsafe { &mut *(lp.0 as *mut STYLESTRUCT) };
            s.styleNew = (s.styleNew | WS_EX_TOOLWINDOW.0) & !WS_EX_APPWINDOW.0;
        }
        unsafe { DefSubclassProc(hwnd, msg, wp, lp) }
    }

    /// Main thread only.
    pub fn pin_to_desktop(raw: isize) {
        unsafe {
            // Owned by the desktop window: shown with it, kept on "Show desktop", never above apps.
            if let Ok(progman) = FindWindowW(w!("Progman"), None) {
                SetWindowLongPtrW(hwnd(raw), GWLP_HWNDPARENT, progman.0 as isize);
            }
            // Before it first shows: on every virtual desktop, and kept by "Show desktop" (see `tool_window`).
            crate::dock::imp::tool_window(raw);
            let _ = SetWindowSubclass(hwnd(raw), Some(subclass), 3, 0);
            let _ = SetWindowPos(hwnd(raw), Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            let _ = ShowWindow(hwnd(raw), SW_SHOWNOACTIVATE);
        }
    }

    /// Let Windows move the window with the mouse, as if its title bar were dragged; returns where it ended
    /// (physical px). Main thread only: blocks until the button is released.
    pub fn drag(raw: isize) -> Option<(i32, i32)> {
        unsafe {
            let _ = ReleaseCapture(); // the webview holds the capture since the mouse down
            SendMessageW(hwnd(raw), WM_NCLBUTTONDOWN, Some(WPARAM(HTCAPTION as usize)), Some(LPARAM(0)));
            let mut r = RECT::default();
            GetWindowRect(hwnd(raw), &mut r).ok()?;
            Some((r.left, r.top))
        }
    }

    pub fn move_to(raw: isize, x: i32, y: i32) {
        unsafe {
            let _ = SetWindowPos(hwnd(raw), None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(list: &[(&str, Place)], kind: &str) -> (f64, f64) {
        let p = list.iter().find(|(k, _)| *k == kind).unwrap().1;
        (p.x, p.y)
    }

    #[test]
    fn todos_en_columnas_desde_la_derecha() {
        // 1536×864 CSS px (1920×1080 at 125 %).
        let l = arrange(&KINDS, 1536.0, 864.0);
        let col = 1536.0 - MARGIN - COLUMN; // 1206
        let top = crate::dock::TOPBAR_HEIGHT + MARGIN; // 54
        assert_eq!(at(&l, "battery"), (col, top));
        assert_eq!(at(&l, "sound"), (col, top + 126.0));
        assert_eq!(at(&l, "brightness"), (col + 161.0, top + 126.0));
        assert_eq!(at(&l, "internet"), (col, top + 287.0));
        assert_eq!(at(&l, "weather"), (col + 161.0, top + 287.0));
        assert_eq!(at(&l, "timer"), (col, top + 448.0));
        // To-do no longer fits above the dock: next column, at the top, notes under it.
        assert_eq!(at(&l, "todo"), (col - COLUMN - GAP, top));
        assert_eq!(at(&l, "notes"), (col - COLUMN - GAP, top + 232.0));
    }

    #[test]
    fn sin_huecos_cuando_faltan_widgets() {
        let l = arrange(&["battery", "sound", "timer", "notes"], 1536.0, 864.0);
        let col = 1536.0 - MARGIN - COLUMN;
        // sound and timer pair up in one row; notes right below them.
        assert_eq!(at(&l, "timer"), (col + 161.0, 54.0 + 126.0));
        assert_eq!(at(&l, "notes"), (col, 54.0 + 126.0 + 161.0));
    }

    #[test]
    fn nada_se_superpone_ni_tapa_el_dock() {
        for (mw, mh) in [(1536.0, 864.0), (1920.0, 1080.0), (1280.0, 720.0)] {
            let l = arrange(&KINDS, mw, mh);
            for (i, (a, pa)) in l.iter().enumerate() {
                let (wa, ha) = size(a);
                assert!(pa.y + ha <= mh - DOCK_RESERVE || pa.y == crate::dock::TOPBAR_HEIGHT + MARGIN, "{a} tapa el dock en {mw}x{mh}");
                for (b, pb) in &l[i + 1..] {
                    let (wb, hb) = size(b);
                    let apart = pa.x + wa <= pb.x || pb.x + wb <= pa.x || pa.y + ha <= pb.y || pb.y + hb <= pa.y;
                    assert!(apart, "{a} y {b} se superponen en {mw}x{mh}");
                }
            }
        }
    }
}
