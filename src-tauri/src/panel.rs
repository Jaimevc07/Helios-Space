//! The panel: one bigger window centred on the screen, for what doesn't fit in a widget — the task list with
//! dates and reminders ("tasks"), the pomodoro ("pomodoro") and the weather forecast ("weather"). It closes with Esc, its ✕, or when another
//! window takes the focus (the page has no native pop-ups, so losing the focus always means "clicked elsewhere").
//!
//! Also here: Windows notifications, for task reminders and pomodoro phase changes.

use serde::Serialize;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, Runtime};
use tauri_plugin_notification::NotificationExt;

pub const LABEL: &str = "panel";

#[derive(Clone, Serialize)]
pub struct Shown {
    kind: String,
    /// What to select in it (a task id).
    arg: Option<String>,
}

static SHOWN: Mutex<Option<Shown>> = Mutex::new(None);

/// Size in CSS px.
fn size(kind: &str) -> (f64, f64) {
    match kind {
        "pomodoro" => (400.0, 520.0),
        "weather" => (460.0, 540.0),
        _ => (680.0, 520.0),
    }
}

/// Open the `kind` panel centred on the monitor of the calling window, showing `arg` (a task id) if given.
#[tauri::command]
pub async fn open_panel<R: Runtime>(app: AppHandle<R>, window: tauri::Window<R>, kind: String, arg: Option<String>) -> Result<(), String> {
    let e = |e: tauri::Error| e.to_string();
    let monitor = match window.current_monitor().map_err(e)? {
        Some(m) => m,
        None => window.primary_monitor().map_err(e)?.ok_or("Sin monitor")?,
    };
    let scale = monitor.scale_factor();
    let (mp, ms) = (monitor.position(), monitor.size());
    let (w, h) = size(&kind);
    let (pw, ph) = ((w * scale).round() as i32, (h * scale).round() as i32);
    let left = mp.x + (ms.width as i32 - pw) / 2;
    let top = mp.y + (ms.height as i32 - ph) / 2;

    let panel = match app.get_webview_window(LABEL) {
        Some(p) => p,
        None => tauri::WebviewWindowBuilder::new(&app, LABEL, tauri::WebviewUrl::default())
            .title("Helios")
            .transparent(true)
            .decorations(false)
            .shadow(false)
            .resizable(false)
            .skip_taskbar(true)
            .always_on_top(true)
            .visible(false)
            .disable_drag_drop_handler()
            .build()
            .map_err(e)?,
    };
    panel.set_position(tauri::PhysicalPosition::new(left, top)).map_err(e)?;
    panel.set_size(tauri::PhysicalSize::new(pw as u32, ph as u32)).map_err(e)?;
    let shown = Shown { kind, arg };
    *SHOWN.lock().unwrap() = Some(shown.clone());
    let _ = panel.emit_to(LABEL, "panel-show", shown);
    #[cfg(windows)]
    if let Ok(h) = panel.hwnd() {
        crate::dock::imp::tool_window(h.0 as isize); // on every virtual desktop
    }
    panel.show().map_err(e)?;
    let _ = panel.set_focus();
    Ok(())
}

/// What the panel should show (the page asks on load: the first "panel-show" can come before it listens).
#[tauri::command]
pub fn panel_shown() -> Option<Shown> {
    SHOWN.lock().unwrap().clone()
}

#[tauri::command]
pub fn close_panel<R: Runtime>(app: AppHandle<R>) {
    close(&app);
}

pub fn close<R: Runtime>(app: &AppHandle<R>) {
    if SHOWN.lock().unwrap().take().is_none() {
        return;
    }
    if let Some(p) = app.get_webview_window(LABEL) {
        let _ = p.hide();
        let _ = p.emit_to(LABEL, "panel-hide", ());
    }
}

/// A Windows notification (reminders, pomodoro).
#[tauri::command]
pub fn notify<R: Runtime>(app: AppHandle<R>, title: String, body: String) -> Result<(), String> {
    app.notification().builder().title(title).body(body).show().map_err(|e| e.to_string())
}
