//! The popover's quick toggles on Windows, all things an ordinary app may do: keep the PC or the screen awake
//! (power requests, released when WinStash quits), lock, empty the Recycle Bin, show or hide desktop icons.

use crate::win::wide;
use serde_json::{json, Value};
use std::sync::Mutex;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM};
use windows_sys::Win32::System::Power::{
    PowerClearRequest, PowerCreateRequest, PowerRequestDisplayRequired, PowerRequestSystemRequired, PowerSetRequest,
    POWER_REQUEST_TYPE,
};
use windows_sys::Win32::System::Shutdown::LockWorkStation;
use windows_sys::Win32::System::SystemInformation::GetTickCount64;
use windows_sys::Win32::System::Threading::{POWER_REQUEST_CONTEXT_SIMPLE_STRING, REASON_CONTEXT};
use windows_sys::Win32::UI::Shell::{SHEmptyRecycleBinW, SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, FindWindowW, IsWindowVisible, SendMessageW, WM_COMMAND,
};

/// Power request handles, kept as integers so the statics are Send.
static AWAKE: Mutex<Option<usize>> = Mutex::new(None);
static SCREEN: Mutex<Option<usize>> = Mutex::new(None);

#[tauri::command(async)]
pub fn sys_status() -> Value {
    let t = stowaway_core::metrics::cpu_ticks();
    // Same units as macOS's ticks (1/100 s), so the UI's split works unchanged.
    let cpu: Vec<u64> = t.iter().map(|x| x / 100_000).collect();
    json!({
        "cpu": cpu, "uptime": unsafe { GetTickCount64() } / 1000,
        "bootDisk": std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()),
        "awake": AWAKE.lock().unwrap().is_some(), "screenOn": SCREEN.lock().unwrap().is_some(),
        "desktopIcons": desktop_icons(),
    })
}

fn request(slot: &Mutex<Option<usize>>, kind: POWER_REQUEST_TYPE, on: bool) -> Result<bool, String> {
    let mut g = slot.lock().unwrap();
    if let Some(h) = g.take() {
        // SAFETY: a handle this module created.
        unsafe {
            PowerClearRequest(h as HANDLE, kind);
            CloseHandle(h as HANDLE);
        }
    }
    if on {
        let why = wide("WinStash: Keep awake is on");
        let ctx = REASON_CONTEXT {
            Version: 0,
            Flags: POWER_REQUEST_CONTEXT_SIMPLE_STRING,
            Reason: windows_sys::Win32::System::Threading::REASON_CONTEXT_0 {
                SimpleReasonString: why.as_ptr() as *mut _,
            },
        };
        // SAFETY: the context and its string live for the call; the handle is kept until cleared.
        let h = unsafe { PowerCreateRequest(&ctx) };
        if h.is_null() || h == windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE {
            return Err("Windows didn’t accept the request.".into());
        }
        if unsafe { PowerSetRequest(h, kind) } == 0 {
            unsafe { CloseHandle(h) };
            return Err("Windows didn’t accept the request.".into());
        }
        *g = Some(h as usize);
    }
    Ok(on)
}

/// Keeps the PC from sleeping while it's on; Windows shows the reason in `powercfg /requests`.
#[tauri::command]
pub fn keep_awake(on: bool) -> Result<bool, String> {
    request(&AWAKE, PowerRequestSystemRequired, on)
}

/// Keeps the display on.
#[tauri::command]
pub fn keep_screen(on: bool) -> Result<bool, String> {
    request(&SCREEN, PowerRequestDisplayRequired, on)
}

pub fn stop_awake() {
    let _ = keep_awake(false);
    let _ = keep_screen(false);
}

/// Locks the PC, as Windows key + L does.
#[tauri::command(async)]
pub fn lock_screen() -> Result<(), String> {
    // SAFETY: no arguments.
    (unsafe { LockWorkStation() } != 0)
        .then_some(())
        .ok_or_else(|| "Windows didn’t lock. Press Windows key + L.".into())
}

/// Empties the Recycle Bin on every drive, without Windows' own confirmation (WinStash asks first).
#[tauri::command(async)]
pub fn empty_trash() -> Result<(), String> {
    // SAFETY: null window and root mean every drive.
    let r = unsafe {
        SHEmptyRecycleBinW(
            std::ptr::null_mut(),
            std::ptr::null(),
            SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND,
        )
    };
    // An already empty bin answers E_UNEXPECTED.
    (r >= 0 || r as u32 == 0x8000_FFFF)
        .then_some(())
        .ok_or_else(|| format!("Windows couldn’t empty the Recycle Bin ({r:#x})."))
}

/// The desktop's icon view (a SHELLDLL_DefView under Progman, or under a WorkerW once a slideshow ran).
fn desktop_view() -> HWND {
    unsafe extern "system" fn each(w: HWND, out: LPARAM) -> i32 {
        let v = FindWindowExW(w, std::ptr::null_mut(), wide("SHELLDLL_DefView").as_ptr(), std::ptr::null());
        if !v.is_null() {
            *(out as *mut HWND) = v;
            return 0;
        }
        1
    }
    // SAFETY: plain window lookups; the callback writes only `found`.
    unsafe {
        let progman = FindWindowW(wide("Progman").as_ptr(), std::ptr::null());
        let mut found =
            FindWindowExW(progman, std::ptr::null_mut(), wide("SHELLDLL_DefView").as_ptr(), std::ptr::null());
        if found.is_null() {
            EnumWindows(Some(each), &mut found as *mut HWND as LPARAM);
        }
        found
    }
}

fn desktop_icons() -> bool {
    let view = desktop_view();
    // SAFETY: plain window lookups.
    unsafe {
        let list = FindWindowExW(view, std::ptr::null_mut(), wide("SysListView32").as_ptr(), std::ptr::null());
        list.is_null() || IsWindowVisible(list) != 0
    }
}

/// Shows or hides the desktop icons, as the desktop's View → Show desktop icons does (Explorer remembers it).
#[tauri::command(async)]
pub fn set_desktop_icons(show: bool) -> Result<bool, String> {
    if desktop_icons() != show {
        let view = desktop_view();
        if view.is_null() {
            return Err("Windows’ desktop wasn’t found. Right-click the desktop → View → Show desktop icons.".into());
        }
        // SAFETY: the desktop's own "toggle icons" command.
        unsafe { SendMessageW(view, WM_COMMAND, 0x7402, 0) };
        std::thread::sleep(std::time::Duration::from_millis(300));
    }
    Ok(desktop_icons())
}

/// Windows asks nothing for these: the camera prompt is the webview's own, and there are no fans to control.
#[tauri::command(async)]
pub fn ask_permission(kind: String) -> Result<bool, String> {
    match kind.as_str() {
        "camera" | "finder" => Ok(true),
        "fans" => Ok(false),
        _ => Err("Unknown permission.".into()),
    }
}

#[tauri::command]
pub fn permissions_status() -> Value {
    json!({ "camera": true, "fans": false })
}
