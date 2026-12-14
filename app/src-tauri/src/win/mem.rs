//! Windows twins of mem.rs's macOS readings: memory in use, free memory, cores, an app's program and Quit.

use std::collections::HashSet;
use stowaway_core::procs;
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

fn status() -> MEMORYSTATUSEX {
    // SAFETY: plain struct with its length set.
    let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    unsafe { GlobalMemoryStatusEx(&mut m) };
    m
}

/// (in use, compressed): Task Manager's "In use". Windows compresses memory too but reports it only per process.
pub fn vm_used() -> (u64, u64) {
    let m = status();
    (m.ullTotalPhys.saturating_sub(m.ullAvailPhys), 0)
}

/// Memory available right now, for measuring what freeing memory gave back.
pub fn free_bytes() -> u64 {
    status().ullAvailPhys
}

/// The sampler reads every process Windows lets it open; nothing else to add.
pub fn system_busy() -> Vec<(String, f64, u64)> {
    Vec::new()
}

pub fn cores() -> String {
    format!("{} logical cores", std::thread::available_parallelism().map_or(1, |n| n.get()))
}

/// The program behind an app name (as the sampler names it), so the UI can show its icon and offer Quit.
pub fn bundle(name: &str) -> Option<String> {
    procs::process_table().into_iter().map(|p| p.cmd).find(|c| c.contains('\\') && procs::app_of(c) == name)
}

/// Asks every window of the program at `path` to close, as their close buttons do (the app may ask to save).
pub fn quit_app(path: String) -> Result<(), String> {
    if !path.to_lowercase().ends_with(".exe") {
        return Err("not a program".into());
    }
    let windows = stowaway_core::procs::win_windows();
    let pids: HashSet<u32> = procs::process_table()
        .iter()
        .filter(|p| p.cmd.eq_ignore_ascii_case(&path))
        .map(|p| p.pid as u32)
        .collect();
    let asked = pids.iter().filter(|pid| stowaway_core::procs::win_close(**pid, &windows)).count();
    (asked > 0).then_some(()).ok_or_else(|| "That app has no open window to close. Close it from the taskbar.".into())
}
