//! Audio outputs for the sound card (list them, make one the default) and connecting / disconnecting Bluetooth
//! audio devices from the Bluetooth card — what Windows' own "Connect" / "Disconnect" buttons do.
//!
//! - Default output: IPolicyConfig, the (undocumented but long-stable) COM interface Settings uses.
//! - Bluetooth audio: each Bluetooth audio endpoint is backed by a kernel streaming filter of the Bluetooth audio
//!   driver; asking that filter for KSPROPERTY_ONESHOT_RECONNECT / DISCONNECT connects or drops the device.

use serde::Serialize;

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct AudioOutput {
    id: String,
    /// What it is: "Altavoces", "Auriculares"…
    name: String,
    /// Which device: "Realtek(R) Audio", "AirPods de Ana"…
    device: String,
    default: bool,
    bluetooth: bool,
}

#[tauri::command]
pub async fn audio_outputs() -> Vec<AudioOutput> {
    tauri::async_runtime::spawn_blocking(imp::outputs).await.unwrap_or_default()
}

#[tauri::command]
pub async fn set_audio_output(id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || imp::set_default(&id)).await.map_err(|e| e.to_string())?
}

/// Connect (`connect`) or disconnect the Bluetooth audio device called `name`.
#[tauri::command]
pub async fn bt_audio_connect(name: String, connect: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || imp::bt_audio(&name, connect)).await.map_err(|e| e.to_string())?
}

/// Names of the Bluetooth audio drivers' filters, to tell which paired devices Helios can connect.
pub fn bt_audio_names() -> Vec<String> {
    imp::bt_audio_filters().into_iter().map(|(name, _)| name).collect()
}

#[cfg(windows)]
#[allow(non_snake_case)] // IPolicyConfig keeps its COM method names
mod imp {
    use super::*;
    use windows::Win32::Devices::FunctionDiscovery::{PKEY_Device_DeviceDesc, PKEY_Device_FriendlyName, PKEY_DeviceInterface_FriendlyName};
    use windows::Win32::Foundation::PROPERTYKEY;
    use windows::Win32::Media::Audio::{
        DEVICE_STATE, DEVICE_STATE_ACTIVE, DEVICE_STATEMASK_ALL, ERole, IDeviceTopology, IMMDevice, IMMDeviceEnumerator, IPart,
        MMDeviceEnumerator, eAll, eCommunications, eConsole, eMultimedia, eRender,
    };
    use windows::Win32::Media::KernelStreaming::{IKsControl, KSIDENTIFIER, KSIDENTIFIER_0, KSIDENTIFIER_0_0, KSPROPERTY_TYPE_GET};
    use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, STGM_READ};
    use windows::core::{GUID, HRESULT, IUnknown, IUnknown_Vtbl, Interface, PCWSTR, interface};

    fn com() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
    }

    fn enumerator() -> Option<IMMDeviceEnumerator> {
        com();
        unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok() }
    }

    fn text(dev: &IMMDevice, key: &PROPERTYKEY) -> String {
        unsafe { dev.OpenPropertyStore(STGM_READ).and_then(|s| s.GetValue(key)).map(|v| v.to_string()).unwrap_or_default() }
    }

    fn id_of(dev: &IMMDevice) -> Option<String> {
        unsafe {
            let p = dev.GetId().ok()?;
            let s = p.to_string().ok();
            CoTaskMemFree(Some(p.0 as *const _));
            s
        }
    }

    /// The kernel streaming filter behind `endpoint`, when it belongs to the Bluetooth audio driver.
    fn bt_filter(e: &IMMDeviceEnumerator, endpoint: &IMMDevice) -> Option<IMMDevice> {
        unsafe {
            let topo: IDeviceTopology = endpoint.Activate(CLSCTX_ALL, None).ok()?;
            let to = topo.GetConnector(0).ok()?.GetConnectedTo().ok()?;
            let part: IPart = to.cast().ok()?;
            let id_ptr = part.GetTopologyObject().ok()?.GetDeviceId().ok()?;
            let id = id_ptr.to_string().ok();
            let filter = e.GetDevice(PCWSTR(id_ptr.0)).ok();
            CoTaskMemFree(Some(id_ptr.0 as *const _));
            let id = id?.to_lowercase();
            (id.contains("bthenum") || id.contains("bthhfenum") || id.contains("bthle")).then_some(filter).flatten()
        }
    }

    /// (name, filter) of every Bluetooth audio filter, connected or not.
    pub fn bt_audio_filters() -> Vec<(String, IMMDevice)> {
        let Some(e) = enumerator() else { return Vec::new() };
        let mut out: Vec<(String, IMMDevice)> = Vec::new();
        unsafe {
            let Ok(list) = e.EnumAudioEndpoints(eAll, DEVICE_STATE(DEVICE_STATEMASK_ALL)) else { return out };
            for i in 0..list.GetCount().unwrap_or(0) {
                let Ok(ep) = list.Item(i) else { continue };
                let Some(filter) = bt_filter(&e, &ep) else { continue };
                // The endpoint's device name is the Bluetooth device's ("AirPods de Ana").
                let name = text(&ep, &PKEY_DeviceInterface_FriendlyName);
                if !name.is_empty() && !out.iter().any(|(n, _)| *n == name) {
                    out.push((name, filter));
                }
            }
        }
        out
    }

    /// The Bluetooth audio driver's one-shot connect / disconnect properties (KSPROPSETID_BtAudio).
    const KSPROPSETID_BTAUDIO: GUID = GUID::from_u128(0x7fa06c40_b8f6_4c7e_8556_e8c33a12e54d);
    const KSPROPERTY_ONESHOT_RECONNECT: u32 = 0;
    const KSPROPERTY_ONESHOT_DISCONNECT: u32 = 1;

    pub fn bt_audio(name: &str, connect: bool) -> Result<(), String> {
        let wanted = name.to_lowercase();
        let filters: Vec<IMMDevice> = bt_audio_filters()
            .into_iter()
            .filter(|(n, _)| {
                let n = n.to_lowercase();
                n == wanted || n.starts_with(&wanted) || wanted.starts_with(&n)
            })
            .map(|(_, f)| f)
            .collect();
        if filters.is_empty() {
            return Err("No es un dispositivo de audio que Helios pueda conectar".into());
        }
        let prop = KSIDENTIFIER {
            Anonymous: KSIDENTIFIER_0 {
                Anonymous: KSIDENTIFIER_0_0 {
                    Set: KSPROPSETID_BTAUDIO,
                    Id: if connect { KSPROPERTY_ONESHOT_RECONNECT } else { KSPROPERTY_ONESHOT_DISCONNECT },
                    Flags: KSPROPERTY_TYPE_GET,
                },
            },
        };
        let mut last = String::new();
        for f in filters {
            unsafe {
                let ks: IKsControl = match f.Activate(CLSCTX_ALL, None) {
                    Ok(k) => k,
                    Err(e) => {
                        last = e.message();
                        continue;
                    }
                };
                let mut returned = 0u32;
                match ks.KsProperty(&prop, std::mem::size_of::<KSIDENTIFIER>() as u32, std::ptr::null_mut(), 0, &mut returned) {
                    Ok(()) => return Ok(()),
                    Err(e) => last = e.message(),
                }
            }
        }
        Err(if connect { format!("No se pudo conectar. ¿Está encendido y cerca? ({last})") } else { format!("No se pudo desconectar ({last})") })
    }

    pub fn outputs() -> Vec<AudioOutput> {
        let Some(e) = enumerator() else { return Vec::new() };
        let mut out = Vec::new();
        unsafe {
            let default = e.GetDefaultAudioEndpoint(eRender, eMultimedia).ok().and_then(|d| id_of(&d));
            let Ok(list) = e.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) else { return out };
            for i in 0..list.GetCount().unwrap_or(0) {
                let Ok(ep) = list.Item(i) else { continue };
                let Some(id) = id_of(&ep) else { continue };
                let mut name = text(&ep, &PKEY_Device_DeviceDesc);
                if name.is_empty() {
                    name = text(&ep, &PKEY_Device_FriendlyName);
                }
                out.push(AudioOutput {
                    default: default.as_deref() == Some(id.as_str()),
                    bluetooth: bt_filter(&e, &ep).is_some(),
                    device: text(&ep, &PKEY_DeviceInterface_FriendlyName),
                    name,
                    id,
                });
            }
        }
        out
    }

    /// Settings' own interface for the default endpoint. Only SetDefaultEndpoint is called; the methods before it
    /// are there to keep the vtable layout.
    #[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
    unsafe trait IPolicyConfig: IUnknown {
        fn GetMixFormat(&self) -> HRESULT;
        fn GetDeviceFormat(&self) -> HRESULT;
        fn ResetDeviceFormat(&self) -> HRESULT;
        fn SetDeviceFormat(&self) -> HRESULT;
        fn GetProcessingPeriod(&self) -> HRESULT;
        fn SetProcessingPeriod(&self) -> HRESULT;
        fn GetShareMode(&self) -> HRESULT;
        fn SetShareMode(&self) -> HRESULT;
        fn GetPropertyValue(&self) -> HRESULT;
        fn SetPropertyValue(&self) -> HRESULT;
        fn SetDefaultEndpoint(&self, id: PCWSTR, role: ERole) -> HRESULT;
    }

    const CLSID_POLICY_CONFIG_CLIENT: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

    pub fn set_default(id: &str) -> Result<(), String> {
        com();
        let wide: Vec<u16> = id.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            let pc: IPolicyConfig = CoCreateInstance(&CLSID_POLICY_CONFIG_CLIENT, None, CLSCTX_ALL).map_err(|e| e.message())?;
            for role in [eConsole, eMultimedia, eCommunications] {
                pc.SetDefaultEndpoint(PCWSTR(wide.as_ptr()), role).ok().map_err(|e| e.message())?;
            }
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;
    pub fn bt_audio_filters() -> Vec<(String, ())> {
        Vec::new()
    }
    pub fn bt_audio(_: &str, _: bool) -> Result<(), String> {
        Err("Solo disponible en Windows".into())
    }
    pub fn outputs() -> Vec<AudioOutput> {
        Vec::new()
    }
    pub fn set_default(_: &str) -> Result<(), String> {
        Err("Solo disponible en Windows".into())
    }
}

#[cfg(all(test, windows))]
mod tests {
    /// Read-only check on this machine: `cargo test lists_audio -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn lists_audio() {
        for o in super::imp::outputs() {
            println!("salida: {} · {} default={} bt={}", o.name, o.device, o.default, o.bluetooth);
        }
        println!("audio bluetooth: {:?}", super::bt_audio_names());
    }
}
