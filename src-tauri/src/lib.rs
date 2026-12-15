mod apps;
mod audio;
mod batteries;
mod bluetooth;
mod brightness;
mod desktop;
mod dock;
mod flyout;
mod panel;
mod power;
mod quick;
mod splash;
mod status;
mod taskbar;
mod tasks;
mod tray;
mod widget;
mod widget_layout;
#[cfg(windows)]
mod wmi;

use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, RunEvent, WindowEvent};

/// Leave Helios and go back to the normal Windows desktop.
#[tauri::command]
fn quit(app: AppHandle) {
    app.exit(0);
}

/// Tray icon: the always-available way out if the desktop window ever gets in the way.
fn build_tray(app: &tauri::App) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "Mostrar Helios", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Salir de Helios", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &quit])?;
    let mut tray = TrayIconBuilder::with_id("helios")
        .tooltip("Helios")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "quit" => app.exit(0),
            "show" => {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.unminimize();
                    let _ = w.show();
                    let _ = w.set_focus();
                }
            }
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // A crash must never leave Windows without its taskbar.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        taskbar::restore();
        default_hook(info);
    }));

    let mut builder = tauri::Builder::default();
    // Only one Helios: launching it again just exits (the running one stays the desktop).
    // (HELIOS_ALLOW_MULTI=1 lifts this, for side-by-side test instances while developing.)
    if std::env::var("HELIOS_ALLOW_MULTI").is_err() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|_app, _args, _cwd| {}));
    }

    builder
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .manage(apps::IconCache::default())
        .setup(|app| {
            // First of all: the startup screen, so it shows while the rest is built.
            let _ = splash::show(app.handle());
            let win = app.get_webview_window("main").expect("main window");
            // Before Helios' own tray icon: its icon (and everyone else's) then reaches the top bar too.
            tray::start();
            desktop::attach(&win)?;
            build_tray(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            // Z-order is handled by the window subclass in desktop.rs. Here only: "Show desktop" (Win+D)
            // and similar can still minimize us, and a desktop never stays minimized.
            // The panel closes when something else takes the focus (a click outside it).
            if let WindowEvent::Focused(false) = event {
                if window.label() == panel::LABEL {
                    panel::close(window.app_handle());
                }
            }
            if let WindowEvent::Resized(_) = event {
                if desktop::is_desktop_mode() && window.is_minimized().unwrap_or(false) {
                    let _ = window.unminimize();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            quit,
            desktop::toggle_desktop_mode,
            desktop::desktop_mode,
            dock::set_dock_hit,
            dock::set_dock_menu_hit,
            status::system_status,
            status::set_volume,
            batteries::device_batteries,
            widget::widget_interactive,
            widget::widget_drag,
            widget::widgets_config,
            widget::set_widget_enabled,
            widget::widgets_editing,
            widget::set_widgets_editing,
            widget::arrange_widgets,
            widget::set_widget_layout,
            widget::widget_layouts,
            widget::clock_style,
            widget::set_clock_style,
            brightness::brightness,
            brightness::set_brightness,
            status::net_counters,
            audio::audio_outputs,
            audio::set_audio_output,
            audio::bt_audio_connect,
            power::power_action,
            power::power_mode,
            power::set_power_mode,
            power::battery_health,
            flyout::open_flyout,
            flyout::flyout_size,
            flyout::close_flyout,
            flyout::flyout_kind,
            panel::open_panel,
            panel::panel_shown,
            panel::close_panel,
            panel::notify,
            quick::wifi_networks,
            quick::wifi_connect,
            quick::wifi_disconnect,
            quick::wifi_join,
            quick::wifi_forget,
            quick::wifi_set_auto,
            bluetooth::bt_scan,
            bluetooth::bt_pair,
            bluetooth::bt_forget,
            quick::radios,
            quick::set_radio,
            quick::bluetooth_devices,
            quick::audio_device,
            apps::pinned_apps,
            apps::launch,
            apps::shell_icon,
            tasks::running_apps,
            tasks::focus_window,
            tasks::minimize_window,
            tray::tray_icons,
            tray::tray_click,
            splash::shell_ready,
            splash::splash_wallpaper,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Helios")
        .run(|_, event| {
            #[cfg(debug_assertions)]
            if let RunEvent::ExitRequested { code, .. } = &event {
                eprintln!("helios: salida solicitada (code {code:?})");
            }
            if let RunEvent::Exit = event {
                #[cfg(debug_assertions)]
                eprintln!("helios: saliendo");
                taskbar::restore();
            }
        });
}
