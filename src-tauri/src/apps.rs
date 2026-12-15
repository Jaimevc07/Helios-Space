//! Dock: apps pinned to the Windows taskbar, their real shell icons, and launching.

use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

#[derive(Serialize)]
pub struct DockApp {
    /// Stable id (the shortcut file name).
    id: String,
    name: String,
    /// What to hand to the shell to open it (and to get its icon): the .lnk path.
    target: String,
    /// Lower-case path of the program it starts, to match it with running windows.
    exe: Option<String>,
}

fn taskbar_pins_dir() -> Option<PathBuf> {
    dirs::data_dir().map(|d| {
        d.join("Microsoft")
            .join("Internet Explorer")
            .join("Quick Launch")
            .join("User Pinned")
            .join("TaskBar")
    })
}

/// Apps pinned to the Windows taskbar (desktop apps; their shortcuts live in "User Pinned\TaskBar").
/// File Explorer goes first, like on the taskbar; the rest alphabetically.
#[tauri::command]
pub async fn pinned_apps() -> Vec<DockApp> {
    tauri::async_runtime::spawn_blocking(read_pinned).await.unwrap_or_default()
}

fn read_pinned() -> Vec<DockApp> {
    let Some(dir) = taskbar_pins_dir() else { return Vec::new() };
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut apps: Vec<DockApp> = rd
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")))
        .map(|e| {
            let path = e.path();
            let name = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
            // File Explorer's pin is a shell link with no file target.
            let exe = if name == "File Explorer" {
                Some(r"c:\windows\explorer.exe".to_string())
            } else {
                link::target(&path)
            };
            DockApp {
                exe,
                id: e.file_name().to_string_lossy().to_string(),
                name: match name.as_str() {
                    "File Explorer" => "Explorador de archivos".into(),
                    _ => name,
                },
                target: path.to_string_lossy().to_string(),
            }
        })
        .collect();
    let explorer = |a: &DockApp| a.id != "File Explorer.lnk";
    apps.sort_by(|a, b| explorer(a).cmp(&explorer(b)).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    apps
}

/// Opens anything the shell understands: a .lnk, an .exe, a folder, `ms-settings:`, `shell:RecycleBinFolder`…
#[tauri::command]
pub fn launch(target: String) -> Result<(), String> {
    #[cfg(windows)]
    {
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        use windows::core::{HSTRING, w};
        let file = HSTRING::from(target.as_str());
        let r = unsafe { ShellExecuteW(None, w!("open"), &file, None, None, SW_SHOWNORMAL) };
        // ShellExecute returns a value > 32 on success.
        if r.0 as usize <= 32 {
            return Err(format!("No se pudo abrir «{target}»"));
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = target;
        Err("Solo disponible en Windows".into())
    }
}

/// Icons already rendered, by "target|size".
#[derive(Default)]
pub struct IconCache(Mutex<HashMap<String, String>>);

/// The shell's own icon for `target` (a path, a .lnk, or a shell parsing name like "::{CLSID}"),
/// as a `data:image/png;base64,…` URL. With `thumb` it returns the content thumbnail when there is one
/// (photos, videos, PDFs…), like Explorer's large icons view.
#[tauri::command]
pub async fn shell_icon(cache: tauri::State<'_, IconCache>, target: String, size: u32, thumb: Option<bool>) -> Result<String, String> {
    let thumb = thumb.unwrap_or(false);
    let key = format!("{target}|{size}|{thumb}");
    if let Some(hit) = cache.0.lock().unwrap().get(&key) {
        return Ok(hit.clone());
    }
    let t = target.clone();
    let url = tauri::async_runtime::spawn_blocking(move || icon::render(&t, size, thumb))
        .await
        .map_err(|e| e.to_string())??;
    cache.0.lock().unwrap().insert(key, url.clone());
    Ok(url)
}

/// A picture file as a small PNG data URL (fits in `size`×`size`), through the shell's thumbnails: any format
/// Windows can preview (startup screen: the wallpaper).
pub(crate) fn thumbnail(path: &str, size: u32) -> Result<String, String> {
    icon::render(path, size, true)
}

#[cfg(windows)]
mod icon {
    use base64::Engine;
    use windows::Win32::Foundation::SIZE;
    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject,
        GetDIBits, GetObjectW, HGDIOBJ,
    };
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
    use windows::Win32::UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY};
    use windows::core::HSTRING;

    pub fn render(target: &str, size: u32, thumb: bool) -> Result<String, String> {
        unsafe {
            // Each blocking-pool thread needs COM; a second init on the same thread is harmless.
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let factory: IShellItemImageFactory =
                SHCreateItemFromParsingName(&HSTRING::from(target), None).map_err(|e| e.to_string())?;
            let hbmp = factory
                .GetImage(SIZE { cx: size as i32, cy: size as i32 }, if thumb { SIIGBF_BIGGERSIZEOK } else { SIIGBF_ICONONLY })
                .map_err(|e| e.to_string())?;
            let obj = HGDIOBJ(hbmp.0);

            let mut bm = BITMAP::default();
            GetObjectW(obj, std::mem::size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as *mut _));
            let (w, h) = (bm.bmWidth, bm.bmHeight);

            let mut info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h, // top-down rows
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut px = vec![0u8; (w * h * 4) as usize];
            let dc = CreateCompatibleDC(None);
            let lines = GetDIBits(dc, hbmp, 0, h as u32, Some(px.as_mut_ptr() as *mut _), &mut info, DIB_RGB_COLORS);
            let _ = DeleteDC(dc);
            let _ = DeleteObject(obj);
            if lines == 0 {
                return Err("No se pudo leer el icono".into());
            }

            // BGRA premultiplied → RGBA straight alpha.
            for p in px.chunks_exact_mut(4) {
                let a = p[3] as u32;
                let (b, g, r) = (p[0] as u32, p[1] as u32, p[2] as u32);
                let un = |c: u32| if a == 0 { 0 } else { ((c * 255 + a / 2) / a).min(255) as u8 };
                p[0] = un(r);
                p[1] = un(g);
                p[2] = un(b);
            }

            let mut png_bytes = Vec::new();
            {
                let mut enc = png::Encoder::new(&mut png_bytes, w as u32, h as u32);
                enc.set_color(png::ColorType::Rgba);
                enc.set_depth(png::BitDepth::Eight);
                let mut wr = enc.write_header().map_err(|e| e.to_string())?;
                wr.write_image_data(&px).map_err(|e| e.to_string())?;
            }
            Ok(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png_bytes)))
        }
    }
}

#[cfg(not(windows))]
mod icon {
    pub fn render(_: &str, _: u32, _: bool) -> Result<String, String> {
        Err("Solo disponible en Windows".into())
    }
}

/// Resolves a .lnk to the program it points at.
#[cfg(windows)]
mod link {
    use std::path::Path;
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, IPersistFile, STGM_READ};
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
    use windows::core::{HSTRING, Interface};

    pub fn target(lnk: &Path) -> Option<String> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
            link.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(lnk), STGM_READ).ok()?;
            let mut buf = [0u16; 1024];
            link.GetPath(&mut buf, std::ptr::null_mut(), 0).ok()?;
            let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            let s = String::from_utf16_lossy(&buf[..len]);
            (!s.is_empty()).then(|| s.to_lowercase())
        }
    }
}

#[cfg(not(windows))]
mod link {
    pub fn target(_: &std::path::Path) -> Option<String> {
        None
    }
}