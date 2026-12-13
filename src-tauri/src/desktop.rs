//! Desktop mode: Helios is the top bar on every monitor plus the dock, over the normal Windows desktop
//! (wallpaper and desktop icons stay Windows'). The Windows taskbar is hidden; the top bars reserve their height
//! so maximized apps start below them. Windowed mode (Ctrl+Alt+H, or F11 inside the window) shows the main window
//! with the Helios background and the dock inside it.
//!
//! Helios always starts in desktop mode.

use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{LogicalSize, Runtime, WebviewWindow};

static DESKTOP_MODE: AtomicBool = AtomicBool::new(true);

pub fn is_desktop_mode() -> bool {
    DESKTOP_MODE.load(Ordering::SeqCst)
}

/// Startup: always the desktop mode.
///
/// Threading: creating Tauri windows blocks on the event loop, so `enter`/`leave`/`layout` run on worker
/// threads; only what Windows requires on the window's own thread (subclassing) goes to the main thread.
pub fn attach<R: Runtime>(win: &WebviewWindow<R>) -> tauri::Result<()> {
    // Whatever the mode: undo a taskbar takeover left behind by a Helios that died without cleaning up.
    crate::taskbar::recover_stale();

    #[cfg(windows)]
    {
        use tauri::Manager;
        // Monitor plugged/unplugged, resolution or main display changed, or Explorer restarted → lay out again.
        // Windows sends these to every top-level window: debounce, and let the new setup settle.
        let app = win.app_handle().clone();
        static PENDING: AtomicBool = AtomicBool::new(false);
        win::on_display_change(move || {
            if !is_desktop_mode() || PENDING.swap(true, Ordering::SeqCst) {
                return;
            }
            let app = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(800));
                PENDING.store(false, Ordering::SeqCst);
                if is_desktop_mode() {
                    let _ = layout(&app);
                }
            });
        });
        win::hotkeys(win.app_handle().clone());
    }

    let w = win.clone();
    std::thread::spawn(move || {
        let _ = enter(&w);
    });
    Ok(())
}

fn windowed<R: Runtime>(win: &WebviewWindow<R>) -> tauri::Result<()> {
    win.set_decorations(true)?;
    win.set_resizable(true)?;
    win.set_skip_taskbar(false)?;
    win.set_size(LogicalSize::new(1280.0, 800.0))?;
    win.center()?;
    win.maximize()?;
    win.show()?;
    win.set_focus()
}

/// Become the desktop: top bars + dock, Windows taskbar hidden. Worker thread only (see `attach`).
fn enter<R: Runtime>(win: &WebviewWindow<R>) -> tauri::Result<()> {
    #[cfg(debug_assertions)]
    eprintln!("helios: entrar a modo escritorio");
    DESKTOP_MODE.store(true, Ordering::SeqCst);
    #[cfg(windows)]
    {
        use tauri::{Emitter, Manager};
        win.hide()?; // no Helios background: the Windows desktop shows through
        layout(win.app_handle())?;
        let _ = win.app_handle().emit("desktop-mode", true);
    }
    Ok(())
}

/// Back to a normal window: taskbar restored, top bars and dock closed. Worker thread only (see `attach`).
fn leave<R: Runtime>(win: &WebviewWindow<R>) -> tauri::Result<()> {
    #[cfg(debug_assertions)]
    eprintln!("helios: salir a modo ventana");
    DESKTOP_MODE.store(false, Ordering::SeqCst);
    #[cfg(windows)]
    {
        use tauri::{Emitter, Manager};
        crate::taskbar::restore();
        crate::dock::close(win.app_handle());
        crate::widget::close(win.app_handle());
        windowed(win)?;
        let _ = win.app_handle().emit("desktop-mode", false);
    }
    Ok(())
}

#[tauri::command]
pub fn desktop_mode() -> bool {
    is_desktop_mode()
}

/// Switch between the desktop mode and a normal window. Returns the new mode (true = desktop).
#[tauri::command]
pub fn toggle_desktop_mode<R: Runtime>(app: tauri::AppHandle<R>) -> bool {
    use tauri::Manager;
    static BUSY: AtomicBool = AtomicBool::new(false);
    if BUSY.swap(true, Ordering::SeqCst) {
        return is_desktop_mode(); // a switch is already in progress
    }
    let to_desktop = !is_desktop_mode();
    std::thread::spawn(move || {
        if let Some(main) = app.get_webview_window("main") {
            let _ = if to_desktop { enter(&main) } else { leave(&main) };
        }
        BUSY.store(false, Ordering::SeqCst);
    });
    to_desktop
}

/// A top bar on every monitor ("topbar" on the primary, "topbar-N" elsewhere) and the dock on the primary;
/// top bars of monitors that are gone are closed. Safe to call again. Worker thread only: it creates windows.
#[cfg(windows)]
fn layout<R: Runtime>(app: &tauri::AppHandle<R>) -> tauri::Result<()> {
    use tauri::Manager;

    let Some(main) = app.get_webview_window("main") else { return Ok(()) };
    let Some(primary) = main.primary_monitor()?.or(main.current_monitor()?) else { return Ok(()) };
    let others: Vec<tauri::Monitor> =
        main.available_monitors()?.into_iter().filter(|m| m.position() != primary.position()).collect();
    #[cfg(debug_assertions)]
    eprintln!("helios: layout — principal {:?}, {} monitor(es) más", primary.size(), others.len());

    crate::dock::ensure(app, &primary)?;
    crate::widget::ensure(app, &primary)?;
    let mut labels = vec![crate::dock::TOPBAR_LABEL.to_string()];
    let mut bars = vec![crate::dock::ensure_topbar(app, crate::dock::TOPBAR_LABEL, &primary)?];
    for (i, m) in others.iter().enumerate() {
        let label = format!("{}-{i}", crate::dock::TOPBAR_LABEL);
        bars.push(crate::dock::ensure_topbar(app, &label, m)?);
        labels.push(label);
    }
    crate::dock::close_topbars_except(app, &labels);

    // On the main thread: listen for display changes on the primary top bar, then hide the taskbar and
    // reserve every top bar's height.
    let fresh = win::take_explorer_restarted();
    app.run_on_main_thread(move || {
        win::watch_messages(windows::Win32::Foundation::HWND(bars[0].hwnd as _));
        if fresh {
            crate::taskbar::reattach(&bars);
        } else {
            crate::taskbar::start(&bars);
        }
        #[cfg(debug_assertions)]
        eprintln!("helios: {} barra(s) superior(es) + dock", bars.len());
    })?;
    crate::splash::laid_out();
    Ok(())
}

#[cfg(windows)]
mod win {
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicBool, Ordering};
    use tauri::Runtime;
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::UI::Input::KeyboardAndMouse::{MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, RegisterHotKey};
    use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
    use windows::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG, RegisterWindowMessageW, WM_DISPLAYCHANGE, WM_HOTKEY};
    use windows::core::w;

    /// Called (from the window procedure) when the display configuration changes or Explorer restarts.
    static ON_DISPLAY_CHANGE: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

    pub fn on_display_change(f: impl Fn() + Send + Sync + 'static) {
        let _ = ON_DISPLAY_CHANGE.set(Box::new(f));
    }

    /// Set when Explorer broadcasts "TaskbarCreated" (it restarted): the next layout re-registers the AppBars.
    static EXPLORER_RESTARTED: AtomicBool = AtomicBool::new(false);

    pub fn take_explorer_restarted() -> bool {
        EXPLORER_RESTARTED.swap(false, Ordering::SeqCst)
    }

    fn taskbar_created_msg() -> u32 {
        static MSG: OnceLock<u32> = OnceLock::new();
        *MSG.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) })
    }

    unsafe extern "system" fn subclass(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _id: usize, _data: usize) -> LRESULT {
        // Our own "TaskbarCreated" (tray.rs asks programs to re-add their icons) is not Explorer restarting.
        let own = msg == taskbar_created_msg() && crate::tray::own_broadcast();
        if !own && (msg == WM_DISPLAYCHANGE || msg == taskbar_created_msg()) {
            if msg != WM_DISPLAYCHANGE {
                EXPLORER_RESTARTED.store(true, Ordering::SeqCst);
            }
            if let Some(f) = ON_DISPLAY_CHANGE.get() {
                f();
            }
        }
        unsafe { DefSubclassProc(hwnd, msg, wp, lp) }
    }

    /// Hear WM_DISPLAYCHANGE / "TaskbarCreated" on `hwnd` (a top-level Helios window). Main thread only.
    pub fn watch_messages(hwnd: HWND) {
        unsafe {
            let _ = SetWindowSubclass(hwnd, Some(subclass), 2, 0);
        }
    }

    /// Global shortcuts (no Helios window has the keyboard in desktop mode):
    /// Ctrl+Alt+Q leaves Helios · Ctrl+Alt+H switches between desktop mode and a normal window.
    pub fn hotkeys<R: Runtime>(app: tauri::AppHandle<R>) {
        std::thread::spawn(move || unsafe {
            let mods = MOD_CONTROL | MOD_ALT | MOD_NOREPEAT;
            let quit = RegisterHotKey(None, 1, mods, 'Q' as u32).is_ok();
            let toggle = RegisterHotKey(None, 2, mods, 'H' as u32).is_ok();
            if !quit && !toggle {
                return; // another program owns them
            }
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                if msg.message == WM_HOTKEY {
                    match msg.wParam.0 {
                        1 => app.exit(0),
                        2 => {
                            super::toggle_desktop_mode(app.clone());
                        }
                        _ => {}
                    }
                }
            }
        });
    }
}
