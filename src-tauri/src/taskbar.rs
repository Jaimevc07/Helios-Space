//! "As if Windows did not exist": while Helios runs as the desktop, the Windows taskbar is hidden and every
//! monitor gets a Helios top bar whose height is reserved, so maximized windows start right below it.
//!
//! How (the official AppBar way — `SPI_SETWORKAREA` is overridden by Explorer):
//! 1. The taskbar is switched to auto-hide, so it no longer reserves screen space, and its window is hidden.
//! 2. Each Helios top bar window registers a top-edge AppBar, so Explorer itself shrinks the work area.
//!
//! Safety net, because a hidden taskbar must never outlive Helios:
//! - clean exit → `restore()` (RunEvent::Exit and the panic hook);
//! - any other death (killed, `tauri dev` stopping it…) → a hidden PowerShell *guard*, created through WMI so it
//!   is outside Helios' process tree and job, waits for Helios' PID to disappear and undoes everything;
//! - and at the next start, `recover_stale()` repairs a takeover whose owner died without cleaning up.

/// A top bar that reserves `px` physical pixels at the top of the monitor at (`x`, `y`) with width `w`.
#[derive(Clone, Copy)]
pub struct Bar {
    pub hwnd: isize,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub px: i32,
}

#[cfg(windows)]
pub use imp::{reattach, recover_stale, restore, start};

#[cfg(not(windows))]
pub fn start(_: &[Bar]) {}
#[cfg(not(windows))]
pub fn reattach(_: &[Bar]) {}
#[cfg(not(windows))]
pub fn restore() {}
#[cfg(not(windows))]
pub fn recover_stale() {}

#[cfg(windows)]
mod imp {
    use super::Bar;
    use std::os::windows::process::CommandExt;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;
    use windows::Win32::Foundation::{HWND, LPARAM, RECT};
    use windows::Win32::UI::Shell::{
        ABE_TOP, ABM_GETSTATE, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS, ABM_SETSTATE, ABS_AUTOHIDE, APPBARDATA,
        SHAppBarMessage,
    };
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, IsWindowVisible, SW_HIDE, SW_SHOWNA, ShowWindow, WM_APP};
    use windows::core::w;

    static ACTIVE: AtomicBool = AtomicBool::new(false);
    /// Taskbar state before we changed it.
    static ORIGINAL: Mutex<u32> = Mutex::new(0);
    /// AppBars currently registered (top bar windows).
    static REGISTERED: Mutex<Vec<isize>> = Mutex::new(Vec::new());
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    // ── Ownership file ── "pid state hwnd,hwnd…". Helios can restart quickly (`tauri dev` rebuilds, a crash)
    // and the new one may start before the old one's guard has restored the taskbar. The file records who owns
    // the desktop, the *real* original taskbar state and the AppBars to remove, so:
    // - a new owner inherits the real original state instead of reading the half-restored one;
    // - an old instance (or its guard) that is no longer the owner does not undo the new owner's setup;
    // - whoever cleans up after a dead owner knows which AppBars to remove.
    fn owner_file() -> std::path::PathBuf {
        std::env::temp_dir().join("helios-taskbar.txt")
    }

    struct Owner {
        pid: u32,
        state: u32,
        bars: Vec<isize>,
    }

    fn read_owner() -> Option<Owner> {
        let s = std::fs::read_to_string(owner_file()).ok()?;
        let mut it = s.split_whitespace();
        let pid = it.next()?.parse().ok()?;
        let state = it.next()?.parse().ok()?;
        let bars = it.next().map(|b| b.split(',').filter_map(|h| h.parse().ok()).collect()).unwrap_or_default();
        Some(Owner { pid, state, bars })
    }

    fn write_owner(state: u32) {
        let bars: Vec<String> = REGISTERED.lock().unwrap().iter().map(|h| h.to_string()).collect();
        let _ = std::fs::write(owner_file(), format!("{} {state} {}", std::process::id(), bars.join(",")));
    }

    fn process_alive(pid: u32) -> bool {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Threading::{GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
        const STILL_ACTIVE: u32 = 259;
        unsafe {
            let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return false };
            let mut code = 0u32;
            let ok = GetExitCodeProcess(h, &mut code).is_ok();
            let _ = CloseHandle(h);
            ok && code == STILL_ACTIVE
        }
    }

    /// Every taskbar: the main one and one per extra monitor.
    fn taskbars() -> Vec<HWND> {
        let mut out = Vec::new();
        for class in [w!("Shell_TrayWnd"), w!("Shell_SecondaryTrayWnd")] {
            let mut after: Option<HWND> = None;
            while let Ok(h) = unsafe { FindWindowExW(None, after, class, None) } {
                if h.is_invalid() {
                    break;
                }
                // Helios' own "Shell_TrayWnd" (tray.rs, which collects the notification icons) is not a taskbar.
                if !crate::tray::is_own_hwnd(h.0 as isize) {
                    out.push(h);
                }
                after = Some(h);
            }
        }
        out
    }

    fn show_taskbars() {
        for t in taskbars() {
            unsafe {
                let _ = ShowWindow(t, SW_SHOWNA);
            }
        }
    }

    fn abd(hwnd: HWND) -> APPBARDATA {
        APPBARDATA { cbSize: std::mem::size_of::<APPBARDATA>() as u32, hWnd: hwnd, ..Default::default() }
    }

    /// Every AppBar request goes to Explorer's taskbar, never to Helios' own "Shell_TrayWnd" (tray.rs): sent
    /// there, Helios' requests were lost and the top bars reserved nothing (maximized windows went under them).
    fn abm(msg: u32, d: &mut APPBARDATA) -> usize {
        crate::tray::explorer_first(|| unsafe { SHAppBarMessage(msg, d) })
    }

    fn taskbar_state() -> u32 {
        let mut d = abd(HWND::default());
        abm(ABM_GETSTATE, &mut d) as u32
    }

    fn set_taskbar_state(state: u32) {
        let Some(tray) = taskbars().into_iter().next() else { return };
        let mut d = abd(tray);
        d.lParam = LPARAM(state as isize);
        abm(ABM_SETSTATE, &mut d);
    }

    fn remove_appbar(hwnd: isize) {
        let mut d = abd(HWND(hwnd as *mut _));
        abm(ABM_REMOVE, &mut d);
    }

    /// Reserve the top bar's height at the top of its monitor: Explorer shrinks that monitor's work area.
    fn place_appbar(b: &Bar, first: bool) {
        let mut d = abd(HWND(b.hwnd as *mut _));
        if first {
            d.uCallbackMessage = WM_APP + 1;
            abm(ABM_NEW, &mut d);
        }
        d.uEdge = ABE_TOP;
        d.rc = RECT { left: b.x, top: b.y, right: b.x + b.w, bottom: b.y + b.px };
        abm(ABM_QUERYPOS, &mut d);
        d.rc.bottom = d.rc.top + b.px;
        abm(ABM_SETPOS, &mut d);
    }

    /// Register / move every bar, and remove the AppBars of bars that are gone (monitor unplugged).
    fn sync_bars(bars: &[Bar], force_new: bool) {
        let mut reg = REGISTERED.lock().unwrap();
        let keep: Vec<isize> = bars.iter().map(|b| b.hwnd).collect();
        for gone in reg.iter().filter(|h| !keep.contains(h)) {
            remove_appbar(*gone);
        }
        for b in bars {
            place_appbar(b, force_new || !reg.contains(&b.hwnd));
        }
        *reg = keep;
    }

    /// Take over the screen (or, when already active — display changed — just update the top bars).
    pub fn start(bars: &[Bar]) {
        if ACTIVE.swap(true, Ordering::SeqCst) {
            sync_bars(bars, false);
            write_owner(*ORIGINAL.lock().unwrap());
            return;
        }
        let original = match read_owner() {
            Some(o) if o.pid != std::process::id() => o.state, // inherit the real original from the previous owner
            _ => taskbar_state(),
        };
        *ORIGINAL.lock().unwrap() = original;
        set_taskbar_state(original | ABS_AUTOHIDE);
        sync_bars(bars, false);
        write_owner(original);
        spawn_guard(original);

        // The auto-hidden taskbar slides in when the mouse touches the edge, the Start menu shows it… keep it hidden.
        std::thread::spawn(|| {
            while ACTIVE.load(Ordering::SeqCst) {
                for t in taskbars() {
                    if unsafe { IsWindowVisible(t) }.as_bool() {
                        unsafe {
                            let _ = ShowWindow(t, SW_HIDE);
                        }
                    }
                }
                std::thread::sleep(Duration::from_millis(250));
            }
        });
    }

    /// Explorer restarted (it crashed, or was restarted by hand): it forgot our AppBars and the auto-hide setting.
    /// Register them again; the hide loop takes care of the reborn taskbar window.
    pub fn reattach(bars: &[Bar]) {
        if !ACTIVE.load(Ordering::SeqCst) {
            return start(bars);
        }
        set_taskbar_state(*ORIGINAL.lock().unwrap() | ABS_AUTOHIDE);
        sync_bars(bars, true);
        write_owner(*ORIGINAL.lock().unwrap());
    }

    /// At startup, in any mode: a previous Helios that owned the desktop died without cleaning up (its guard
    /// did not run). Undo what it left behind.
    pub fn recover_stale() {
        let Some(o) = read_owner() else { return };
        if o.pid == std::process::id() || process_alive(o.pid) {
            return;
        }
        for h in o.bars {
            remove_appbar(h);
        }
        set_taskbar_state(o.state);
        show_taskbars();
        let _ = std::fs::remove_file(owner_file());
    }

    /// Give Windows its taskbar back. Safe to call more than once.
    pub fn restore() {
        if !ACTIVE.swap(false, Ordering::SeqCst) {
            return;
        }
        // Our AppBars are always ours to remove.
        for h in std::mem::take(&mut *REGISTERED.lock().unwrap()) {
            remove_appbar(h);
        }
        // Another Helios took over the desktop meanwhile: leave the taskbar to it.
        if let Some(o) = read_owner() {
            if o.pid != std::process::id() && process_alive(o.pid) {
                return;
            }
        }
        let _ = std::fs::remove_file(owner_file());
        set_taskbar_state(*ORIGINAL.lock().unwrap());
        show_taskbars();
    }

    /// Hidden PowerShell that outlives us: waits for our PID, then undoes everything `start` did, reading the
    /// ownership file for the current AppBars (they change when monitors come and go).
    fn spawn_guard(original_state: u32) {
        let script = format!(
            r#"Wait-Process -Id {pid} -ErrorAction SilentlyContinue
$f = '{file}'
if (-not (Test-Path $f)) {{ exit }}  # cleaned up already
$o = (Get-Content $f -Raw).Trim() -split '\s+'
if ([int]$o[0] -ne {pid}) {{ exit }}  # another Helios owns the desktop now
Add-Type -Namespace H -Name U -MemberDefinition '
[StructLayout(LayoutKind.Sequential)] public struct ABD {{ public int cbSize; public IntPtr hWnd; public uint cb; public uint edge; public int l, t, r, b; public IntPtr lParam; }}
[DllImport("shell32.dll")] public static extern UIntPtr SHAppBarMessage(uint m, ref ABD d);
[DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr p, IntPtr a, string c, string w);
[DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int n);'
$d = New-Object H.U+ABD; $d.cbSize = [Runtime.InteropServices.Marshal]::SizeOf($d)
if ($o.Count -gt 2) {{ foreach ($h in ($o[2] -split ',')) {{ if ($h) {{ $d.hWnd = [IntPtr][int64]$h; [H.U]::SHAppBarMessage(1, [ref]$d) | Out-Null }} }} }}
$state = if ($o.Count -gt 1) {{ [uint32]$o[1] }} else {{ {state} }}
Remove-Item $f -ErrorAction SilentlyContinue
$d.hWnd = [H.U]::FindWindowEx([IntPtr]::Zero, [IntPtr]::Zero, 'Shell_TrayWnd', $null); $d.lParam = [IntPtr]$state
[H.U]::SHAppBarMessage(10, [ref]$d) | Out-Null
foreach ($c in 'Shell_TrayWnd','Shell_SecondaryTrayWnd') {{
  $h = [IntPtr]::Zero
  while (($h = [H.U]::FindWindowEx([IntPtr]::Zero, $h, $c, $null)) -ne [IntPtr]::Zero) {{ [H.U]::ShowWindow($h, 8) | Out-Null }}
}}"#,
            pid = std::process::id(),
            state = original_state,
            file = owner_file().to_string_lossy().replace('\'', "''"),
        );
        // -EncodedCommand takes UTF-16LE base64: no quoting problems.
        use base64::Engine;
        let b64 = |s: &str| {
            let utf16: Vec<u8> = s.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
            base64::engine::general_purpose::STANDARD.encode(utf16)
        };
        // The guard must outlive Helios however it dies. `tauri dev` kills the whole process tree and `cargo`
        // runs the app in a job object that takes every child down, so the guard is not our child: a short-lived
        // launcher asks WMI to create it, which makes it a process of the WMI service — outside our tree and job.
        let guard_cmd = format!("powershell.exe -NoProfile -NonInteractive -WindowStyle Hidden -EncodedCommand {}", b64(&script));
        let launcher = format!(
            r#"$si = New-CimInstance -ClassName Win32_ProcessStartup -ClientOnly -Property @{{ ShowWindow = [uint16]0 }}
Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{{ CommandLine = '{guard_cmd}'; ProcessStartupInformation = $si }} | Out-Null"#
        );
        let _ = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-EncodedCommand", &b64(&launcher)])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
}
