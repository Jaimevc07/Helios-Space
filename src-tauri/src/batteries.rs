//! Battery level of connected Bluetooth devices (headphones, mice, keyboards, phones…), for the battery widget.
//!
//! Windows keeps the level a device reports (HFP headsets, BLE devices with the battery service) as a property of
//! its device node — the same one Settings › Bluetooth shows. Devices that don't report it simply aren't listed.

use serde::Serialize;

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct DeviceBattery {
    name: String,
    /// 0–100
    percent: u8,
    /// "audio" | "mouse" | "keyboard" | "input" | "phone" | "other"
    kind: &'static str,
}

#[tauri::command]
pub async fn device_batteries() -> Vec<DeviceBattery> {
    tauri::async_runtime::spawn_blocking(imp::device_batteries).await.unwrap_or_default()
}

/// (name, level) of the connected devices that report their battery (blocking; for other modules).
pub fn levels() -> Vec<(String, u8)> {
    imp::device_batteries().into_iter().map(|d| (d.name, d.percent)).collect()
}

#[cfg(windows)]
mod imp {
    use super::*;
    use windows::Devices::Enumeration::Pnp::{PnpObject, PnpObjectType};
    use windows_collections::{IIterable, IMapView};
    use windows::Foundation::IPropertyValue;
    use windows::core::{HSTRING, IInspectable, Interface};

    /// DEVPKEY_Bluetooth_Battery (byte, 0–100).
    const BATTERY: &str = "{104EA319-6EE2-4701-BD47-8DDBF425BBE5} 2";
    const CONTAINER: &str = "System.Devices.ContainerId";
    const CONNECTED: &str = "System.Devices.Connected";
    const NAME: &str = "System.ItemNameDisplay";
    const CATEGORY: &str = "System.Devices.Category";

    fn props(list: &[&str]) -> IIterable<HSTRING> {
        IIterable::from(list.iter().map(|s| HSTRING::from(*s)).collect::<Vec<_>>())
    }

    fn get(map: &IMapView<HSTRING, IInspectable>, key: &str) -> Option<IPropertyValue> {
        map.Lookup(&HSTRING::from(key)).ok()?.cast::<IPropertyValue>().ok()
    }

    fn kind(categories: &[String], name: &str) -> &'static str {
        let all = format!("{} {}", categories.join(" "), name).to_lowercase();
        if all.contains("mouse") || all.contains("ratón") {
            "mouse"
        } else if all.contains("keyboard") || all.contains("teclado") {
            "keyboard"
        } else if ["audio", "headphone", "headset", "speaker", "buds", "auricular", "pods"].iter().any(|k| all.contains(k)) {
            "audio"
        } else if all.contains("phone") || all.contains("teléfono") {
            "phone"
        } else if all.contains("input") || all.contains("gamepad") || all.contains("controller") {
            "input"
        } else {
            "other"
        }
    }

    pub fn device_batteries() -> Vec<DeviceBattery> {
        use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        // AQS can't filter on this property key ("full text search is not supported"): take every present
        // device node (a few hundred) and keep the ones that have it.
        let filter = HSTRING::from("System.Devices.Present:=System.StructuredQueryType.Boolean#True");
        let Ok(nodes) = PnpObject::FindAllAsyncAqsFilter(PnpObjectType::Device, &props(&[BATTERY, CONTAINER]), &filter)
            .and_then(|op| op.join())
        else {
            return Vec::new();
        };

        let mut out: Vec<DeviceBattery> = Vec::new();
        let mut seen: Vec<String> = Vec::new();
        for node in nodes {
            let Ok(p) = node.Properties() else { continue };
            let Some(percent) = get(&p, BATTERY).and_then(|v| v.GetUInt8().ok()) else { continue };
            // One device shows up as several nodes (one per profile/service): group them by container.
            let Some(container) = get(&p, CONTAINER).and_then(|v| v.GetGuid().ok()) else { continue };
            let id = format!("{{{container:?}}}");
            if seen.contains(&id) {
                continue;
            }
            seen.push(id.clone());

            let Ok(c) = PnpObject::CreateFromIdAsync(PnpObjectType::DeviceContainer, &HSTRING::from(&id), &props(&[CONNECTED, NAME, CATEGORY]))
                .and_then(|op| op.join())
            else {
                continue;
            };
            let Ok(cp) = c.Properties() else { continue };
            if !get(&cp, CONNECTED).and_then(|v| v.GetBoolean().ok()).unwrap_or(false) {
                continue; // the last level a disconnected device reported is stale
            }
            let name = get(&cp, NAME).and_then(|v| v.GetString().ok()).map(|s| s.to_string()).unwrap_or_default();
            let mut cats = windows::core::Array::<HSTRING>::new();
            let categories: Vec<String> = match get(&cp, CATEGORY) {
                Some(v) if v.GetStringArray(&mut cats).is_ok() => cats.iter().map(|s| s.to_string()).collect(),
                _ => Vec::new(),
            };
            out.push(DeviceBattery { kind: kind(&categories, &name), name, percent: percent.min(100) });
        }
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;
    pub fn device_batteries() -> Vec<DeviceBattery> {
        Vec::new()
    }
}

#[cfg(all(test, windows))]
mod tests {
    /// Manual check against this machine's devices: `cargo test lists_connected_devices -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn lists_connected_devices() {
        let t = std::time::Instant::now();
        let list = super::imp::device_batteries();
        println!("{:?}", t.elapsed());
        for d in list {
            println!("{} — {}% ({})", d.name, d.percent, d.kind);
        }
    }
}
