//! Bluetooth from the Bluetooth card: find nearby devices that aren't paired yet, pair one, forget (unpair) one.
//! Connecting / disconnecting audio devices lives in audio.rs.

use serde::Serialize;

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BtFound {
    /// Association endpoint id, to pair it.
    id: String,
    name: String,
    /// "audio" | "input" | "phone" | "computer" | "other"
    kind: &'static str,
}

/// Look for nearby unpaired devices (classic and Low Energy) for a few seconds.
#[tauri::command]
pub async fn bt_scan() -> Vec<BtFound> {
    tauri::async_runtime::spawn_blocking(imp::scan).await.unwrap_or_default()
}

/// Pair a device found by `bt_scan`. Windows shows its own prompt if the device asks for a PIN.
#[tauri::command]
pub async fn bt_pair(id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || imp::pair(&id)).await.map_err(|e| e.to_string())?
}

/// Forget (unpair) a paired device, by its address (hex, as `bluetooth_devices` reports it).
#[tauri::command]
pub async fn bt_forget(address: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || imp::forget(&address)).await.map_err(|e| e.to_string())?
}

/// Kind from the class-of-device major class, or a guess from the name (Low Energy devices have no class).
fn kind(major: Option<u32>, name: &str) -> &'static str {
    match major {
        Some(1) => return "computer",
        Some(2) => return "phone",
        Some(4) => return "audio",
        Some(5) => return "input",
        _ => {}
    }
    let n = name.to_lowercase();
    if ["buds", "pods", "headphone", "headset", "speaker", "audio", "auricular", "parlante", "wh-", "wf-"].iter().any(|k| n.contains(k)) {
        "audio"
    } else if ["mouse", "keyboard", "teclado", "controller", "gamepad", "mando", "pen", "lápiz"].iter().any(|k| n.contains(k)) {
        "input"
    } else if ["phone", "iphone", "galaxy", "pixel", "redmi", "xiaomi"].iter().any(|k| n.contains(k)) {
        "phone"
    } else {
        "other"
    }
}

/// Unnamed Low Energy advertisers show up as their address; they are noise in the list.
fn useful_name(name: &str) -> bool {
    let n = name.trim();
    !n.is_empty() && !n.starts_with("Bluetooth ") && !(n.len() == 17 && n.matches(':').count() == 5)
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::sync::{Arc, Mutex};
    use windows::Devices::Bluetooth::{BluetoothDevice, BluetoothLEDevice};
    use windows::Devices::Enumeration::{
        DeviceInformation, DeviceInformationKind, DeviceInformationUpdate, DevicePairingResultStatus, DeviceWatcher,
    };
    use windows::Foundation::{IPropertyValue, TypedEventHandler};
    use windows::Win32::Devices::Bluetooth::{BLUETOOTH_ADDRESS, BLUETOOTH_ADDRESS_0, BluetoothRemoveDevice};
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
    use windows::core::{HSTRING, Interface};
    use windows_collections::IIterable;

    const COD_MAJOR: &str = "System.Devices.Aep.Bluetooth.Cod.Major";

    fn com() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
    }

    pub fn scan() -> Vec<BtFound> {
        com();
        let found: Arc<Mutex<Vec<BtFound>>> = Arc::default();
        let selectors = [BluetoothDevice::GetDeviceSelectorFromPairingState(false), BluetoothLEDevice::GetDeviceSelectorFromPairingState(false)];
        let mut watchers: Vec<DeviceWatcher> = Vec::new();
        for sel in selectors.into_iter().flatten() {
            let props = IIterable::from(vec![HSTRING::from(COD_MAJOR)]);
            let Ok(w) = DeviceInformation::CreateWatcherWithKindAqsFilterAndAdditionalProperties(&sel, &props, DeviceInformationKind::AssociationEndpoint) else {
                continue;
            };
            let f = found.clone();
            let added = TypedEventHandler::<DeviceWatcher, DeviceInformation>::new(move |_, info| {
                let Ok(info) = info.ok() else { return Ok(()) };
                let name = info.Name().map(|n| n.to_string()).unwrap_or_default();
                if !useful_name(&name) {
                    return Ok(());
                }
                let major = info
                    .Properties()
                    .ok()
                    .and_then(|p| p.Lookup(&HSTRING::from(COD_MAJOR)).ok())
                    .and_then(|v| v.cast::<IPropertyValue>().ok())
                    .and_then(|v| v.GetUInt32().ok());
                let id = info.Id().map(|i| i.to_string()).unwrap_or_default();
                let mut list = f.lock().unwrap();
                if !list.iter().any(|d| d.name == name) {
                    list.push(BtFound { kind: kind(major, &name), name, id });
                }
                Ok(())
            });
            // Association endpoint watchers raise nothing at all unless Updated and Removed are handled too.
            let ignore = || TypedEventHandler::<DeviceWatcher, DeviceInformationUpdate>::new(|_, _| Ok(()));
            if w.Added(&added).is_ok() && w.Updated(&ignore()).is_ok() && w.Removed(&ignore()).is_ok() && w.Start().is_ok() {
                watchers.push(w);
            }
        }
        std::thread::sleep(std::time::Duration::from_secs(6));
        for w in watchers {
            let _ = w.Stop();
        }
        let mut out = found.lock().unwrap().clone();
        out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        out
    }

    pub fn pair(id: &str) -> Result<(), String> {
        com();
        let e = |e: windows::core::Error| e.message();
        let props: IIterable<HSTRING> = IIterable::from(Vec::<HSTRING>::new());
        let info = DeviceInformation::CreateFromIdAsyncWithKindAndAdditionalProperties(&HSTRING::from(id), &props, DeviceInformationKind::AssociationEndpoint)
            .and_then(|op| op.join())
            .map_err(e)?;
        let status = info.Pairing().and_then(|p| p.PairAsync()).and_then(|op| op.join()).and_then(|r| r.Status()).map_err(e)?;
        match status {
            DevicePairingResultStatus::Paired | DevicePairingResultStatus::AlreadyPaired => Ok(()),
            DevicePairingResultStatus::AuthenticationTimeout => Err("Se agotó el tiempo: confirma el emparejamiento en el dispositivo".into()),
            DevicePairingResultStatus::AuthenticationFailure | DevicePairingResultStatus::Failed => Err("No se pudo emparejar: el código no coincidió".into()),
            DevicePairingResultStatus::PairingCanceled | DevicePairingResultStatus::RejectedByHandler => Err("Emparejamiento cancelado".into()),
            DevicePairingResultStatus::NotReadyToPair | DevicePairingResultStatus::ConnectionRejected => Err("El dispositivo no está en modo de emparejamiento".into()),
            _ => Err("No se pudo emparejar. Acércalo y ponlo en modo de emparejamiento".into()),
        }
    }

    pub fn forget(address: &str) -> Result<(), String> {
        let addr = u64::from_str_radix(address, 16).map_err(|_| "Dirección no válida")?;
        let a = BLUETOOTH_ADDRESS { Anonymous: BLUETOOTH_ADDRESS_0 { ullLong: addr } };
        let r = unsafe { BluetoothRemoveDevice(&a) };
        if r == 0 { Ok(()) } else { Err(format!("No se pudo olvidar el dispositivo (error {r})")) }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;
    pub fn scan() -> Vec<BtFound> {
        Vec::new()
    }
    pub fn pair(_: &str) -> Result<(), String> {
        Err("Solo disponible en Windows".into())
    }
    pub fn forget(_: &str) -> Result<(), String> {
        Err("Solo disponible en Windows".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tipo_por_clase_o_por_nombre() {
        assert_eq!(kind(Some(4), "X"), "audio");
        assert_eq!(kind(Some(5), "X"), "input");
        assert_eq!(kind(None, "Galaxy Buds2"), "audio");
        assert_eq!(kind(None, "MX Master Mouse"), "input");
        assert_eq!(kind(None, "iPhone de Ana"), "phone");
        assert_eq!(kind(None, "Termostato"), "other");
    }

    #[test]
    fn descarta_anuncios_sin_nombre() {
        assert!(!useful_name(""));
        assert!(!useful_name("Bluetooth 4a:12:aa:bb:cc:dd"));
        assert!(!useful_name("4A:12:AA:BB:CC:DD"));
        assert!(useful_name("AirPods de Ana"));
    }

    /// Manual scan on this machine: `cargo test scans_nearby -- --ignored --nocapture`.
    #[test]
    #[ignore]
    #[cfg(windows)]
    fn scans_nearby() {
        for d in imp::scan() {
            println!("cerca: {} ({}) {}", d.name, d.kind, d.id);
        }
    }
}
