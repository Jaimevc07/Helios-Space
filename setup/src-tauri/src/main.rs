//! Helios' branded installer: a small window that runs the embedded NSIS installer silently (`/S /D=<dir>`),
//! reports progress to the UI, optionally adds Helios to the startup programs and opens it at the end.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::Serialize;
use std::{
    fs,
    path::PathBuf,
    process::Command,
    thread,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Window};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

const PAYLOAD: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/payload.exe"));
const PRODUCT: &str = "Helios";
const BIN: &str = "helios.exe";
/// Where NSIS records the install folder (`Software\<publisher>\<product>`, see tauri.conf.json).
const INSTALL_KEY: &str = r"HKCU\Software\Helios\Helios";
/// The user's startup programs: Windows starts Helios at sign-in.
const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const NO_WINDOW: u32 = 0x0800_0000;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Info {
    version: String,
    default_dir: String,
    /// Folder of an existing installation (it gets updated in place).
    existing: Option<String>,
    /// Helios already starts with Windows (keeps the choice on an update).
    autostart: bool,
}

fn quiet(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    cmd.creation_flags(NO_WINDOW);
    cmd
}

/// A REG_SZ value (`None` = the key's default value).
fn reg_value(key: &str, name: Option<&str>) -> Option<String> {
    let mut cmd = Command::new("reg");
    cmd.args(["query", key]);
    match name {
        Some(n) => cmd.args(["/v", n]),
        None => cmd.arg("/ve"),
    };
    let out = quiet(&mut cmd).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().find(|l| l.contains("REG_SZ"))?;
    Some(line.split("REG_SZ").nth(1)?.trim().trim_matches('"').to_string())
}

/// Install folder recorded by a previous install.
fn existing_dir() -> Option<String> {
    let dir = reg_value(INSTALL_KEY, None)?;
    PathBuf::from(&dir).join(BIN).exists().then_some(dir)
}

#[tauri::command]
fn info(app: AppHandle) -> Info {
    let local = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| r"C:\Users\Public".into());
    let existing = existing_dir();
    Info {
        version: app.package_info().version.to_string(),
        default_dir: existing.clone().unwrap_or_else(|| format!(r"{local}\{PRODUCT}")),
        // New installs: on by default. Updates: whatever the user had.
        autostart: existing.is_none() || reg_value(RUN_KEY, Some(PRODUCT)).is_some(),
        existing,
    }
}

/// Add Helios to (or take it out of) the startup programs.
fn set_autostart(dir: &str, on: bool) -> Result<(), String> {
    let mut cmd = Command::new("reg");
    if on {
        let exe = PathBuf::from(dir).join(BIN);
        cmd.args(["add", RUN_KEY, "/v", PRODUCT, "/t", "REG_SZ", "/d", &format!("\"{}\"", exe.display()), "/f"]);
    } else {
        if reg_value(RUN_KEY, Some(PRODUCT)).is_none() {
            return Ok(());
        }
        cmd.args(["delete", RUN_KEY, "/v", PRODUCT, "/f"]);
    }
    let ok = quiet(&mut cmd).status().map(|s| s.success()).unwrap_or(false);
    if ok { Ok(()) } else { Err("Helios quedó instalado, pero no se pudo configurar el inicio con Windows.".into()) }
}

#[tauri::command]
fn install(window: Window, dir: String, autostart: bool) -> Result<(), String> {
    let dir = dir.trim().trim_end_matches(['\\', '/']).to_string();
    if dir.is_empty() {
        return Err("Elige una carpeta de instalación.".into());
    }
    let tmp = std::env::temp_dir().join(format!("helios-setup-{}.exe", std::process::id()));
    fs::write(&tmp, PAYLOAD).map_err(|e| format!("No se pudo preparar la instalación: {e}"))?;

    let target = PathBuf::from(&dir).join(BIN);
    let before = fs::metadata(&target).and_then(|m| m.modified()).ok();

    thread::spawn(move || {
        let result = (|| -> Result<(), String> {
            let mut cmd = Command::new(&tmp);
            cmd.arg("/S");
            // NSIS needs `/D=` last and unquoted, even with spaces in the path.
            #[cfg(windows)]
            cmd.raw_arg(format!("/D={dir}"));
            let mut child = quiet(&mut cmd).spawn().map_err(|e| format!("No se pudo iniciar la instalación: {e}"))?;

            let expected = env!("HELIOS_APP_BYTES").parse::<f64>().unwrap_or(12e6).max(1.0);
            let start = Instant::now();
            loop {
                if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
                    if !status.success() {
                        return Err(format!(
                            "La instalación terminó con el código {}. Si tienes instalada una versión más reciente, desinstálala primero.",
                            status.code().unwrap_or(-1)
                        ));
                    }
                    return set_autostart(&dir, autostart);
                }
                // Bytes of the main binary written so far (ignore the old copy until it's rewritten).
                let written = fs::metadata(&target)
                    .ok()
                    .filter(|m| before.is_none() || m.modified().ok() != before)
                    .map(|m| m.len() as f64)
                    .unwrap_or(0.0);
                let by_bytes = 0.05 + 0.88 * (written / expected).min(1.0);
                // Smooth floor so the bar keeps moving if the file grows in bursts.
                let by_time = 0.6 * (1.0 - (-start.elapsed().as_secs_f64() / 6.0).exp());
                let _ = window.emit("setup-progress", by_bytes.max(by_time).min(0.97));
                thread::sleep(Duration::from_millis(100));
            }
        })();
        let _ = fs::remove_file(&tmp);
        let _ = match result {
            Ok(()) => window.emit("setup-done", ()),
            Err(e) => window.emit("setup-failed", e),
        };
    });
    Ok(())
}

#[tauri::command]
fn launch(app: AppHandle, dir: String) -> Result<(), String> {
    Command::new(PathBuf::from(&dir).join(BIN))
        .current_dir(&dir)
        .spawn()
        .map_err(|e| format!("No se pudo abrir Helios: {e}"))?;
    app.exit(0);
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![info, install, launch])
        .run(tauri::generate_context!())
        .expect("error al iniciar el instalador");
}
