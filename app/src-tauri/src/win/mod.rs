//! WinStash: small Windows helpers the shell's modules share (hidden helper processes, dialogs, the registry).

use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use windows_sys::Win32::System::Registry::{
    RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_DWORD, REG_SZ, RRF_RT_REG_DWORD,
    RRF_RT_REG_SZ,
};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    MessageBoxW, IDYES, MB_ICONWARNING, MB_SETFOREGROUND, MB_TOPMOST, MB_YESNO, SW_SHOWNORMAL,
};

/// A helper program that never flashes a console window.
pub fn cmd(program: &str) -> Command {
    let mut c = Command::new(program);
    c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    c
}

pub fn wide(s: &str) -> Vec<u16> {
    std::ffi::OsStr::new(s).encode_wide().chain([0]).collect()
}

/// `C:\`, where Windows and its page file live.
pub fn system_drive() -> PathBuf {
    stowaway_core::fsx::drive_root(&std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()))
}

/// A Yes/No warning in front of everything; true when the user picked Yes.
pub fn ask(title: &str, body: &str) -> bool {
    // SAFETY: NUL-terminated strings; no owner window.
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            wide(body).as_ptr(),
            wide(title).as_ptr(),
            MB_YESNO | MB_ICONWARNING | MB_TOPMOST | MB_SETFOREGROUND,
        ) == IDYES
    }
}

/// Opens a file, folder, program or `ms-settings:` page the way double-clicking it would.
pub fn open(target: &str) -> bool {
    // SAFETY: NUL-terminated strings; ShellExecuteW returns a value above 32 on success.
    unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            wide("open").as_ptr(),
            wide(target).as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        ) as isize
            > 32
    }
}

pub fn reg_dword(key: &str, name: &str) -> Option<u32> {
    let (mut v, mut n) = (0u32, 4u32);
    // SAFETY: a 4-byte buffer for a DWORD value.
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(key).as_ptr(),
            wide(name).as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            &mut v as *mut u32 as *mut _,
            &mut n,
        )
    };
    (r == 0).then_some(v)
}

pub fn set_reg_dword(key: &str, name: &str, v: u32) -> bool {
    // SAFETY: 4 bytes of data for a DWORD.
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            wide(key).as_ptr(),
            wide(name).as_ptr(),
            REG_DWORD,
            &v as *const u32 as *const _,
            4,
        ) == 0
    }
}

pub fn reg_string(key: &str, name: &str) -> Option<String> {
    let mut buf = [0u16; 2048];
    let mut n = (buf.len() * 2) as u32;
    // SAFETY: the buffer's size in bytes is passed in n.
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(key).as_ptr(),
            wide(name).as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr() as *mut _,
            &mut n,
        )
    };
    (r == 0).then(|| String::from_utf16_lossy(&buf[..(n as usize / 2).saturating_sub(1)]))
}

pub fn set_reg_string(key: &str, name: &str, v: &str) -> bool {
    let w = wide(v);
    // SAFETY: the string with its NUL, size in bytes.
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            wide(key).as_ptr(),
            wide(name).as_ptr(),
            REG_SZ,
            w.as_ptr() as *const _,
            (w.len() * 2) as u32,
        ) == 0
    }
}

pub fn delete_reg(key: &str, name: &str) -> bool {
    // SAFETY: NUL-terminated names.
    let r = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(name).as_ptr()) };
    r == 0 || r == 2 // ERROR_FILE_NOT_FOUND: already gone
}
pub mod drives;
pub mod mem;
pub mod net;
pub mod tune;
