//! System status for the top bar: battery, sound, network (Wi-Fi / cable) and Bluetooth.

use serde::Serialize;

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Battery {
    percent: u8,
    charging: bool,
    plugged: bool,
    /// Minutes left on battery (None while plugged in or unknown).
    remaining_min: Option<u32>,
    /// Battery saver is on.
    saver: bool,
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Volume {
    /// 0–100
    level: u8,
    muted: bool,
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Network {
    /// "wifi" | "ethernet" | "none"
    kind: &'static str,
    /// Wi-Fi network name.
    name: Option<String>,
    /// Wi-Fi signal quality, 0–100.
    signal: Option<u8>,
    /// Wi-Fi is associating / authenticating / looking for a network right now.
    connecting: bool,
    /// Ethernet link speed, Mbps.
    link_mbps: Option<u32>,
}

/// The Bluetooth device the top bar names: a connected one, audio first.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BtConnected {
    name: String,
    kind: &'static str,
    /// How many devices are connected in total.
    count: usize,
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    /// None on machines without a battery (desktops).
    battery: Option<Battery>,
    /// None when there is no audio output device.
    volume: Option<Volume>,
    network: Network,
    /// None when there is no Bluetooth radio; Some(on/off) otherwise.
    bluetooth: Option<bool>,
    /// A connected Bluetooth device, if any.
    bt_device: Option<BtConnected>,
}

#[tauri::command]
pub async fn system_status() -> Status {
    tauri::async_runtime::spawn_blocking(imp::status).await.unwrap_or_default()
}

/// Bytes received / sent since boot over the physical network adapters that are up. The internet widget turns two
/// readings into download / upload speed.
#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct NetCounters {
    rx: u64,
    tx: u64,
}

#[tauri::command]
pub async fn net_counters() -> NetCounters {
    tauri::async_runtime::spawn_blocking(imp::net_counters).await.unwrap_or_default()
}

/// Set the output volume (0–100) and/or mute.
#[tauri::command]
pub async fn set_volume(level: Option<u8>, muted: Option<bool>) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || imp::set_volume(level, muted)).await.map_err(|e| e.to_string())?
}

#[cfg(windows)]
mod imp {
    use super::*;
    use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};

    fn com() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
    }

    pub fn status() -> Status {
        com();
        let bluetooth = bluetooth();
        let bt_device = if bluetooth == Some(true) { bt_connected() } else { None };
        Status { battery: battery(), volume: volume(), network: network(), bluetooth, bt_device }
    }

    fn battery() -> Option<Battery> {
        use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
        let mut s = SYSTEM_POWER_STATUS::default();
        unsafe { GetSystemPowerStatus(&mut s) }.ok()?;
        const NO_BATTERY: u8 = 128;
        const UNKNOWN: u8 = 255;
        const CHARGING: u8 = 8;
        if s.BatteryFlag == NO_BATTERY || s.BatteryFlag == UNKNOWN || s.BatteryLifePercent > 100 {
            return None;
        }
        Some(Battery {
            percent: s.BatteryLifePercent,
            charging: s.BatteryFlag & CHARGING != 0,
            plugged: s.ACLineStatus == 1,
            remaining_min: (s.BatteryLifeTime != u32::MAX && s.ACLineStatus != 1).then(|| s.BatteryLifeTime / 60),
            saver: s.SystemStatusFlag & 1 != 0,
        })
    }

    fn endpoint() -> Option<windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume> {
        use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, eMultimedia, eRender};
        unsafe {
            let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
            let dev = e.GetDefaultAudioEndpoint(eRender, eMultimedia).ok()?;
            dev.Activate(CLSCTX_ALL, None).ok()
        }
    }

    fn volume() -> Option<Volume> {
        let v = endpoint()?;
        unsafe {
            let level = v.GetMasterVolumeLevelScalar().ok()?;
            let muted = v.GetMute().ok()?.as_bool();
            Some(Volume { level: (level * 100.0).round() as u8, muted })
        }
    }

    pub fn set_volume(level: Option<u8>, muted: Option<bool>) -> Result<(), String> {
        com();
        let v = endpoint().ok_or("No hay salida de audio")?;
        unsafe {
            if let Some(l) = level {
                v.SetMasterVolumeLevelScalar(l.min(100) as f32 / 100.0, std::ptr::null()).map_err(|e| e.to_string())?;
            }
            if let Some(m) = muted {
                v.SetMute(m, std::ptr::null()).map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }

    fn bt_connected() -> Option<BtConnected> {
        let connected: Vec<_> = crate::quick::paired_devices().into_iter().filter(|d| d.connected).collect();
        let best = connected.iter().find(|d| d.kind == "audio").or(connected.first())?;
        Some(BtConnected { name: best.name.clone(), kind: best.kind, count: connected.len() })
    }

    /// Some Wi-Fi interface is associating, authenticating or discovering.
    fn wifi_connecting() -> bool {
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::NetworkManagement::WiFi::{
            WLAN_INTERFACE_INFO_LIST, WlanCloseHandle, WlanEnumInterfaces, WlanFreeMemory, WlanOpenHandle,
            wlan_interface_state_associating, wlan_interface_state_authenticating, wlan_interface_state_discovering,
        };
        unsafe {
            let mut version = 0u32;
            let mut h = HANDLE::default();
            if WlanOpenHandle(2, None, &mut version, &mut h) != 0 {
                return false;
            }
            let mut busy = false;
            let mut list: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
            if WlanEnumInterfaces(h, None, &mut list) == 0 && !list.is_null() {
                let l = &*list;
                let infos = std::slice::from_raw_parts(l.InterfaceInfo.as_ptr(), l.dwNumberOfItems as usize);
                busy = infos.iter().any(|i| {
                    [wlan_interface_state_associating, wlan_interface_state_authenticating, wlan_interface_state_discovering].contains(&i.isState)
                });
                WlanFreeMemory(list as *const _);
            }
            WlanCloseHandle(h, None);
            busy
        }
    }

    /// Connected Wi-Fi network (name, signal 0–100), if any.
    fn wifi() -> Option<(String, u8)> {
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::NetworkManagement::WiFi::{
            WLAN_CONNECTION_ATTRIBUTES, WLAN_INTERFACE_INFO_LIST, WlanCloseHandle, WlanEnumInterfaces, WlanFreeMemory,
            WlanOpenHandle, WlanQueryInterface, wlan_interface_state_connected, wlan_intf_opcode_current_connection,
        };
        unsafe {
            let mut version = 0u32;
            let mut h = HANDLE::default();
            if WlanOpenHandle(2, None, &mut version, &mut h) != 0 {
                return None;
            }
            let mut found = None;
            let mut list: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
            if WlanEnumInterfaces(h, None, &mut list) == 0 && !list.is_null() {
                let l = &*list;
                let infos = std::slice::from_raw_parts(l.InterfaceInfo.as_ptr(), l.dwNumberOfItems as usize);
                for i in infos.iter().filter(|i| i.isState == wlan_interface_state_connected) {
                    let mut size = 0u32;
                    let mut data: *mut std::ffi::c_void = std::ptr::null_mut();
                    let r = WlanQueryInterface(h, &i.InterfaceGuid, wlan_intf_opcode_current_connection, None, &mut size, &mut data, None);
                    if r == 0 && !data.is_null() {
                        let a = &*(data as *const WLAN_CONNECTION_ATTRIBUTES);
                        let ssid = &a.wlanAssociationAttributes.dot11Ssid;
                        let name = String::from_utf8_lossy(&ssid.ucSSID[..(ssid.uSSIDLength as usize).min(32)]).to_string();
                        found = Some((name, a.wlanAssociationAttributes.wlanSignalQuality.min(100) as u8));
                        WlanFreeMemory(data);
                        break;
                    }
                }
                WlanFreeMemory(list as *const _);
            }
            WlanCloseHandle(h, None);
            found
        }
    }

    /// A wired adapter that is up and has a gateway: its link speed in Mbps.
    fn ethernet() -> Option<u32> {
        use windows::Win32::NetworkManagement::IpHelper::{GAA_FLAG_INCLUDE_GATEWAYS, GetAdaptersAddresses, IP_ADAPTER_ADDRESSES_LH};
        use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
        use windows::Win32::Networking::WinSock::AF_UNSPEC;
        const IF_TYPE_ETHERNET_CSMACD: u32 = 6;
        unsafe {
            let mut size = 16 * 1024u32;
            let mut buf = vec![0u8; size as usize];
            let mut r = GetAdaptersAddresses(AF_UNSPEC.0 as u32, GAA_FLAG_INCLUDE_GATEWAYS, None, Some(buf.as_mut_ptr() as *mut _), &mut size);
            if r == 111 {
                // ERROR_BUFFER_OVERFLOW: retry with the size it asked for
                buf = vec![0u8; size as usize];
                r = GetAdaptersAddresses(AF_UNSPEC.0 as u32, GAA_FLAG_INCLUDE_GATEWAYS, None, Some(buf.as_mut_ptr() as *mut _), &mut size);
            }
            if r != 0 {
                return None;
            }
            let mut a = buf.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
            while !a.is_null() {
                let ad = &*a;
                if ad.IfType == IF_TYPE_ETHERNET_CSMACD && ad.OperStatus == IfOperStatusUp && !ad.FirstGatewayAddress.is_null() {
                    return Some((ad.TransmitLinkSpeed / 1_000_000).min(u32::MAX as u64) as u32);
                }
                a = ad.Next;
            }
            None
        }
    }

    fn network() -> Network {
        if let Some((name, signal)) = wifi() {
            return Network { kind: "wifi", name: Some(name), signal: Some(signal), ..Default::default() };
        }
        if let Some(mbps) = ethernet() {
            return Network { kind: "ethernet", link_mbps: Some(mbps), ..Default::default() };
        }
        Network { kind: "none", connecting: wifi_connecting(), ..Default::default() }
    }

    pub fn net_counters() -> NetCounters {
        use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
        use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
        const IF_TYPE_SOFTWARE_LOOPBACK: u32 = 24;
        let mut out = NetCounters::default();
        unsafe {
            let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
            if GetIfTable2(&mut table).is_err() || table.is_null() {
                return out;
            }
            let t = &*table;
            for row in std::slice::from_raw_parts(t.Table.as_ptr(), t.NumEntries as usize) {
                // Physical adapters only: the virtual ones (filters, VPN, Hyper-V) would count the same bytes again.
                let hardware = row.InterfaceAndOperStatusFlags._bitfield & 1 != 0;
                if hardware && row.Type != IF_TYPE_SOFTWARE_LOOPBACK && row.OperStatus == IfOperStatusUp {
                    out.rx += row.InOctets;
                    out.tx += row.OutOctets;
                }
            }
            FreeMibTable(table as *const _);
        }
        out
    }

    fn bluetooth() -> Option<bool> {
        use windows::Devices::Radios::{Radio, RadioKind, RadioState};
        let radios = Radio::GetRadiosAsync().ok()?.join().ok()?;
        for r in radios {
            if r.Kind().ok()? == RadioKind::Bluetooth {
                return Some(r.State().ok()? == RadioState::On);
            }
        }
        None
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;
    pub fn status() -> Status {
        Status::default()
    }
    pub fn net_counters() -> NetCounters {
        NetCounters::default()
    }
    pub fn set_volume(_: Option<u8>, _: Option<bool>) -> Result<(), String> {
        Err("Solo disponible en Windows".into())
    }
}

#[cfg(all(test, windows))]
mod tests {
    /// Manual check on this machine: `cargo test reads_status -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn reads_status() {
        let t = std::time::Instant::now();
        let s = super::imp::status();
        println!("estado ({:?}): {}", t.elapsed(), serde_json::to_string(&s).unwrap());
    }

    /// Manual check on this machine: `cargo test reads_net_counters -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn reads_net_counters() {
        let a = super::imp::net_counters();
        std::thread::sleep(std::time::Duration::from_secs(1));
        let b = super::imp::net_counters();
        println!("red: rx {} tx {} · {} B/s ↓ {} B/s ↑", b.rx, b.tx, b.rx - a.rx, b.tx - a.tx);
    }
}
