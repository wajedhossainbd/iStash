//! Windows readings for [`super::Sampler`]: system CPU times, memory and page file, network counters and
//! per-process use, all from Win32 calls (no helper processes).

use super::{Pressure, ProcUsage, System};
use crate::procs::{app_of, win::processes};
use windows_sys::Win32::Foundation::FILETIME;
use windows_sys::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows_sys::Win32::System::Threading::GetSystemTimes;

fn ft(t: &FILETIME) -> u64 {
    (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64
}

/// [user, system, idle, nice] in 100 ns units, ordered like macOS's CPU ticks.
pub fn cpu_ticks() -> [u64; 4] {
    let z = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut idle, mut kernel, mut user) = (z, z, z);
    // SAFETY: fills three FILETIMEs.
    if unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } == 0 {
        return [0; 4];
    }
    // Kernel time includes idle time.
    [ft(&user), ft(&kernel).saturating_sub(ft(&idle)), ft(&idle), 0]
}

/// Bytes received and sent on connected hardware network adapters (Ethernet, Wi-Fi), not virtual ones.
pub fn net_bytes() -> (u64, u64) {
    let (mut rx, mut tx) = (0u64, 0u64);
    let mut t: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    // SAFETY: GetIfTable2 allocates the table, freed below; rows are read within NumEntries.
    unsafe {
        if GetIfTable2(&mut t) != 0 || t.is_null() {
            return (0, 0);
        }
        let rows = std::slice::from_raw_parts((*t).Table.as_ptr(), (*t).NumEntries as usize);
        for r in rows {
            let hardware = r.InterfaceAndOperStatusFlags._bitfield & 1 != 0;
            if hardware && r.OperStatus == 1 && matches!(r.Type, 6 | 71) {
                rx += r.InOctets;
                tx += r.OutOctets;
            }
        }
        FreeMibTable(t as *const _);
    }
    (rx, tx)
}

pub fn proc_usage() -> ProcUsage {
    processes(true).into_iter().map(|p| (p.pid as i32, (app_of(&p.path), p.cpu_ns, p.rss))).collect()
}

/// Memory load, physical memory and the page file (Windows' swap).
pub fn system() -> System {
    // SAFETY: plain struct with its length set.
    let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    unsafe { GlobalMemoryStatusEx(&mut m) };
    let load = m.dwMemoryLoad as f64;
    // The commit limit is RAM plus page files; what is committed beyond RAM in use lives in the page file.
    let swap_total = m.ullTotalPageFile.saturating_sub(m.ullTotalPhys);
    let committed = m.ullTotalPageFile.saturating_sub(m.ullAvailPageFile);
    let ram_used = m.ullTotalPhys.saturating_sub(m.ullAvailPhys);
    System {
        load1: 0.0, // Windows has no load average
        mem_total: m.ullTotalPhys,
        mem_free_pct: 100.0 - load,
        pressure: if load >= 92.0 {
            Pressure::Critical
        } else if load >= 85.0 {
            Pressure::Warn
        } else {
            Pressure::Normal
        },
        swap_used: committed.saturating_sub(ram_used).min(swap_total),
        swap_total,
        swap_dir: crate::fsx::drive_root(&std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into())),
    }
}
