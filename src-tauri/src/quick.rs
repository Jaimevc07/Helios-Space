//! Quick settings behind the top bar cards: Wi-Fi networks, radios (Wi-Fi / Bluetooth on-off), paired Bluetooth
//! devices and the audio output name.

use serde::Serialize;

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct WifiNetwork {
    ssid: String,
    /// 0–100
    signal: u8,
    secured: bool,
    connected: bool,
    /// A saved profile exists: Helios can connect without asking for a password.
    known: bool,
    /// "open" | "personal" (password) | "enterprise" (user + password, only from Settings) | "other".
    security: &'static str,
    /// Saved networks: connects by itself when in range.
    auto: Option<bool>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BtDevice {
    pub name: String,
    pub connected: bool,
    /// "audio" | "input" | "phone" | "computer" | "other"
    pub kind: &'static str,
    /// Bluetooth address (hex), to forget it.
    address: String,
    /// An audio device Helios can connect / disconnect (see audio.rs).
    audio: bool,
    /// Battery level it reports, while connected.
    battery: Option<u8>,
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Radios {
    /// None when there is no such radio.
    wifi: Option<bool>,
    bluetooth: Option<bool>,
}

#[tauri::command]
pub async fn wifi_networks() -> Vec<WifiNetwork> {
    tauri::async_runtime::spawn_blocking(imp::wifi_networks).await.unwrap_or_default()
}

#[tauri::command]
pub async fn wifi_connect(ssid: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || imp::wifi_connect(&ssid)).await.map_err(|e| e.to_string())?
}

/// Join a network that has no saved profile yet: Helios writes the profile (with `password` for secured networks)
/// and waits until Windows is connected. `hidden`: a network that doesn't broadcast its name.
#[tauri::command]
pub async fn wifi_join(ssid: String, password: Option<String>, hidden: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || imp::wifi_join(&ssid, password.as_deref(), hidden)).await.map_err(|e| e.to_string())?
}

/// Forget a saved network (delete its profile).
#[tauri::command]
pub async fn wifi_forget(ssid: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || imp::wifi_forget(&ssid)).await.map_err(|e| e.to_string())?
}

/// Connect automatically to a saved network when in range (or not).
#[tauri::command]
pub async fn wifi_set_auto(ssid: String, on: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || imp::wifi_set_auto(&ssid, on)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn wifi_disconnect() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(imp::wifi_disconnect).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn radios() -> Radios {
    tauri::async_runtime::spawn_blocking(imp::radios).await.unwrap_or_default()
}

/// Turn the Wi-Fi or Bluetooth radio on/off. `kind`: "wifi" | "bluetooth".
#[tauri::command]
pub async fn set_radio(kind: String, on: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || imp::set_radio(&kind, on)).await.map_err(|e| e.to_string())?
}

/// Paired devices, with what the card needs: which audio ones Helios can connect, and battery levels.
#[tauri::command]
pub async fn bluetooth_devices() -> Vec<BtDevice> {
    tauri::async_runtime::spawn_blocking(|| {
        let mut list = imp::bluetooth_devices();
        let audio = crate::audio::bt_audio_names();
        let levels = crate::batteries::levels();
        for d in &mut list {
            d.audio = audio.iter().any(|a| a == &d.name || a.starts_with(&d.name) || d.name.starts_with(a.as_str()));
            d.battery = d.connected.then(|| levels.iter().find(|(n, _)| *n == d.name).map(|(_, p)| *p)).flatten();
        }
        list
    })
    .await
    .unwrap_or_default()
}

/// The paired devices, as Windows' Bluetooth API lists them (no audio / battery details: cheap, for the top bar).
pub fn paired_devices() -> Vec<BtDevice> {
    imp::bluetooth_devices()
}

/// Name of the default audio output ("Altavoces (Realtek…)").
#[tauri::command]
pub async fn audio_device() -> Option<String> {
    tauri::async_runtime::spawn_blocking(imp::audio_device).await.ok().flatten()
}

/// Profile security for a network's default auth / cipher algorithms (DOT11_AUTH_ALGORITHM / DOT11_CIPHER_ALGORITHM):
/// (authentication, encryption) as WLAN profile XML spells them, or why Helios can't join it.
fn profile_security(auth: i32, cipher: i32) -> Result<(&'static str, &'static str), &'static str> {
    const TKIP: i32 = 2;
    match auth {
        1 if cipher == 0 => Ok(("open", "none")),
        4 => Ok(("WPAPSK", if cipher == TKIP { "TKIP" } else { "AES" })),
        7 => Ok(("WPA2PSK", if cipher == TKIP { "TKIP" } else { "AES" })),
        9 => Ok(("WPA3SAE", "AES")),
        10 => Ok(("OWE", "AES")),
        3 | 6 | 8 | 11 => Err("Es una red empresarial (usuario y contraseña): conéctate desde Configuración"),
        _ => Err("Helios no sabe conectarse a este tipo de red: usa Configuración"),
    }
}

fn security_kind(auth: i32, cipher: i32) -> &'static str {
    match profile_security(auth, cipher) {
        Ok(("open", _)) | Ok(("OWE", _)) => "open",
        Ok(_) => "personal",
        Err(_) if matches!(auth, 3 | 6 | 8 | 11) => "enterprise",
        Err(_) => "other",
    }
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;")
}

/// A WLAN profile (Windows' XML format) for `ssid`, connecting automatically.
fn profile_xml(ssid: &str, auth: &str, encryption: &str, key: Option<&str>, hidden: bool) -> String {
    let hex: String = ssid.bytes().map(|b| format!("{b:02X}")).collect();
    let name = xml_escape(ssid);
    let shared_key = match key {
        Some(k) if auth != "open" && auth != "OWE" => format!(
            "<sharedKey><keyType>passPhrase</keyType><protected>false</protected><keyMaterial>{}</keyMaterial></sharedKey>",
            xml_escape(k)
        ),
        _ => String::new(),
    };
    format!(
        r#"<?xml version="1.0"?><WLANProfile xmlns="http://www.microsoft.com/networking/WLAN/profile/v1"><name>{name}</name><SSIDConfig><SSID><hex>{hex}</hex><name>{name}</name></SSID><nonBroadcast>{hidden}</nonBroadcast></SSIDConfig><connectionType>ESS</connectionType><connectionMode>auto</connectionMode><MSM><security><authEncryption><authentication>{auth}</authentication><encryption>{encryption}</encryption><useOneX>false</useOneX></authEncryption>{shared_key}</security></MSM></WLANProfile>"#
    )
}

#[cfg(windows)]
mod imp {
    use super::*;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::NetworkManagement::WiFi::{
        WLAN_AVAILABLE_NETWORK_LIST, WLAN_CONNECTION_ATTRIBUTES, WLAN_CONNECTION_PARAMETERS, WLAN_INTERFACE_INFO_LIST,
        WlanCloseHandle, WlanConnect, WlanDeleteProfile, WlanDisconnect, WlanEnumInterfaces, WlanFreeMemory,
        WlanGetAvailableNetworkList, WlanGetProfile, WlanOpenHandle, WlanQueryInterface, WlanScan, WlanSetProfile,
        dot11_BSS_type_any, wlan_connection_mode_profile, wlan_interface_state_associating,
        wlan_interface_state_authenticating, wlan_interface_state_connected, wlan_interface_state_disconnected,
        wlan_intf_opcode_current_connection, wlan_intf_opcode_interface_state,
    };
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
    use windows::core::{GUID, PCWSTR, PWSTR};

    fn com() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
    }

    /// Run `f` with an open WLAN handle and the GUID of the first wireless interface.
    fn with_wlan<T>(f: impl FnOnce(HANDLE, GUID) -> T) -> Option<T> {
        unsafe {
            let mut version = 0u32;
            let mut h = HANDLE::default();
            if WlanOpenHandle(2, None, &mut version, &mut h) != 0 {
                return None;
            }
            let mut list: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
            let mut out = None;
            if WlanEnumInterfaces(h, None, &mut list) == 0 && !list.is_null() {
                let l = &*list;
                if l.dwNumberOfItems > 0 {
                    let guid = l.InterfaceInfo[0].InterfaceGuid;
                    out = Some(f(h, guid));
                }
                WlanFreeMemory(list as *const _);
            }
            WlanCloseHandle(h, None);
            out
        }
    }

    const CONNECTED: u32 = 0x1; // WLAN_AVAILABLE_NETWORK_CONNECTED
    const HAS_PROFILE: u32 = 0x2; // WLAN_AVAILABLE_NETWORK_HAS_PROFILE

    fn utf16(buf: &[u16]) -> String {
        let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..n])
    }

    /// A visible network: what the card shows, its saved profile's name (empty if none) and its default auth /
    /// cipher algorithms (to write a profile).
    struct Seen {
        net: WifiNetwork,
        profile: String,
        auth: i32,
        cipher: i32,
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// A saved profile's XML.
    fn profile_of(h: HANDLE, guid: GUID, name: &str) -> Option<String> {
        let w = wide(name);
        let mut xml = PWSTR::null();
        unsafe {
            if WlanGetProfile(h, &guid, PCWSTR(w.as_ptr()), None, &mut xml, None, None) != 0 || xml.is_null() {
                return None;
            }
            let s = xml.to_string().ok();
            WlanFreeMemory(xml.0 as *const _);
            s
        }
    }

    /// One per SSID (the strongest / connected one), connected first then by signal.
    fn scan(h: HANDLE, guid: GUID) -> Vec<Seen> {
        let mut out: Vec<Seen> = Vec::new();
        unsafe {
            let _ = WlanScan(h, &guid, None, None, None); // fresh results next time; the list below is the cached one
            let mut list: *mut WLAN_AVAILABLE_NETWORK_LIST = std::ptr::null_mut();
            if WlanGetAvailableNetworkList(h, &guid, 0, None, &mut list) != 0 || list.is_null() {
                return out;
            }
            let l = &*list;
            let nets = std::slice::from_raw_parts(l.Network.as_ptr(), l.dwNumberOfItems as usize);
            for n in nets {
                let ssid = String::from_utf8_lossy(&n.dot11Ssid.ucSSID[..(n.dot11Ssid.uSSIDLength as usize).min(32)]).to_string();
                if ssid.is_empty() {
                    continue; // hidden network
                }
                let (auth, cipher) = (n.dot11DefaultAuthAlgorithm.0, n.dot11DefaultCipherAlgorithm.0);
                let net = WifiNetwork {
                    ssid: ssid.clone(),
                    signal: n.wlanSignalQuality.min(100) as u8,
                    secured: n.bSecurityEnabled.as_bool(),
                    connected: n.dwFlags & CONNECTED != 0,
                    known: n.dwFlags & HAS_PROFILE != 0,
                    security: security_kind(auth, cipher),
                    auto: None,
                };
                let profile = utf16(&n.strProfileName);
                match out.iter_mut().find(|o| o.net.ssid == ssid) {
                    Some(o) => {
                        let better = net.connected || (!o.net.connected && net.signal > o.net.signal);
                        let known = o.net.known || net.known;
                        if better {
                            o.net = WifiNetwork { known, ..net };
                        } else {
                            o.net.known = known;
                        }
                        if o.profile.is_empty() {
                            o.profile = profile;
                        }
                    }
                    None => out.push(Seen { net, profile, auth, cipher }),
                }
            }
            WlanFreeMemory(list as *const _);
        }
        for o in out.iter_mut().filter(|o| !o.profile.is_empty()) {
            o.net.auto = profile_of(h, guid, &o.profile).map(|x| !x.contains("<connectionMode>manual</connectionMode>"));
        }
        out.sort_by(|a, b| b.net.connected.cmp(&a.net.connected).then(b.net.signal.cmp(&a.net.signal)));
        out
    }

    pub fn wifi_networks() -> Vec<WifiNetwork> {
        with_wlan(|h, g| scan(h, g).into_iter().map(|s| s.net).collect()).unwrap_or_default()
    }

    pub fn wifi_connect(ssid: &str) -> Result<(), String> {
        with_wlan(|h, g| {
            let nets = scan(h, g);
            let Some(seen) = nets.iter().find(|s| s.net.ssid == ssid && !s.profile.is_empty()) else {
                return Err("NEEDS_PASSWORD".to_string());
            };
            connect_profile(h, g, &seen.profile)
        })
        .unwrap_or_else(|| Err("No hay adaptador Wi-Fi".into()))
    }

    fn connect_profile(h: HANDLE, g: GUID, profile: &str) -> Result<(), String> {
        let w = wide(profile);
        let params = WLAN_CONNECTION_PARAMETERS {
            wlanConnectionMode: wlan_connection_mode_profile,
            strProfile: PCWSTR(w.as_ptr()),
            dot11BssType: dot11_BSS_type_any,
            ..Default::default()
        };
        let r = unsafe { WlanConnect(h, &g, &params, None) };
        if r == 0 { Ok(()) } else { Err(format!("No se pudo conectar (error {r})")) }
    }

    fn interface_state(h: HANDLE, g: GUID) -> Option<i32> {
        unsafe {
            let (mut size, mut data) = (0u32, std::ptr::null_mut());
            if WlanQueryInterface(h, &g, wlan_intf_opcode_interface_state, None, &mut size, &mut data, None) != 0 || data.is_null() {
                return None;
            }
            let state = *(data as *const i32);
            WlanFreeMemory(data);
            Some(state)
        }
    }

    fn connected_ssid(h: HANDLE, g: GUID) -> Option<String> {
        unsafe {
            let (mut size, mut data) = (0u32, std::ptr::null_mut());
            if WlanQueryInterface(h, &g, wlan_intf_opcode_current_connection, None, &mut size, &mut data, None) != 0 || data.is_null() {
                return None;
            }
            let a = &*(data as *const WLAN_CONNECTION_ATTRIBUTES);
            let ssid = &a.wlanAssociationAttributes.dot11Ssid;
            let name = (a.isState == wlan_interface_state_connected)
                .then(|| String::from_utf8_lossy(&ssid.ucSSID[..(ssid.uSSIDLength as usize).min(32)]).to_string());
            WlanFreeMemory(data);
            name
        }
    }

    /// Wait (up to 20 s) until Windows is connected to `ssid`. Fails early when it tried and gave up — usually a
    /// wrong password.
    fn wait_connected(h: HANDLE, g: GUID, ssid: &str) -> Result<(), String> {
        let mut tried = false;
        for _ in 0..40 {
            std::thread::sleep(std::time::Duration::from_millis(500));
            if connected_ssid(h, g).as_deref() == Some(ssid) {
                return Ok(());
            }
            match interface_state(h, g) {
                Some(s) if s == wlan_interface_state_associating.0 || s == wlan_interface_state_authenticating.0 => tried = true,
                Some(s) if s == wlan_interface_state_disconnected.0 && tried => break,
                _ => {}
            }
        }
        Err("No se pudo conectar. Revisa la contraseña.".into())
    }

    pub fn wifi_join(ssid: &str, password: Option<&str>, hidden: bool) -> Result<(), String> {
        with_wlan(|h, g| {
            let (auth, enc) = if hidden {
                // Not in the scan: guess from the password (WPA2 personal is by far the most common).
                if password.is_some_and(|p| !p.is_empty()) { ("WPA2PSK", "AES") } else { ("open", "none") }
            } else {
                let nets = scan(h, g);
                let seen = nets.iter().find(|s| s.net.ssid == ssid).ok_or("La red ya no está a la vista")?;
                profile_security(seen.auth, seen.cipher)?
            };
            if auth != "open" && auth != "OWE" && password.is_none_or(|p| p.len() < 8) {
                return Err("La contraseña debe tener al menos 8 caracteres".into());
            }
            let xml = wide(&profile_xml(ssid, auth, enc, password, hidden));
            let mut reason = 0u32;
            let r = unsafe { WlanSetProfile(h, &g, 0, PCWSTR(xml.as_ptr()), PCWSTR::null(), true, None, &mut reason) };
            if r != 0 {
                return Err(format!("Windows no aceptó la red (error {r}, motivo {reason})"));
            }
            let result = connect_profile(h, g, ssid).and_then(|_| wait_connected(h, g, ssid));
            if result.is_err() {
                // Don't leave a profile with a wrong password behind.
                let w = wide(ssid);
                unsafe { WlanDeleteProfile(h, &g, PCWSTR(w.as_ptr()), None) };
            }
            result
        })
        .unwrap_or_else(|| Err("No hay adaptador Wi-Fi".into()))
    }

    fn saved_profile(h: HANDLE, g: GUID, ssid: &str) -> String {
        scan(h, g).into_iter().find(|s| s.net.ssid == ssid && !s.profile.is_empty()).map(|s| s.profile).unwrap_or_else(|| ssid.to_string())
    }

    pub fn wifi_forget(ssid: &str) -> Result<(), String> {
        with_wlan(|h, g| {
            let w = wide(&saved_profile(h, g, ssid));
            let r = unsafe { WlanDeleteProfile(h, &g, PCWSTR(w.as_ptr()), None) };
            if r == 0 { Ok(()) } else { Err(format!("No se pudo olvidar la red (error {r})")) }
        })
        .unwrap_or_else(|| Err("No hay adaptador Wi-Fi".into()))
    }

    pub fn wifi_set_auto(ssid: &str, on: bool) -> Result<(), String> {
        with_wlan(|h, g| {
            let name = saved_profile(h, g, ssid);
            let xml = profile_of(h, g, &name).ok_or("La red no está guardada")?;
            let (from, to) = if on { ("<connectionMode>manual</connectionMode>", "<connectionMode>auto</connectionMode>") } else { ("<connectionMode>auto</connectionMode>", "<connectionMode>manual</connectionMode>") };
            if !xml.contains(from) {
                return Ok(());
            }
            // Windows hands the key back encrypted (<protected>true</protected>); writing it back as-is keeps it.
            let w = wide(&xml.replace(from, to));
            let mut reason = 0u32;
            let r = unsafe { WlanSetProfile(h, &g, 0, PCWSTR(w.as_ptr()), PCWSTR::null(), true, None, &mut reason) };
            if r == 0 { Ok(()) } else { Err(format!("No se pudo cambiar (error {r}, motivo {reason})")) }
        })
        .unwrap_or_else(|| Err("No hay adaptador Wi-Fi".into()))
    }

    pub fn wifi_disconnect() -> Result<(), String> {
        with_wlan(|h, g| {
            let r = unsafe { WlanDisconnect(h, &g, None) };
            if r == 0 { Ok(()) } else { Err(format!("No se pudo desconectar (error {r})")) }
        })
        .unwrap_or_else(|| Err("No hay adaptador Wi-Fi".into()))
    }

    fn radio_list() -> Option<Vec<windows::Devices::Radios::Radio>> {
        use windows::Devices::Radios::Radio;
        com();
        let list = Radio::GetRadiosAsync().ok()?.join().ok()?;
        Some(list.into_iter().collect())
    }

    pub fn radios() -> Radios {
        use windows::Devices::Radios::{RadioKind, RadioState};
        let mut out = Radios::default();
        for r in radio_list().unwrap_or_default() {
            let on = r.State().map(|s| s == RadioState::On).ok();
            match r.Kind() {
                Ok(RadioKind::WiFi) if out.wifi.is_none() => out.wifi = on,
                Ok(RadioKind::Bluetooth) if out.bluetooth.is_none() => out.bluetooth = on,
                _ => {}
            }
        }
        out
    }

    pub fn set_radio(kind: &str, on: bool) -> Result<(), String> {
        use windows::Devices::Radios::{Radio, RadioAccessStatus, RadioKind, RadioState};
        com();
        let want = if kind == "wifi" { RadioKind::WiFi } else { RadioKind::Bluetooth };
        let access = Radio::RequestAccessAsync().and_then(|a| a.join()).map_err(|e| e.to_string())?;
        if access != RadioAccessStatus::Allowed {
            return Err("Windows no permite a Helios cambiar las radios (Configuración › Privacidad › Radios)".into());
        }
        let radio = radio_list()
            .unwrap_or_default()
            .into_iter()
            .find(|r| r.Kind().is_ok_and(|k| k == want))
            .ok_or("No se encontró la radio")?;
        let state = if on { RadioState::On } else { RadioState::Off };
        let r = radio.SetStateAsync(state).and_then(|a| a.join()).map_err(|e| e.to_string())?;
        if r == RadioAccessStatus::Allowed { Ok(()) } else { Err("Windows rechazó el cambio".into()) }
    }

    pub fn bluetooth_devices() -> Vec<BtDevice> {
        use windows::Win32::Devices::Bluetooth::{
            BLUETOOTH_DEVICE_INFO, BLUETOOTH_DEVICE_SEARCH_PARAMS, BluetoothFindDeviceClose, BluetoothFindFirstDevice,
            BluetoothFindNextDevice,
        };
        let mut out = Vec::new();
        unsafe {
            let params = BLUETOOTH_DEVICE_SEARCH_PARAMS {
                dwSize: std::mem::size_of::<BLUETOOTH_DEVICE_SEARCH_PARAMS>() as u32,
                fReturnAuthenticated: true.into(),
                fReturnRemembered: true.into(),
                fReturnConnected: true.into(),
                fReturnUnknown: false.into(),
                fIssueInquiry: false.into(),
                cTimeoutMultiplier: 0,
                hRadio: HANDLE::default(),
            };
            let mut info = BLUETOOTH_DEVICE_INFO { dwSize: std::mem::size_of::<BLUETOOTH_DEVICE_INFO>() as u32, ..Default::default() };
            let Ok(find) = BluetoothFindFirstDevice(&params, &mut info) else { return out };
            loop {
                let major = (info.ulClassofDevice >> 8) & 0x1F;
                let kind = match major {
                    0x04 => "audio",
                    0x05 => "input",
                    0x02 => "phone",
                    0x01 => "computer",
                    _ => "other",
                };
                let name = utf16(&info.szName);
                if !name.is_empty() && !out.iter().any(|d: &BtDevice| d.name == name) {
                    let address = format!("{:012X}", info.Address.Anonymous.ullLong);
                    out.push(BtDevice { name, connected: info.fConnected.as_bool(), kind, address, audio: false, battery: None });
                }
                info = BLUETOOTH_DEVICE_INFO { dwSize: std::mem::size_of::<BLUETOOTH_DEVICE_INFO>() as u32, ..Default::default() };
                if BluetoothFindNextDevice(find, &mut info).is_err() {
                    break;
                }
            }
            let _ = BluetoothFindDeviceClose(find);
        }
        out.sort_by(|a, b| b.connected.cmp(&a.connected).then(a.name.cmp(&b.name)));
        out
    }

    pub fn audio_device() -> Option<String> {
        use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
        use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, eMultimedia, eRender};
        use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, STGM_READ};
        com();
        unsafe {
            let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
            let dev = e.GetDefaultAudioEndpoint(eRender, eMultimedia).ok()?;
            let store = dev.OpenPropertyStore(STGM_READ).ok()?;
            let v = store.GetValue(&PKEY_Device_FriendlyName).ok()?;
            Some(v.to_string())
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;
    pub fn wifi_networks() -> Vec<WifiNetwork> {
        Vec::new()
    }
    pub fn wifi_connect(_: &str) -> Result<(), String> {
        Err("Solo Windows".into())
    }
    pub fn wifi_join(_: &str, _: Option<&str>, _: bool) -> Result<(), String> {
        Err("Solo disponible en Windows".into())
    }
    pub fn wifi_forget(_: &str) -> Result<(), String> {
        Err("Solo disponible en Windows".into())
    }
    pub fn wifi_set_auto(_: &str, _: bool) -> Result<(), String> {
        Err("Solo disponible en Windows".into())
    }
    pub fn wifi_disconnect() -> Result<(), String> {
        Err("Solo Windows".into())
    }
    pub fn radios() -> Radios {
        Radios::default()
    }
    pub fn set_radio(_: &str, _: bool) -> Result<(), String> {
        Err("Solo Windows".into())
    }
    pub fn bluetooth_devices() -> Vec<BtDevice> {
        Vec::new()
    }
    pub fn audio_device() -> Option<String> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seguridad_segun_el_algoritmo() {
        assert_eq!(profile_security(7, 4), Ok(("WPA2PSK", "AES")));
        assert_eq!(profile_security(4, 2), Ok(("WPAPSK", "TKIP")));
        assert_eq!(profile_security(9, 4), Ok(("WPA3SAE", "AES")));
        assert_eq!(profile_security(1, 0), Ok(("open", "none")));
        assert!(profile_security(6, 4).is_err()); // enterprise
        assert_eq!(security_kind(6, 4), "enterprise");
        assert_eq!(security_kind(7, 4), "personal");
        assert_eq!(security_kind(1, 0), "open");
    }

    #[test]
    fn perfil_con_clave_y_caracteres_especiales() {
        let x = profile_xml("Café & <Casa>", "WPA2PSK", "AES", Some("a\"b'c<d>&"), false);
        assert!(x.contains("<name>Café &amp; &lt;Casa&gt;</name>"));
        assert!(x.contains("<hex>436166C3A92026203C436173613E</hex>"));
        assert!(x.contains("<keyMaterial>a&quot;b&apos;c&lt;d&gt;&amp;</keyMaterial>"));
        assert!(x.contains("<nonBroadcast>false</nonBroadcast>"));
        assert!(x.contains("<authentication>WPA2PSK</authentication><encryption>AES</encryption>"));
    }

    #[test]
    fn perfil_abierto_sin_clave() {
        let x = profile_xml("Libre", "open", "none", Some("ignorada"), true);
        assert!(!x.contains("sharedKey"));
        assert!(x.contains("<nonBroadcast>true</nonBroadcast>"));
    }
}
