//! Drives on Windows: every drive letter except the system drive (a second internal disk is a fine place for app
//! data too), each drive's read/write counters, and "Safely Remove" for the drive WinStash is asked to eject.

use crate::win::wide;
use serde_json::{json, Value};
use std::collections::HashMap;
use stowaway_core::fsx;
use windows_sys::core::GUID;
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Get_Parent, CM_Request_Device_EjectW, SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces,
    SetupDiGetClassDevsW, SetupDiGetDeviceInterfaceDetailW, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT,
    SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W, SP_DEVINFO_DATA,
};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW, FILE_SHARE_READ, FILE_SHARE_WRITE,
    OPEN_EXISTING,
};
use windows_sys::Win32::System::Ioctl::{
    DISK_PERFORMANCE, GUID_DEVINTERFACE_DISK, IOCTL_DISK_PERFORMANCE, IOCTL_STORAGE_GET_DEVICE_NUMBER,
    IOCTL_STORAGE_QUERY_PROPERTY, STORAGE_DEVICE_DESCRIPTOR, STORAGE_DEVICE_NUMBER, STORAGE_PROPERTY_QUERY,
};
use windows_sys::Win32::System::IO::DeviceIoControl;

const DRIVE_REMOVABLE: u32 = 2;
const DRIVE_FIXED: u32 = 3;

/// Open a volume (`\\.\E:`) or disk device for queries only; needs no admin rights.
fn open(path: &str) -> Option<HANDLE> {
    // SAFETY: NUL-terminated path; the caller closes the handle.
    let h = unsafe {
        CreateFileW(
            wide(path).as_ptr(),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            std::ptr::null(),
            OPEN_EXISTING,
            0,
            std::ptr::null_mut(),
        )
    };
    (h != INVALID_HANDLE_VALUE && !h.is_null()).then_some(h)
}

/// One fixed-size answer to a device query.
fn query<T>(h: HANDLE, code: u32, input: Option<&[u8]>) -> Option<T> {
    let mut out: T = unsafe { std::mem::zeroed() };
    let mut n = 0u32;
    let (ip, il) = input.map_or((std::ptr::null(), 0), |i| (i.as_ptr().cast(), i.len() as u32));
    // SAFETY: `out` is a plain struct of the size passed.
    let ok = unsafe {
        DeviceIoControl(
            h,
            code,
            ip,
            il,
            (&mut out as *mut T).cast(),
            std::mem::size_of::<T>() as u32,
            &mut n,
            std::ptr::null_mut(),
        )
    };
    (ok != 0).then_some(out)
}

fn letters() -> Vec<String> {
    // SAFETY: no arguments; a bit per drive letter.
    let mask = unsafe { GetLogicalDrives() };
    (0..26).filter(|i| mask & (1 << i) != 0).map(|i| format!("{}:", (b'A' + i as u8) as char)).collect()
}

fn system() -> String {
    std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()).to_uppercase()
}

fn bus(letter: &str) -> &'static str {
    let Some(h) = open(&format!(r"\\.\{letter}")) else { return "" };
    let q = STORAGE_PROPERTY_QUERY { PropertyId: 0, QueryType: 0, AdditionalParameters: [0] }; // device, standard
                                                                                               // SAFETY: the query is passed as its bytes.
    let bytes = unsafe {
        std::slice::from_raw_parts((&q as *const STORAGE_PROPERTY_QUERY).cast::<u8>(), std::mem::size_of_val(&q))
    };
    let d: Option<STORAGE_DEVICE_DESCRIPTOR> = query(h, IOCTL_STORAGE_QUERY_PROPERTY, Some(bytes));
    unsafe { CloseHandle(h) };
    match d.map(|d| d.BusType) {
        Some(7) => "USB",
        Some(17) => "NVMe",
        Some(11) => "SATA",
        Some(12) => "SD card",
        Some(15) => "Virtual disk",
        Some(1) | Some(10) => "SCSI",
        Some(3) => "ATA",
        _ => "",
    }
}

/// Every drive but the system drive: removable ones and fixed ones (external SSDs often report fixed).
pub fn volumes() -> Vec<Value> {
    let sys = system();
    letters()
        .into_iter()
        .filter(|l| *l != sys)
        .filter_map(|l| {
            let root = fsx::drive_root(&l);
            // SAFETY: NUL-terminated root path.
            let t = unsafe { GetDriveTypeW(wide(&root.to_string_lossy()).as_ptr()) };
            if t != DRIVE_REMOVABLE && t != DRIVE_FIXED {
                return None; // network, CD, RAM disks
            }
            let v = fsx::volume(&root).ok()?;
            let mut label = [0u16; 261];
            // SAFETY: the label buffer is passed with its length.
            unsafe {
                GetVolumeInformationW(
                    wide(&root.to_string_lossy()).as_ptr(),
                    label.as_mut_ptr(),
                    label.len() as u32,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    0,
                )
            };
            let label = String::from_utf16_lossy(&label[..label.iter().position(|&c| c == 0).unwrap_or(0)]);
            let shown = if label.is_empty() { format!("Local Disk ({l})") } else { format!("{label} ({l})") };
            Some(json!({
                "id": format!("{:08X}", v.dev), "name": l, "label": shown, "format": v.fstype, "bus": bus(&l),
                "total": v.total, "free": v.free, "writable": !v.readonly, "disk": l,
            }))
        })
        .collect()
}

/// Bytes read and written since boot per drive letter (and the system drive), from the disk performance counters.
pub fn disk_io() -> HashMap<String, [u64; 2]> {
    letters()
        .into_iter()
        .filter_map(|l| {
            let h = open(&format!(r"\\.\{l}"))?;
            let p: Option<DISK_PERFORMANCE> = query(h, IOCTL_DISK_PERFORMANCE, None);
            unsafe { CloseHandle(h) };
            p.map(|p| (l, [p.BytesRead.max(0) as u64, p.BytesWritten.max(0) as u64]))
        })
        .collect()
}

/// The disk device a drive letter lives on, as Device Manager knows it (its parent is what gets removed).
fn disk_devinst(letter: &str) -> Option<u32> {
    let h = open(&format!(r"\\.\{letter}"))?;
    let want: Option<STORAGE_DEVICE_NUMBER> = query(h, IOCTL_STORAGE_GET_DEVICE_NUMBER, None);
    unsafe { CloseHandle(h) };
    let want = want?;
    let guid: GUID = GUID_DEVINTERFACE_DISK;
    // SAFETY: SetupAPI enumeration; the list is destroyed before returning, buffers are sized as asked.
    unsafe {
        let set =
            SetupDiGetClassDevsW(&guid, std::ptr::null(), std::ptr::null_mut(), DIGCF_PRESENT | DIGCF_DEVICEINTERFACE);
        if set == -1 {
            return None;
        }
        let mut found = None;
        for i in 0.. {
            let mut ifd: SP_DEVICE_INTERFACE_DATA = std::mem::zeroed();
            ifd.cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32;
            if SetupDiEnumDeviceInterfaces(set, std::ptr::null(), &guid, i, &mut ifd) == 0 {
                break;
            }
            let mut need = 0u32;
            SetupDiGetDeviceInterfaceDetailW(set, &ifd, std::ptr::null_mut(), 0, &mut need, std::ptr::null_mut());
            let mut buf = vec![0u64; (need as usize).div_ceil(8) + 1];
            let detail = buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            (*detail).cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            let mut dev: SP_DEVINFO_DATA = std::mem::zeroed();
            dev.cbSize = std::mem::size_of::<SP_DEVINFO_DATA>() as u32;
            if SetupDiGetDeviceInterfaceDetailW(set, &ifd, detail, need, std::ptr::null_mut(), &mut dev) == 0 {
                continue;
            }
            let p = std::ptr::addr_of!((*detail).DevicePath) as *const u16;
            let mut n = 0;
            while *p.add(n) != 0 {
                n += 1;
            }
            let path = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
            let Some(dh) = open(&path) else { continue };
            let num: Option<STORAGE_DEVICE_NUMBER> = query(dh, IOCTL_STORAGE_GET_DEVICE_NUMBER, None);
            CloseHandle(dh);
            if num.is_some_and(|d| d.DeviceType == want.DeviceType && d.DeviceNumber == want.DeviceNumber) {
                found = Some(dev.DevInst);
                break;
            }
        }
        SetupDiDestroyDeviceInfoList(set);
        found
    }
}

/// Safely Remove the device holding `letter`, as the notification-area icon does. Windows refuses while any
/// program has a file open on it, and names the reason.
pub fn eject(letter: &str) -> Result<(), String> {
    if letter.eq_ignore_ascii_case(&system()) {
        return Err("That is Windows’ own drive.".into());
    }
    let dev = disk_devinst(letter).ok_or_else(|| format!("Windows couldn’t find the device for {letter}."))?;
    let mut parent = 0u32;
    let mut veto = 0i32;
    let mut why = [0u16; 260];
    // SAFETY: plain config-manager calls with owned buffers.
    unsafe {
        // Removing the disk's parent (the USB or Thunderbolt port device) is what Safely Remove does.
        let target = if CM_Get_Parent(&mut parent, dev, 0) == 0 { parent } else { dev };
        let r = CM_Request_Device_EjectW(target, &mut veto, why.as_mut_ptr(), why.len() as u32, 0);
        if r == 0 && veto == 0 {
            return Ok(());
        }
    }
    Err(format!(
        "Windows couldn’t eject {letter}: a program still has files open on it. Close it and try again. Nothing was changed."
    ))
}
