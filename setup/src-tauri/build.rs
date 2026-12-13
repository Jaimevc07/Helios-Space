//! Embeds the NSIS installer produced by the main app's `tauri build` into this setup executable.
//!
//! Inputs (set by `scripts/build-setup.mjs`, with fallbacks for local builds):
//! - `HELIOS_PAYLOAD`: path to `Helios_<v>_x64-setup.exe`
//! - `HELIOS_APP_BYTES`: size of the installed main binary, used to estimate progress

use std::{env, fs, path::PathBuf};

fn newest_setup(dir: &PathBuf) -> Option<PathBuf> {
    fs::read_dir(dir)
        .ok()?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.to_string_lossy().ends_with("-setup.exe"))
        .max_by_key(|p| fs::metadata(p).and_then(|m| m.modified()).ok())
}

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let app_release = manifest.join("../../src-tauri/target/release");

    println!("cargo:rerun-if-env-changed=HELIOS_PAYLOAD");
    println!("cargo:rerun-if-env-changed=HELIOS_APP_BYTES");

    let payload = env::var("HELIOS_PAYLOAD")
        .map(PathBuf::from)
        .ok()
        .or_else(|| newest_setup(&app_release.join("bundle/nsis")))
        .expect("No se encontró el instalador NSIS. Ejecuta antes `npm run tauri build` (o define HELIOS_PAYLOAD).");
    println!("cargo:rerun-if-changed={}", payload.display());

    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    fs::copy(&payload, out.join("payload.exe")).expect("No se pudo copiar el instalador NSIS");

    let app_bytes = env::var("HELIOS_APP_BYTES")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .or_else(|| fs::metadata(app_release.join("helios.exe")).ok().map(|m| m.len()))
        .unwrap_or(12_000_000);
    println!("cargo:rustc-env=HELIOS_APP_BYTES={app_bytes}");

    tauri_build::build();
}