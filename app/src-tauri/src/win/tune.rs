//! Windows parts of Focus and Free memory. Windows lets an app lower another app's priority and trim its
//! working set (unused pages go to the standby list, still in RAM, so nothing is lost or slowed for long).

use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::System::ProcessStatus::K32EmptyWorkingSet;
use windows_sys::Win32::System::Threading::{
    OpenProcess, SetPriorityClass, BELOW_NORMAL_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_SET_INFORMATION, PROCESS_SET_QUOTA,
};

/// "-b": below normal priority (Focus on); "-B": back to normal.
pub fn policy(flag: &str, pid: i32) -> bool {
    let class = if flag == "-b" { BELOW_NORMAL_PRIORITY_CLASS } else { NORMAL_PRIORITY_CLASS };
    // SAFETY: the handle is closed below.
    unsafe {
        let h = OpenProcess(PROCESS_SET_INFORMATION, 0, pid as u32);
        if h.is_null() {
            return false;
        }
        let ok = SetPriorityClass(h, class) != 0;
        CloseHandle(h);
        ok
    }
}

/// Trims the working set of every process Windows lets us, returning how many.
pub fn trim_all() -> usize {
    stowaway_core::procs::process_table()
        .iter()
        .filter(|p| {
            // SAFETY: the handle is closed below.
            unsafe {
                let h = OpenProcess(PROCESS_SET_QUOTA | PROCESS_QUERY_LIMITED_INFORMATION, 0, p.pid as u32);
                if h.is_null() {
                    return false;
                }
                let ok = K32EmptyWorkingSet(h) != 0;
                CloseHandle(h);
                ok
            }
        })
        .count()
}
