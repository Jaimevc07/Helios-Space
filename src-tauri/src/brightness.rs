//! Screen brightness for the brightness widget, through WMI (root\WMI: WmiMonitorBrightness). That is what laptop
//! panels support; desktop monitors usually don't answer it (they'd need DDC/CI), so there the widget hides.

#[tauri::command]
pub async fn brightness() -> Option<u8> {
    tauri::async_runtime::spawn_blocking(imp::get).await.ok().flatten()
}

#[tauri::command]
pub async fn set_brightness(level: u8) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || imp::set(level.min(100))).await.map_err(|e| e.to_string())?
}

#[cfg(windows)]
mod imp {
    use crate::wmi::{first, prop};
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::System::Wmi::WBEM_GENERIC_FLAG_TYPE;
    use windows::core::{BSTR, w};

    fn services() -> windows::core::Result<windows::Win32::System::Wmi::IWbemServices> {
        crate::wmi::services(r"ROOT\WMI")
    }

    pub fn get() -> Option<u8> {
        let svc = services().ok()?;
        let obj = first(&svc, "SELECT CurrentBrightness FROM WmiMonitorBrightness WHERE Active=TRUE")?;
        let v = prop(&obj, w!("CurrentBrightness"))?;
        u32::try_from(&v).ok().map(|b| b.min(100) as u8)
    }

    pub fn set(level: u8) -> Result<(), String> {
        let e = |e: windows::core::Error| e.message();
        let svc = services().map_err(e)?;
        let target = first(&svc, "SELECT * FROM WmiMonitorBrightnessMethods WHERE Active=TRUE").ok_or("Esta pantalla no permite cambiar el brillo")?;
        let path = prop(&target, w!("__PATH")).and_then(|v| BSTR::try_from(&v).ok()).ok_or("Pantalla sin ruta WMI")?;
        unsafe {
            let mut class = None;
            svc.GetObject(&BSTR::from("WmiMonitorBrightnessMethods"), WBEM_GENERIC_FLAG_TYPE(0), None, Some(&mut class), None).map_err(e)?;
            let class = class.ok_or("Clase WMI no disponible")?;
            let mut sig = None;
            class.GetMethod(w!("WmiSetBrightness"), 0, &mut sig, std::ptr::null_mut()).map_err(e)?;
            let args = sig.ok_or("Método WMI no disponible")?.SpawnInstance(0).map_err(e)?;
            args.Put(w!("Timeout"), 0, &VARIANT::from(0i32), 0).map_err(e)?;
            args.Put(w!("Brightness"), 0, &VARIANT::from(level), 0).map_err(e)?;
            svc.ExecMethod(&path, &BSTR::from("WmiSetBrightness"), WBEM_GENERIC_FLAG_TYPE(0), None, &args, None, None).map_err(e)?;
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn get() -> Option<u8> {
        None
    }
    pub fn set(_: u8) -> Result<(), String> {
        Err("Solo disponible en Windows".into())
    }
}

#[cfg(all(test, windows))]
mod tests {
    /// Manual check on this machine: `cargo test reads_brightness -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn reads_brightness() {
        let t = std::time::Instant::now();
        println!("brillo: {:?} ({:?})", super::imp::get(), t.elapsed());
        if let Some(b) = super::imp::get() {
            println!("fijar al mismo valor: {:?}", super::imp::set(b)); // no visible change
        }
    }
}
