//! Startup screen: while Helios builds the desktop (top bars, dock, widgets), a dark veil over the primary monitor
//! with the Helios logo "loading" (a comet of light running around it) and "Iniciando entorno de trabajo".
//!
//! - It is the first window Helios creates, so it shows as early as possible (also when Windows starts Helios
//!   at sign-in).
//! - It ends when everything is really there: each top bar, dock and widget page reports it has painted
//!   (`shell_ready`). At least `MIN` on screen so it never just flickers; at most `MAX`, so a page that never
//!   reports cannot leave the veil up.
//! - It never gets in the way: click-through, never takes focus, Ctrl+Alt+Q still quits.

use serde::Serialize;
use std::collections::HashSet;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, Runtime};

pub const LABEL: &str = "splash";
const MIN: Duration = Duration::from_millis(1200);
const MAX: Duration = Duration::from_secs(12);
/// The page's exit (logo fills up, then the veil fades) before the window goes away.
const EXIT: Duration = Duration::from_millis(1400);

struct State {
    shown_at: Instant,
    /// Windows whose page has painted.
    ready: HashSet<String>,
    /// The desktop layout has created every window it needs.
    laid_out: bool,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

#[derive(Serialize, Clone, PartialEq)]
struct Progress {
    step: &'static str,
    /// 0–1.
    progress: f64,
}

fn is_part(label: &str) -> bool {
    label == crate::dock::LABEL || label.starts_with(crate::dock::TOPBAR_LABEL) || label.starts_with(crate::widget::LABEL_PREFIX)
}

/// Show the startup screen over the primary monitor. Setup (main thread), before the desktop is built.
pub fn show<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let Some(monitor) = app.primary_monitor()? else { return Ok(()) };
    let (p, s, scale) = (monitor.position(), monitor.size(), monitor.scale_factor());
    // Born at the monitor's size (logical px), so the page lays out once, at its final size.
    let w = tauri::WebviewWindowBuilder::new(app, LABEL, tauri::WebviewUrl::default())
        .title("Helios")
        .inner_size(s.width as f64 / scale, s.height as f64 / scale)
        .position(p.x as f64 / scale, p.y as f64 / scale)
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .resizable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .focused(false)
        .visible(false)
        .disable_drag_drop_handler()
        .build()?;
    w.set_position(tauri::PhysicalPosition::new(p.x, p.y))?;
    w.set_size(tauri::PhysicalSize::new(s.width, s.height))?;
    #[cfg(windows)]
    {
        let raw = w.hwnd()?.0 as isize;
        crate::dock::imp::no_activate(raw);
        crate::dock::imp::tool_window(raw);
        crate::dock::imp::click_through(raw, true);
        crate::dock::imp::show(raw);
    }
    #[cfg(not(windows))]
    w.show()?;

    *STATE.lock().unwrap() = Some(State { shown_at: Instant::now(), ready: HashSet::new(), laid_out: false });
    let app = app.clone();
    std::thread::spawn(move || watch(app));
    Ok(())
}

/// A top bar, dock or widget page has painted.
#[tauri::command]
pub fn shell_ready<R: Runtime>(window: tauri::Window<R>) {
    if let Some(s) = STATE.lock().unwrap().as_mut() {
        s.ready.insert(window.label().to_string());
    }
}

/// The desktop layout created every window (desktop.rs).
pub fn laid_out() {
    if let Some(s) = STATE.lock().unwrap().as_mut() {
        s.laid_out = true;
    }
}

/// Where the startup is: the first part still missing, in the order they appear.
fn progress<R: Runtime>(app: &AppHandle<R>, s: &State) -> (Progress, bool) {
    let parts: Vec<String> = app.webview_windows().into_keys().filter(|l| is_part(l)).collect();
    let pending = |prefix: &str| parts.iter().any(|l| l.starts_with(prefix) && !s.ready.contains(l));
    let done = parts.iter().filter(|l| s.ready.contains(*l)).count();
    let all = s.laid_out && !parts.is_empty() && done == parts.len();
    let step = if all {
        "Listo"
    } else if parts.is_empty() || pending(crate::dock::TOPBAR_LABEL) {
        "Preparando barra superior…"
    } else if pending(crate::dock::LABEL) {
        "Preparando dock…"
    } else if pending(crate::widget::LABEL_PREFIX) || !s.laid_out {
        "Cargando widgets…"
    } else {
        "Casi listo…"
    };
    let fraction = if parts.is_empty() { 0.0 } else { done as f64 / parts.len() as f64 };
    let progress = 0.08 + 0.82 * fraction + if s.laid_out { 0.1 } else { 0.0 };
    (Progress { step, progress: progress.min(1.0) }, all)
}

fn watch<R: Runtime>(app: AppHandle<R>) {
    let mut last: Option<Progress> = None;
    let mut tick = 0u32;
    loop {
        std::thread::sleep(Duration::from_millis(100));
        tick += 1;
        let Some(w) = app.get_webview_window(LABEL) else { break };
        // Top bars and the dock are topmost too and are created after us: stay above them.
        #[cfg(windows)]
        if let Ok(h) = w.hwnd() {
            imp::keep_on_top(h.0 as isize);
        }
        let (p, all, elapsed) = {
            let guard = STATE.lock().unwrap();
            let Some(s) = guard.as_ref() else { break };
            let (p, all) = progress(&app, s);
            (p, all, s.shown_at.elapsed())
        };
        // Changes right away, and again every second (the page may have loaded after the last change).
        if last.as_ref() != Some(&p) || tick % 10 == 0 {
            let _ = w.emit_to(LABEL, "splash-progress", p.clone());
            last = Some(p);
        }
        if (all && elapsed >= MIN) || elapsed >= MAX {
            let _ = w.emit_to(LABEL, "splash-done", ());
            *STATE.lock().unwrap() = None;
            std::thread::sleep(EXIT);
            let _ = w.destroy();
            break;
        }
    }
}

#[cfg(windows)]
mod imp {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos};

    pub fn keep_on_top(raw: isize) {
        unsafe {
            let _ = SetWindowPos(HWND(raw as *mut _), Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }
}
