//! Windows twins of mem.rs's macOS readings: memory in use, free memory, cores, an app's program and Quit.

use std::collections::{HashMap, HashSet};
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

/// The program behind an app name (as the sampler names it), so the UI can show its icon and offer Quit. Reads the
/// process list once for all names: a read opens every process, and one per name kept a core a quarter busy.
pub fn bundles() -> impl Fn(&str) -> Option<String> {
    let mut paths: HashMap<String, String> = HashMap::new();
    for p in procs::process_table().into_iter().filter(|p| p.cmd.contains('\\')) {
        paths.entry(procs::app_of(&p.cmd)).or_insert(p.cmd);
    }
    move |name| paths.get(name).cloned()
}

/// Asks every window of the program at `path` to close, as their close buttons do (the app may ask to save).
pub fn quit_app(path: String) -> Result<(), String> {
    if !path.to_lowercase().ends_with(".exe") {
        return Err("not a program".into());
    }
    let windows = stowaway_core::procs::win_windows();
    let pids: HashSet<u32> =
        procs::process_table().iter().filter(|p| p.cmd.eq_ignore_ascii_case(&path)).map(|p| p.pid as u32).collect();
    let asked = pids.iter().filter(|pid| stowaway_core::procs::win_close(**pid, &windows)).count();
    (asked > 0).then_some(()).ok_or_else(|| "That app has no open window to close. Close it from the taskbar.".into())
}
