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
pub const KINDS: [&str; 9] = ["clock", "battery", "sound", "brightness", "internet", "weather", "timer", "todo", "notes"];

use crate::widget_layout::{self as wl, Cell, Grid, size};

/// Widgets with a text field: they can take the keyboard.
fn focusable(kind: &str) -> bool {
    matches!(kind, "todo" | "notes")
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
    /// The arrangement chosen in edit mode (widget_layout::LAYOUTS). None: a config from before the grid —
    /// its places are of the old sizes, so the widgets are arranged afresh once.
    #[serde(default)]
    layout: Option<String>,
    /// The clock's style (widget_layout::CLOCK_STYLES); it also decides the clock's size.
    #[serde(default)]
    clock_style: Option<String>,
}

impl Config {
    fn clock_style(&self) -> &'static str {
        let s = self.clock_style.as_deref().unwrap_or(wl::DEFAULT_CLOCK_STYLE);
        wl::CLOCK_STYLES.iter().find(|(id, _)| *id == s).map_or(wl::DEFAULT_CLOCK_STYLE, |(id, _)| id)
    }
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
        wl::set_clock_wide(wl::clock_style_wide(cfg.clock_style()));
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

/// The widgets' monitor as a grid of cells.
fn grid() -> Option<Grid> {
    let (_, _, mw, mh, s) = (*MONITOR.lock().unwrap())?;
    Some(Grid::new(mw as f64 / s, mh as f64 / s, crate::dock::TOPBAR_HEIGHT))
}

fn place_of(g: Grid, cell: Cell) -> Place {
    let (x, y) = g.origin(cell);
    Place { x, y }
}

/// Where every enabled widget is, on the grid: saved spots kept (snapped), the rest placed with the chosen
/// arrangement. The result is saved, so the config always has every widget's spot.
fn resolve_all() -> Option<Vec<(&'static str, Cell)>> {
    let g = grid()?;
    let cells = with_config(|c| {
        let enabled = c.enabled();
        let cells = match c.layout.clone() {
            Some(layout) => wl::resolve(&layout, &enabled, |k| c.places.get(k).map(|p| (p.x, p.y)), g),
            None => {
                c.layout = Some(wl::DEFAULT_LAYOUT.to_string());
                wl::arrange(wl::DEFAULT_LAYOUT, &enabled, g)
            }
        };
        c.places = cells.iter().map(|(k, at)| (k.to_string(), place_of(g, *at))).collect();
        cells
    });
    save_config();
    Some(cells)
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
    resolve_all();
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

    let Some((mx, my, _, _, scale)) = *MONITOR.lock().unwrap() else { return Ok(()) };
    // Its spot on the grid (resolve_all has placed every enabled widget).
    let place = with_config(|c| c.places.get(kind).copied());
    let (x, y) = place.and_then(|p| to_screen(kind, p)).unwrap_or((mx, my));
    let (w, h) = size(kind);

    let label = format!("{LABEL_PREFIX}{kind}");
    let existing = app.get_webview_window(&label);
    let created = existing.is_none();
    let win = match existing {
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
    // A new window is click-through until its page shows the card (see `widget_interactive`). An existing one
    // (moved or resized: the clock changing size) keeps what its page said: forcing it here left the clock
    // deaf to the mouse after a style change, since its page had already reported long before.
    if created {
        crate::dock::imp::click_through(raw, true);
    }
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
    // The arrangements card belongs to edit mode ("Listo" closes it too).
    if !on {
        crate::flyout::close_if(&app, "layouts");
    }
}

/// Put the widgets back in the chosen arrangement (forgets where they were moved).
#[tauri::command]
pub fn arrange_widgets<R: Runtime>(app: AppHandle<R>) {
    let layout = with_config(|c| c.layout.clone()).unwrap_or_else(|| wl::DEFAULT_LAYOUT.into());
    set_widget_layout(app, layout);
}

/// Arrange every widget with one of the six arrangements (widget_layout::LAYOUTS); they glide to their spots.
#[tauri::command]
pub fn set_widget_layout<R: Runtime>(app: AppHandle<R>, layout: String) {
    let Some(g) = grid() else { return };
    let layout = wl::LAYOUTS.iter().find(|(id, _)| *id == layout).map_or(wl::DEFAULT_LAYOUT, |(id, _)| id);
    let cells = with_config(|c| {
        let cells = wl::arrange(layout, &c.enabled(), g);
        c.layout = Some(layout.to_string());
        c.places = cells.iter().map(|(k, at)| (k.to_string(), place_of(g, *at))).collect();
        cells
    });
    save_config();
    #[cfg(windows)]
    for (kind, at) in cells {
        let (Some(w), Some((x, y))) = (app.get_webview_window(&format!("{LABEL_PREFIX}{kind}")), to_screen(kind, place_of(g, at))) else { continue };
        if let Ok(h) = w.hwnd() {
            imp::glide(h.0 as isize, x, y);
        }
    }
    let _ = app.emit("widget-layout", layout);
}

#[derive(Serialize)]
pub struct LayoutPreview {
    id: &'static str,
    name: &'static str,
    /// Each enabled widget: (kind, column, row, columns wide, rows tall).
    items: Vec<(&'static str, i32, i32, i32, i32)>,
}

#[derive(Serialize)]
pub struct Layouts {
    cols: i32,
    rows: i32,
    /// The arrangement the widgets are in right now (None: moved by hand).
    active: Option<String>,
    layouts: Vec<LayoutPreview>,
}

/// The six arrangements of the enabled widgets on this screen, for the chooser's thumbnails.
#[tauri::command]
pub fn widget_layouts() -> Option<Layouts> {
    let g = grid()?;
    let (enabled, current) = with_config(|c| {
        let enabled = c.enabled();
        let current: Vec<(&'static str, Cell)> =
            enabled.iter().filter_map(|&k| c.places.get(k).map(|p| (k, g.nearest(k, p.x, p.y)))).collect();
        (enabled, current)
    });
    // Highlighted only while the widgets really sit that way (moved by hand: none).
    let active = wl::LAYOUTS.iter().find(|(id, _)| wl::arrange(id, &enabled, g) == current).map(|(id, _)| id.to_string());
    let layouts = wl::LAYOUTS
        .iter()
        .map(|&(id, name)| LayoutPreview {
            id,
            name,
            items: wl::arrange(id, &enabled, g)
                .into_iter()
                .map(|(k, at)| {
                    let (sc, sr) = wl::span(k);
                    (k, at.c, at.r, sc, sr)
                })
                .collect(),
        })
        .collect();
    Some(Layouts { cols: g.cols, rows: g.rows, active, layouts })
}

/// The clock's style.
#[tauri::command]
pub fn clock_style() -> &'static str {
    with_config(|c| c.clock_style())
}

/// Change the clock's style. When the size changes (1×1 ↔ 2×1) and the clock no longer fits where it is, it moves
/// to the nearest free spot — it never pushes the other widgets. Every window hears "clock-style".
#[tauri::command]
pub fn set_clock_style<R: Runtime>(app: AppHandle<R>, style: String) -> Result<(), String> {
    let style = wl::CLOCK_STYLES.iter().find(|(id, _)| *id == style).map(|(id, _)| *id).ok_or("Estilo desconocido")?;
    let was_wide = with_config(|c| wl::clock_style_wide(c.clock_style()));
    let wide = wl::clock_style_wide(style);
    with_config(|c| c.clock_style = Some(style.to_string()));
    wl::set_clock_wide(wide);
    if wide != was_wide {
        if let Some(g) = grid() {
            with_config(|c| {
                let Some(p) = c.places.get("clock").copied() else { return };
                let others: Vec<(&str, Cell)> = c
                    .enabled()
                    .into_iter()
                    .filter(|k| *k != "clock")
                    .filter_map(|k| c.places.get(k).map(|q| (k, g.nearest(k, q.x, q.y))))
                    .collect();
                let at = wl::drop_at("clock", p.x, p.y, &others, g);
                c.places.insert("clock".into(), place_of(g, at));
            });
        }
    }
    save_config();
    #[cfg(windows)]
    if wide != was_wide && crate::desktop::is_desktop_mode() && app.get_webview_window(&format!("{LABEL_PREFIX}clock")).is_some() {
        ensure_one(&app, "clock").map_err(|e| e.to_string())?;
    }
    let _ = app.emit("clock-style", style);
    Ok(())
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
        // A widget turned on takes the first free spot of the arrangement; one turned off frees its cells.
        resolve_all();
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

/// Edit mode: move the calling widget with the mouse (call on mouse down). When the button is released it glides
/// into the nearest grid spot — or, when that one is taken, the nearest free one — and stays there.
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
            // MONITOR in its own statement: `grid()` locks it too, and a lock still held here deadlocked the
            // main thread (Helios froze on the first drop).
            let monitor = *MONITOR.lock().unwrap();
            let (Some((mx, my, _, _, s)), Some(g)) = (monitor, grid()) else { return };
            let (wx, wy) = ((x - mx) as f64 / s, (y - my) as f64 / s);
            let at = with_config(|c| {
                let others: Vec<(&str, Cell)> = c
                    .enabled()
                    .into_iter()
                    .filter(|k| *k != kind)
                    .filter_map(|k| c.places.get(k).map(|p| (k, g.nearest(k, p.x, p.y))))
                    .collect();
                let at = wl::drop_at(kind, wx, wy, &others, g);
                c.places.insert(kind.to_string(), place_of(g, at));
                at
            });
            save_config();
            if let Some((cx, cy)) = to_screen(kind, place_of(g, at)) {
                imp::glide(raw, cx, cy);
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

    /// Slide the window to (`x`, `y`) physical px in ~170 ms, easing out (snapping into a grid spot, or a new
    /// arrangement). Runs on its own thread: moving another thread's window is allowed.
    pub fn glide(raw: isize, x: i32, y: i32) {
        std::thread::spawn(move || unsafe {
            let mut r = RECT::default();
            if GetWindowRect(hwnd(raw), &mut r).is_err() {
                return move_to(raw, x, y);
            }
            let (x0, y0) = (r.left, r.top);
            const STEPS: i32 = 12;
            for i in 1..=STEPS {
                let t = i as f64 / STEPS as f64;
                let e = 1.0 - (1.0 - t).powi(3);
                let nx = x0 + ((x - x0) as f64 * e).round() as i32;
                let ny = y0 + ((y - y0) as f64 * e).round() as i32;
                let _ = SetWindowPos(hwnd(raw), None, nx, ny, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
                std::thread::sleep(std::time::Duration::from_millis(14));
            }
            move_to(raw, x, y);
        });
    }

    pub fn move_to(raw: isize, x: i32, y: i32) {
        unsafe {
            let _ = SetWindowPos(hwnd(raw), None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
}
