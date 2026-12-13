//! The notification area ("hidden icons": Steam, OneDrive, antivirus…) for the top bar.
//!
//! With the Windows taskbar hidden, those icons are out of reach. Programs add them with `Shell_NotifyIcon`,
//! which finds the window of class "Shell_TrayWnd" (`FindWindow`, top of the Z-order first) and sends it a
//! WM_COPYDATA. So Helios creates its own hidden, topmost "Shell_TrayWnd": it keeps a copy of every icon and
//! **forwards every message to Explorer's real taskbar**, so Explorer keeps working exactly as before (and has
//! everything when Helios exits). At start it broadcasts "TaskbarCreated", which makes every program add its
//! icons again — that is how the icons that already existed reach Helios.
//!
//! Clicks are replayed the way Explorer does: the icon's callback message posted to its window.

use serde::Serialize;
use tauri::{AppHandle, Runtime};

#[derive(Serialize, Clone)]
pub struct TrayItem {
    id: String,
    /// Tooltip ("Steam", "OneDrive - Al día"…).
    tip: String,
    /// PNG data URL.
    icon: String,
}

/// The visible notification area icons, in the order they were added.
#[tauri::command]
pub fn tray_icons() -> Vec<TrayItem> {
    imp::list()
}

/// Click an icon: `button` = "left" | "right" | "double". Closes the card first so the program's menu or window
/// is not under it.
#[tauri::command]
pub fn tray_click<R: Runtime>(app: AppHandle<R>, id: String, button: String) -> Result<(), String> {
    imp::click(&app, &id, &button)
}

#[cfg(windows)]
pub use imp::{explorer_first, is_own_hwnd, own_broadcast, start};

#[cfg(not(windows))]
pub fn start() {}
#[cfg(not(windows))]
pub fn own_broadcast() -> bool {
    false
}
#[cfg(not(windows))]
pub fn explorer_first<T>(f: impl FnOnce() -> T) -> T {
    f()
}

#[cfg(windows)]
mod imp {
    use super::TrayItem;
    use base64::Engine;
    use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering};
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};
    use tauri::{AppHandle, Runtime};
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDIBits,
        GetObjectW, HBITMAP, HGDIOBJ,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        AllowSetForegroundWindow, CreateWindowExW, DefWindowProcW, DispatchMessageW, FindWindowExW, FindWindowW, GetCursorPos,
        GetIconInfo, GetMessageW, GetWindowThreadProcessId, HICON, HWND_BROADCAST, HWND_MESSAGE, HWND_TOPMOST, ICONINFO, IsWindow, MSG,
        PostMessageW, RegisterClassW, RegisterWindowMessageW, SMTO_ABORTIFHUNG, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
        SendMessageTimeoutW, SendNotifyMessageW, SetParent, SetTimer, SetWindowPos, TranslateMessage, WM_CONTEXTMENU,
        WM_COPYDATA, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_TIMER,
        WM_USER, WNDCLASSW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
    };
    use windows::core::w;

    const SIGNATURE: u32 = 0x3475_3423;
    const NIM_ADD: u32 = 0;
    const NIM_MODIFY: u32 = 1;
    const NIM_DELETE: u32 = 2;
    const NIM_SETVERSION: u32 = 4;
    const NIF_MESSAGE: u32 = 0x01;
    const NIF_ICON: u32 = 0x02;
    const NIF_TIP: u32 = 0x04;
    const NIF_STATE: u32 = 0x08;
    const NIF_GUID: u32 = 0x20;
    const NIS_HIDDEN: u32 = 0x01;
    const NIN_SELECT: u32 = WM_USER;

    // Offsets in the 32-bit-compatible NOTIFYICONDATAW that the shell sends (handles are 32-bit there).
    const N_HWND: usize = 4;
    const N_UID: usize = 8;
    const N_FLAGS: usize = 12;
    const N_CALLBACK: usize = 16;
    const N_ICON: usize = 20;
    const N_TIP: usize = 24; // 128 UTF-16 chars
    const N_STATE: usize = 280;
    const N_STATE_MASK: usize = 284;
    const N_VERSION: usize = 800;
    const N_GUID: usize = 936;

    struct Icon {
        id: u64,
        hwnd: isize,
        uid: u32,
        guid: Option<[u8; 16]>,
        callback: u32,
        version: u32,
        tip: String,
        image: Option<String>,
        hidden: bool,
    }

    static ICONS: Mutex<Vec<Icon>> = Mutex::new(Vec::new());
    static NEXT_ID: AtomicU64 = AtomicU64::new(1);
    /// Our "Shell_TrayWnd".
    static OWN: AtomicIsize = AtomicIsize::new(0);
    /// Where (and when) the last icon was clicked: programs ask for "their icon's rect" to place their popup.
    static LAST_CLICK: Mutex<Option<(Instant, POINT)>> = Mutex::new(None);
    static BROADCAST_AT: Mutex<Option<Instant>> = Mutex::new(None);

    fn taskbar_created() -> u32 {
        static MSG: OnceLock<u32> = OnceLock::new();
        *MSG.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) })
    }

    pub fn is_own_hwnd(h: isize) -> bool {
        h != 0 && h == OWN.load(Ordering::SeqCst)
    }

    /// The "TaskbarCreated" Helios windows just heard is ours (not Explorer restarting).
    pub fn own_broadcast() -> bool {
        BROADCAST_AT.lock().unwrap().is_some_and(|t| t.elapsed() < Duration::from_secs(3))
    }

    /// Explorer's own taskbar (any "Shell_TrayWnd" that is not ours).
    fn explorer_tray() -> Option<HWND> {
        let own = OWN.load(Ordering::SeqCst);
        let mut after: Option<HWND> = None;
        while let Ok(h) = unsafe { FindWindowExW(None, after, w!("Shell_TrayWnd"), None) } {
            if h.is_invalid() {
                return None;
            }
            if h.0 as isize != own {
                return Some(h);
            }
            after = Some(h);
        }
        None
    }

    fn forward(msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        let Some(t) = explorer_tray() else { return LRESULT(0) };
        let mut out = 0usize;
        unsafe {
            if SendMessageTimeoutW(t, msg, wp, lp, SMTO_ABORTIFHUNG, 4000, Some(&mut out)).0 == 0 {
                return LRESULT(0);
            }
        }
        LRESULT(out as isize)
    }

    #[repr(C)]
    struct CopyData {
        dw_data: usize,
        cb_data: u32,
        lp_data: *const u8,
    }

    struct Reader<'a>(&'a [u8]);
    impl Reader<'_> {
        fn u32(&self, off: usize) -> u32 {
            self.0.get(off..off + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap())).unwrap_or(0)
        }
        fn handle(&self, off: usize) -> isize {
            self.u32(off) as i32 as isize // 32-bit handles, sign-extended
        }
        fn text(&self, off: usize, chars: usize) -> String {
            let Some(b) = self.0.get(off..off + chars * 2) else { return String::new() };
            let u: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
            String::from_utf16_lossy(&u)
        }
        fn guid(&self, off: usize) -> Option<[u8; 16]> {
            let g: [u8; 16] = self.0.get(off..off + 16)?.try_into().ok()?;
            (g != [0; 16]).then_some(g)
        }
    }

    /// A Shell_NotifyIcon call. Returns whether we handled it.
    fn on_notify(data: &[u8]) -> bool {
        let r = Reader(data);
        if r.u32(0) != SIGNATURE {
            return false;
        }
        let message = r.u32(4);
        let n = Reader(data.get(8..).unwrap_or(&[]));
        let flags = n.u32(N_FLAGS);
        let hwnd = n.handle(N_HWND);
        let uid = n.u32(N_UID);
        let guid = if flags & NIF_GUID != 0 { n.guid(N_GUID) } else { None };

        let mut icons = ICONS.lock().unwrap();
        let pos = icons.iter().position(|i| match (guid, i.guid) {
            (Some(g), Some(ig)) => g == ig,
            (None, None) => i.hwnd == hwnd && i.uid == uid,
            _ => false,
        });
        match message {
            NIM_ADD | NIM_MODIFY => {
                let i = match pos {
                    Some(p) => p,
                    // Some programs answer "TaskbarCreated" with a modify (Explorer still knows their icon).
                    None => {
                        icons.push(Icon {
                            id: NEXT_ID.fetch_add(1, Ordering::SeqCst),
                            hwnd,
                            uid,
                            guid,
                            callback: 0,
                            version: 0,
                            tip: String::new(),
                            image: None,
                            hidden: false,
                        });
                        icons.len() - 1
                    }
                };
                let icon = &mut icons[i];
                if hwnd != 0 {
                    icon.hwnd = hwnd;
                    icon.uid = uid;
                }
                if flags & NIF_MESSAGE != 0 {
                    icon.callback = n.u32(N_CALLBACK);
                }
                if flags & NIF_ICON != 0 {
                    icon.image = unsafe { icon_png(HICON(n.handle(N_ICON) as *mut _)) };
                }
                if flags & NIF_TIP != 0 {
                    icon.tip = n.text(N_TIP, 128);
                }
                if flags & NIF_STATE != 0 && n.u32(N_STATE_MASK) & NIS_HIDDEN != 0 {
                    icon.hidden = n.u32(N_STATE) & NIS_HIDDEN != 0;
                }
                true
            }
            NIM_DELETE => {
                if let Some(p) = pos {
                    icons.remove(p);
                }
                pos.is_some()
            }
            NIM_SETVERSION => {
                if let Some(p) = pos {
                    icons[p].version = n.u32(N_VERSION);
                }
                pos.is_some()
            }
            _ => false,
        }
    }

    /// Shell_NotifyIconGetRect: right after a click, answer with a small square at the click, so the program
    /// opens its popup next to the top bar instead of where the hidden taskbar would be.
    fn icon_rect(data: &[u8]) -> Option<LRESULT> {
        let r = Reader(data);
        if r.u32(0) != SIGNATURE {
            return None;
        }
        let (at, p) = (*LAST_CLICK.lock().unwrap())?;
        if at.elapsed() > Duration::from_secs(5) {
            return None;
        }
        let pack = |x: i32, y: i32| LRESULT(((y as u16 as u32) << 16 | x as u16 as u32) as isize);
        match r.u32(4) {
            1 => Some(pack(p.x - 8, p.y - 8)),
            2 => Some(pack(p.x + 8, p.y + 8)),
            _ => None,
        }
    }

    unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        match msg {
            WM_COPYDATA if lp.0 != 0 => {
                let cds = unsafe { &*(lp.0 as *const CopyData) };
                let data: &[u8] = if cds.lp_data.is_null() {
                    &[]
                } else {
                    unsafe { std::slice::from_raw_parts(cds.lp_data, cds.cb_data as usize) }
                };
                match cds.dw_data {
                    1 => {
                        let ours = on_notify(data);
                        let theirs = forward(msg, wp, lp);
                        if ours { LRESULT(1) } else { theirs }
                    }
                    3 => icon_rect(data).unwrap_or_else(|| forward(msg, wp, lp)),
                    // App bars (0) and anything else: Explorer's business.
                    _ => forward(msg, wp, lp),
                }
            }
            WM_TIMER => {
                keep_first(hwnd);
                LRESULT(0)
            }
            // Private messages programs send to the taskbar: Explorer's business too.
            m if (WM_USER..0xC000).contains(&m) => forward(msg, wp, lp),
            _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
        }
    }

    /// While Helios itself talks to Explorer about its top bars (taskbar.rs), our window steps aside.
    static STEPPED_ASIDE: AtomicBool = AtomicBool::new(false);
    static ASIDE_LOCK: Mutex<()> = Mutex::new(());

    /// Run `f` with Explorer's taskbar the one found by FindWindow("Shell_TrayWnd"). `SHAppBarMessage` sends
    /// to that window; when it found ours, Helios' own requests (reserve the top bar's height) never took
    /// effect — maximized windows went under the top bar. Requests from other programs are fine either way.
    /// Icons changed during these few milliseconds go to Explorer only.
    pub fn explorer_first<T>(f: impl FnOnce() -> T) -> T {
        let own = OWN.load(Ordering::SeqCst);
        if own == 0 {
            return f();
        }
        let _guard = ASIDE_LOCK.lock().unwrap();
        let h = HWND(own as *mut _);
        STEPPED_ASIDE.store(true, Ordering::SeqCst);
        // A message-only window is never found by FindWindow (z-order tricks were not enough: at startup
        // Explorer's taskbar is not always above us).
        unsafe {
            let _ = SetParent(h, Some(HWND_MESSAGE));
        }
        let out = f();
        unsafe {
            let _ = SetParent(h, None); // a top-level window again
        }
        STEPPED_ASIDE.store(false, Ordering::SeqCst);
        keep_first(h);
        out
    }
    /// FindWindow("Shell_TrayWnd") must keep finding us before Explorer's taskbar.
    fn keep_first(hwnd: HWND) {
        if STEPPED_ASIDE.load(Ordering::SeqCst) {
            return;
        }
        unsafe {
            if FindWindowW(w!("Shell_TrayWnd"), None).ok() != Some(hwnd) {
                let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
    }

    pub fn start() {
        if OWN.load(Ordering::SeqCst) != 0 {
            return;
        }
        std::thread::spawn(|| unsafe {
            let Ok(module) = GetModuleHandleW(None) else { return };
            let class = w!("Shell_TrayWnd");
            let wc = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: module.into(), lpszClassName: class, ..Default::default() };
            if RegisterClassW(&wc) == 0 {
                return;
            }
            let Ok(hwnd) =
                CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW, class, w!(""), WS_POPUP, 0, 0, 0, 0, None, None, Some(module.into()), None)
            else {
                return;
            };
            OWN.store(hwnd.0 as isize, Ordering::SeqCst);
            keep_first(hwnd);
            SetTimer(Some(hwnd), 1, 2000, None);
            // Every program adds its icons again — now they reach us too.
            *BROADCAST_AT.lock().unwrap() = Some(Instant::now());
            let _ = SendNotifyMessageW(HWND_BROADCAST, taskbar_created(), WPARAM(0), LPARAM(0));

            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        });
    }

    pub fn list() -> Vec<TrayItem> {
        let mut icons = ICONS.lock().unwrap();
        // Programs that closed (or crashed) without removing their icon.
        icons.retain(|i| unsafe { IsWindow(Some(HWND(i.hwnd as *mut _))) }.as_bool());
        icons
            .iter()
            .filter(|i| !i.hidden)
            .filter_map(|i| Some(TrayItem { id: i.id.to_string(), tip: i.tip.clone(), icon: i.image.clone()? }))
            .collect()
    }

    pub fn click<R: Runtime>(app: &AppHandle<R>, id: &str, button: &str) -> Result<(), String> {
        let (owner, callback, uid, version) = {
            let icons = ICONS.lock().unwrap();
            let i = icons.iter().find(|i| i.id.to_string() == id).ok_or("Ese ícono ya no está")?;
            (HWND(i.hwnd as *mut _), i.callback, i.uid, i.version)
        };
        if !unsafe { IsWindow(Some(owner)) }.as_bool() {
            return Err("La aplicación ya se cerró".into());
        }
        if callback == 0 {
            return Err("Este ícono no responde a clics".into());
        }
        let mut p = POINT::default();
        unsafe {
            let _ = GetCursorPos(&mut p);
            let mut pid = 0u32;
            GetWindowThreadProcessId(owner, Some(&mut pid));
            // The program may bring its window or menu to the front.
            let _ = AllowSetForegroundWindow(pid);
        }
        *LAST_CLICK.lock().unwrap() = Some((Instant::now(), p));
        crate::flyout::close(app);

        let post = |m: u32| unsafe {
            let (wp, lp) = if version >= 4 {
                (WPARAM((p.x as u16 as u32 | (p.y as u16 as u32) << 16) as usize), LPARAM((m | uid << 16) as isize))
            } else {
                (WPARAM(uid as usize), LPARAM(m as isize))
            };
            let _ = PostMessageW(Some(owner), callback, wp, lp);
        };
        post(WM_MOUSEMOVE);
        match button {
            "right" => {
                post(WM_RBUTTONDOWN);
                post(WM_RBUTTONUP);
                if version >= 3 {
                    post(WM_CONTEXTMENU);
                }
            }
            "double" => {
                post(WM_LBUTTONDBLCLK);
                post(WM_LBUTTONUP);
            }
            _ => {
                post(WM_LBUTTONDOWN);
                post(WM_LBUTTONUP);
                if version >= 3 {
                    post(NIN_SELECT);
                }
            }
        }
        Ok(())
    }

    /// 32-bit BGRA pixels of a bitmap, top-down.
    unsafe fn bits(hbm: HBITMAP) -> Option<(i32, i32, Vec<u8>)> {
        unsafe {
            let mut bm = BITMAP::default();
            if GetObjectW(HGDIOBJ(hbm.0), std::mem::size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as *mut _)) == 0 {
                return None;
            }
            let (w, h) = (bm.bmWidth, bm.bmHeight);
            if w <= 0 || h <= 0 || w > 256 || h > 512 {
                return None;
            }
            let mut info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut px = vec![0u8; (w * h * 4) as usize];
            let dc = CreateCompatibleDC(None);
            let lines = GetDIBits(dc, hbm, 0, h as u32, Some(px.as_mut_ptr() as *mut _), &mut info, DIB_RGB_COLORS);
            let _ = DeleteDC(dc);
            (lines != 0).then_some((w, h, px))
        }
    }

    /// The icon as a PNG data URL (icons belong to their program, but HICONs can be read from any process).
    unsafe fn icon_png(icon: HICON) -> Option<String> {
        if icon.is_invalid() {
            return None;
        }
        unsafe {
            let mut ii = ICONINFO::default();
            GetIconInfo(icon, &mut ii).ok()?;
            let out = (|| {
                if ii.hbmColor.is_invalid() {
                    return None; // monochrome icon: not worth it
                }
                let (w, h, mut px) = bits(ii.hbmColor)?;
                // Old icons without alpha: transparency comes from the mask (white = transparent).
                if px.chunks_exact(4).all(|p| p[3] == 0) {
                    let (_, _, mask) = bits(ii.hbmMask)?;
                    for (p, m) in px.chunks_exact_mut(4).zip(mask.chunks_exact(4)) {
                        p[3] = if m[0] == 0 { 255 } else { 0 };
                    }
                }
                for p in px.chunks_exact_mut(4) {
                    p.swap(0, 2); // BGRA → RGBA
                }
                let mut png_bytes = Vec::new();
                {
                    let mut enc = png::Encoder::new(&mut png_bytes, w as u32, h as u32);
                    enc.set_color(png::ColorType::Rgba);
                    enc.set_depth(png::BitDepth::Eight);
                    let mut wr = enc.write_header().ok()?;
                    wr.write_image_data(&px).ok()?;
                }
                Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png_bytes)))
            })();
            if !ii.hbmColor.is_invalid() {
                let _ = DeleteObject(HGDIOBJ(ii.hbmColor.0));
            }
            if !ii.hbmMask.is_invalid() {
                let _ = DeleteObject(HGDIOBJ(ii.hbmMask.0));
            }
            out
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::TrayItem;
    use tauri::{AppHandle, Runtime};
    pub fn list() -> Vec<TrayItem> {
        Vec::new()
    }
    pub fn click<R: Runtime>(_: &AppHandle<R>, _: &str, _: &str) -> Result<(), String> {
        Err("Solo disponible en Windows".into())
    }
}
