//! Power: the power button's card (sleep, lock, sign out, restart, shut down) and the battery card's power mode
//! (best efficiency / balanced / best performance) and battery health.

use serde::Serialize;

/// "sleep" | "lock" | "signout" | "restart" | "shutdown".
#[tauri::command]
pub async fn power_action(action: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || imp::action(&action)).await.map_err(|e| e.to_string())?
}

/// "efficiency" | "balanced" | "performance" — Windows' power mode (Settings › Power › Power mode).
#[tauri::command]
pub async fn power_mode() -> Option<&'static str> {
    tauri::async_runtime::spawn_blocking(imp::mode).await.ok().flatten()
}

#[tauri::command]
pub async fn set_power_mode(mode: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || imp::set_mode(&mode)).await.map_err(|e| e.to_string())?
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatteryHealth {
    /// Full charge capacity as a share of the design capacity, 0–100.
    percent: u8,
    full_mwh: u32,
    design_mwh: u32,
}

#[tauri::command]
pub async fn battery_health() -> Option<BatteryHealth> {
    tauri::async_runtime::spawn_blocking(imp::health).await.ok().flatten()
}

/// Power mode overlay GUIDs (Windows 10/11).
const MODES: [(&str, u128); 3] = [
    ("efficiency", 0x961cc777_2547_4f9d_8174_7d86181b8a7a),
    ("balanced", 0),
    ("performance", 0xded574b5_45a0_4f42_8737_46345c09c238),
];

#[cfg(windows)]
mod imp {
    use super::*;
    use windows::Win32::Foundation::{CloseHandle, HANDLE, LUID};
    use windows::Win32::Security::{
        AdjustTokenPrivileges, LUID_AND_ATTRIBUTES, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED, SE_SHUTDOWN_NAME,
        TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY,
    };
    use windows::Win32::System::Power::SetSuspendState;
    use windows::Win32::System::Shutdown::{
        EWX_LOGOFF, EWX_POWEROFF, EWX_REBOOT, ExitWindowsEx, LockWorkStation, SHTDN_REASON_FLAG_PLANNED,
        SHTDN_REASON_MAJOR_OTHER,
    };
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    use windows::core::GUID;

    // powrprof.dll exports behind Settings' power mode slider: undocumented, so neither the windows crate nor the
    // SDK's import library have them; raw-dylib links to the DLL directly.
    #[link(name = "powrprof", kind = "raw-dylib")]
    unsafe extern "system" {
        fn PowerGetEffectiveOverlayScheme(id: *mut GUID) -> u32;
        fn PowerSetActiveOverlayScheme(id: *const GUID) -> u32;
    }

    /// Restart / shut down need SeShutdownPrivilege enabled on our token.
    fn enable_shutdown_privilege() -> Result<(), String> {
        unsafe {
            let mut token = HANDLE::default();
            OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut token).map_err(|e| e.message())?;
            let mut luid = LUID::default();
            let r = LookupPrivilegeValueW(None, SE_SHUTDOWN_NAME, &mut luid).and_then(|_| {
                let tp = TOKEN_PRIVILEGES { PrivilegeCount: 1, Privileges: [LUID_AND_ATTRIBUTES { Luid: luid, Attributes: SE_PRIVILEGE_ENABLED }] };
                AdjustTokenPrivileges(token, false, Some(&tp), 0, None, None)
            });
            let _ = CloseHandle(token);
            r.map_err(|e| e.message())
        }
    }

    pub fn action(action: &str) -> Result<(), String> {
        let reason = SHTDN_REASON_MAJOR_OTHER | SHTDN_REASON_FLAG_PLANNED;
        unsafe {
            match action {
                "sleep" => {
                    if !SetSuspendState(false, false, false) {
                        return Err("Windows no pudo suspender el equipo".into());
                    }
                }
                "lock" => LockWorkStation().map_err(|e| e.message())?,
                "signout" => ExitWindowsEx(EWX_LOGOFF, reason).map_err(|e| e.message())?,
                "restart" | "shutdown" => {
                    enable_shutdown_privilege()?;
                    let flags = if action == "restart" { EWX_REBOOT } else { EWX_POWEROFF };
                    ExitWindowsEx(flags, reason).map_err(|e| e.message())?;
                }
                _ => return Err("Acción desconocida".into()),
            }
        }
        Ok(())
    }

    pub fn mode() -> Option<&'static str> {
        let mut id = GUID::zeroed();
        if unsafe { PowerGetEffectiveOverlayScheme(&mut id) } != 0 {
            return None;
        }
        MODES.iter().find(|(_, g)| GUID::from_u128(*g) == id).map(|(m, _)| *m)
    }

    pub fn set_mode(mode: &str) -> Result<(), String> {
        let (_, g) = MODES.iter().find(|(m, _)| *m == mode).ok_or("Modo desconocido")?;
        let r = unsafe { PowerSetActiveOverlayScheme(&GUID::from_u128(*g)) };
        if r == 0 { Ok(()) } else { Err(format!("Windows no cambió el modo de energía (error {r})")) }
    }

    pub fn health() -> Option<BatteryHealth> {
        use crate::wmi::{first, prop, services};
        use windows::core::w;
        let svc = services(r"ROOT\WMI").ok()?;
        let full = first(&svc, "SELECT FullChargedCapacity FROM BatteryFullChargedCapacity")
            .and_then(|o| prop(&o, w!("FullChargedCapacity")))
            .and_then(|v| u32::try_from(&v).ok())?;
        let design = first(&svc, "SELECT DesignedCapacity FROM BatteryStaticData")
            .and_then(|o| prop(&o, w!("DesignedCapacity")))
            .and_then(|v| u32::try_from(&v).ok())?;
        if design == 0 {
            return None;
        }
        Some(BatteryHealth { percent: ((full as f64 / design as f64) * 100.0).round().min(100.0) as u8, full_mwh: full, design_mwh: design })
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;
    pub fn action(_: &str) -> Result<(), String> {
        Err("Solo disponible en Windows".into())
    }
    pub fn mode() -> Option<&'static str> {
        None
    }
    pub fn set_mode(_: &str) -> Result<(), String> {
        Err("Solo disponible en Windows".into())
    }
    pub fn health() -> Option<BatteryHealth> {
        None
    }
}

#[cfg(all(test, windows))]
mod tests {
    /// Check on this machine (sets the mode it already has): `cargo test reads_power_state -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn reads_power_state() {
        let mode = super::imp::mode();
        println!("modo: {mode:?}");
        if let Some(m) = mode {
            println!("fijar el mismo modo: {:?}", super::imp::set_mode(m)); // no change
        }
        let h = super::imp::health();
        println!("salud: {:?}", h.map(|h| (h.percent, h.full_mwh, h.design_mwh)));
    }
}
