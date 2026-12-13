//! Open app windows, the way the taskbar sees them — so the dock can show and switch between them.

use serde::Serialize;

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct AppWindow {
    /// Raw HWND, passed back to `focus_window` / `minimize_window`.
    hwnd: i64,
    title: String,
    minimized: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunningApp {
    /// Lower-case full path of the process image (matches `DockApp.exe` for pinned apps).
    exe: String,
    /// File name without extension ("chrome"), or the window title for Store apps.
    name: String,
    /// What to ask the shell for the icon: the program path, or `shell:AppsFolder\<AUMID>` for apps that live in
    /// a host process (Store apps run inside ApplicationFrameHost, whose own icon is a generic window).
    icon: String,
    /// Top-most first (z-order).
    windows: Vec<AppWindow>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Running {
    apps: Vec<RunningApp>,
    /// Window in the foreground right now (0 if none / Helios itself).
    foreground: i64,
}

#[tauri::command]
pub fn running_apps() -> Running {
    imp::running_apps()
}

#[tauri::command]
pub fn focus_window(hwnd: i64) {
    imp::focus(hwnd);
}

#[tauri::command]
pub fn minimize_window(hwnd: i64) {
    imp::minimize(hwnd);
}

#[cfg(windows)]
mod imp {
    use super::*;
    use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, TRUE};
    use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GW_OWNER, GWL_EXSTYLE, GetClassNameW, GetForegroundWindow, GetWindow, GetWindowLongPtrW,
        GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, SW_MINIMIZE,
        SW_RESTORE, SetForegroundWindow, ShowWindow, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
    };
    use windows::core::{BOOL, PWSTR};
    use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
    use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
    use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
    use windows::Win32::UI::WindowsAndMessaging::EnumChildWindows;

    const SKIP_CLASSES: [&str; 5] = ["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd", "Windows.UI.Core.CoreWindow"];

    fn hwnd(v: i64) -> HWND {
        HWND(v as isize as *mut _)
    }

    fn class_of(h: HWND) -> String {
        let mut buf = [0u16; 128];
        let n = unsafe { GetClassNameW(h, &mut buf) };
        String::from_utf16_lossy(&buf[..n.max(0) as usize])
    }

    fn title_of(h: HWND) -> String {
        let len = unsafe { GetWindowTextLengthW(h) };
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; len as usize + 1];
        let n = unsafe { GetWindowTextW(h, &mut buf) };
        String::from_utf16_lossy(&buf[..n.max(0) as usize])
    }

    fn cloaked(h: HWND) -> bool {
        let mut v: u32 = 0;
        unsafe { DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut v as *mut _ as *mut _, 4) }.is_ok() && v != 0
    }

    /// Same rule the taskbar uses: visible, not cloaked, has a title, and either unowned & not a tool window,
    /// or explicitly marked as an app window.
    fn is_app_window(h: HWND) -> bool {
        unsafe {
            if !IsWindowVisible(h).as_bool() || cloaked(h) || GetWindowTextLengthW(h) == 0 {
                return false;
            }
            let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
            let owned = GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid());
            if ex & WS_EX_APPWINDOW.0 == 0 && (owned || ex & WS_EX_TOOLWINDOW.0 != 0) {
                return false;
            }
        }
        !SKIP_CLASSES.contains(&class_of(h).as_str())
    }

    fn exe_of(pid: u32) -> Option<String> {
        unsafe {
            let proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let mut buf = [0u16; 1024];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(proc, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
            let _ = CloseHandle(proc);
            ok.then(|| String::from_utf16_lossy(&buf[..len as usize]).to_lowercase())
        }
    }

    /// The AppUserModelID a window declares (Store app frames, installed web apps…).
    fn window_aumid(h: HWND) -> Option<String> {
        unsafe {
            let store: IPropertyStore = SHGetPropertyStoreForWindow(h).ok()?;
            let v = store.GetValue(&PKEY_AppUserModel_ID).ok()?;
            let s = v.to_string();
            (!s.is_empty()).then_some(s)
        }
    }

    fn process_aumid(pid: u32) -> Option<String> {
        unsafe {
            let proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let mut buf = [0u16; 512];
            let mut len = buf.len() as u32;
            let r = GetApplicationUserModelId(proc, &mut len, Some(PWSTR(buf.as_mut_ptr())));
            let _ = CloseHandle(proc);
            (r.0 == 0 && len > 1).then(|| String::from_utf16_lossy(&buf[..len as usize - 1]))
        }
    }

    /// A Store app's frame (ApplicationFrameHost) hosts the real app in a child window of another process.
    fn hosted_app_aumid(frame: HWND, frame_pid: u32) -> Option<String> {
        struct Find {
            frame_pid: u32,
            pid: u32,
        }
        unsafe extern "system" fn child(h: HWND, lp: LPARAM) -> BOOL {
            let f = unsafe { &mut *(lp.0 as *mut Find) };
            let mut pid = 0u32;
            unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
            if pid != 0 && pid != f.frame_pid {
                f.pid = pid;
                return BOOL(0);
            }
            TRUE
        }
        let mut f = Find { frame_pid, pid: 0 };
        unsafe {
            let _ = EnumChildWindows(Some(frame), Some(child), LPARAM(&mut f as *mut _ as isize));
        }
        (f.pid != 0).then(|| process_aumid(f.pid)).flatten()
    }

    unsafe extern "system" fn collect(h: HWND, lp: LPARAM) -> BOOL {
        let list = unsafe { &mut *(lp.0 as *mut Vec<HWND>) };
        list.push(h);
        TRUE
    }

    pub fn running_apps() -> Running {
        let mut all: Vec<HWND> = Vec::new();
        unsafe {
            let _ = EnumWindows(Some(collect), LPARAM(&mut all as *mut _ as isize));
        }
        let me = std::process::id();
        let mut apps: Vec<RunningApp> = Vec::new();
        for h in all.into_iter().filter(|h| is_app_window(*h)) {
            let mut pid = 0u32;
            unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
            if pid == me {
                continue;
            }
            let Some(path) = exe_of(pid) else { continue };
            let title = title_of(h);
            // Store apps: group and draw them by their own identity, not by the shared host process.
            let hosted = class_of(h) == "ApplicationFrameWindow";
            let aumid = if hosted { hosted_app_aumid(h, pid).or_else(|| window_aumid(h)) } else { None };
            let (key, icon, name) = match &aumid {
                Some(id) => (format!("aumid:{}", id.to_lowercase()), format!("shell:AppsFolder\\{id}"), title.clone()),
                None => {
                    let stem = std::path::Path::new(&path).file_stem().map(|s| s.to_string_lossy().to_string());
                    (path.clone(), path.clone(), stem.unwrap_or_default())
                }
            };
            let win = AppWindow { hwnd: h.0 as isize as i64, title, minimized: unsafe { IsIconic(h).as_bool() } };
            match apps.iter_mut().find(|a| a.exe == key) {
                Some(a) => a.windows.push(win),
                None => apps.push(RunningApp { exe: key, name, icon, windows: vec![win] }),
            }
        }
        let fg = unsafe { GetForegroundWindow() };
        Running { apps, foreground: fg.0 as isize as i64 }
    }

    pub fn focus(v: i64) {
        let h = hwnd(v);
        unsafe {
            if IsIconic(h).as_bool() {
                let _ = ShowWindow(h, SW_RESTORE);
            }
            let _ = SetForegroundWindow(h);
        }
    }

    pub fn minimize(v: i64) {
        unsafe {
            let _ = ShowWindow(hwnd(v), SW_MINIMIZE);
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;
    pub fn running_apps() -> Running {
        Running { apps: Vec::new(), foreground: 0 }
    }
    pub fn focus(_: i64) {}
    pub fn minimize(_: i64) {}
}
