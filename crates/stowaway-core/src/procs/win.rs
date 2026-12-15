//! Windows process facts for [`super`] and the metrics sampler: every process with its program path,
//! CPU time and memory, and which processes have a window on screen (the "apps").

use std::collections::{HashMap, HashSet};
use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, HWND, INVALID_HANDLE_VALUE, LPARAM};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows_sys::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindow, GetWindowTextLengthW, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, GW_OWNER,
    WM_CLOSE,
};

pub struct Process {
    pub pid: u32,
    /// Full program path when Windows lets us read it, else the program's file name.
    pub path: String,
    /// User plus kernel time, in nanoseconds.
    pub cpu_ns: u64,
    /// Working set (resident) bytes.
    pub rss: u64,
}

fn filetime(t: &FILETIME) -> u64 {
    (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64
}

fn wstr(b: &[u16]) -> String {
    String::from_utf16_lossy(&b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())])
}

/// Every running process. `usage` also reads CPU time and memory (one more call each).
pub fn processes(usage: bool) -> Vec<Process> {
    let mut out = Vec::new();
    // SAFETY: the snapshot handle is closed below; entries are plain structs with dwSize set.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return out;
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snap, &mut e) != 0;
        while more {
            if e.th32ProcessID != 0 {
                out.push(read(e.th32ProcessID, wstr(&e.szExeFile), usage));
            }
            more = Process32NextW(snap, &mut e) != 0;
        }
        CloseHandle(snap);
    }
    out
}

/// Path, CPU and memory of one process; the file name alone when it may not be opened (system processes).
unsafe fn read(pid: u32, name: String, usage: bool) -> Process {
    let mut p = Process { pid, path: name, cpu_ns: 0, rss: 0 };
    let h: HANDLE = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
    if h.is_null() {
        return p;
    }
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    if QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len) != 0 {
        p.path = String::from_utf16_lossy(&buf[..len as usize]);
    }
    if usage {
        let z = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
        let (mut c, mut x, mut k, mut u) = (z, z, z, z);
        if GetProcessTimes(h, &mut c, &mut x, &mut k, &mut u) != 0 {
            p.cpu_ns = (filetime(&k) + filetime(&u)) * 100;
        }
        let mut m: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        m.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        if K32GetProcessMemoryInfo(h, &mut m, m.cb) != 0 {
            p.rss = m.WorkingSetSize as u64;
        }
    }
    CloseHandle(h);
    p
}

/// Visible top-level windows that belong to no other window (what the taskbar shows), by process.
pub fn app_windows() -> HashMap<u32, Vec<HWND>> {
    unsafe extern "system" fn each(hwnd: HWND, ctx: LPARAM) -> i32 {
        // SAFETY: ctx is the map below, alive for the whole EnumWindows call.
        let map = &mut *(ctx as *mut HashMap<u32, Vec<HWND>>);
        if IsWindowVisible(hwnd) != 0 && GetWindow(hwnd, GW_OWNER).is_null() && GetWindowTextLengthW(hwnd) > 0 {
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            map.entry(pid).or_default().push(hwnd);
        }
        1
    }
    let mut map: HashMap<u32, Vec<HWND>> = HashMap::new();
    // SAFETY: the callback only touches `map`.
    unsafe { EnumWindows(Some(each), &mut map as *mut _ as LPARAM) };
    map
}

/// Ask a process's windows to close, as clicking their close button does (the app may offer to save).
pub fn close_windows(pid: u32, windows: &HashMap<u32, Vec<HWND>>) -> bool {
    let Some(ws) = windows.get(&pid) else { return false };
    for &w in ws {
        // SAFETY: posting a message to a window handle; a closed window just fails.
        unsafe { PostMessageW(w, WM_CLOSE, 0, 0) };
    }
    true
}

/// Process ids with a window on screen.
pub fn windowed() -> HashSet<u32> {
    app_windows().into_keys().collect()
}
