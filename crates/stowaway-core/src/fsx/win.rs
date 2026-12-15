//! Windows side of [`super`]: volume facts from the volume APIs, a plain recursive copy, and junctions.

use super::{lexists, Volume};
use crate::{Fail, Result};
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::FileTypeExt;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::{CloseHandle, GENERIC_WRITE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, GetDiskFreeSpaceExW, GetFileAttributesW, GetVolumeInformationW, GetVolumePathNameW,
    SetFileAttributesW, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, INVALID_FILE_ATTRIBUTES,
    OPEN_EXISTING,
};
use windows_sys::Win32::System::Ioctl::FSCTL_SET_REPARSE_POINT;
use windows_sys::Win32::System::IO::DeviceIoControl;

const IO_REPARSE_TAG_MOUNT_POINT: u32 = 0xA000_0003;
const FILE_READ_ONLY_VOLUME: u32 = 0x0008_0000;

fn wide(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain([0]).collect()
}

fn from_wide(b: &[u16]) -> String {
    String::from_utf16_lossy(&b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())])
}

/// The volume a path lives on. `mount` is its root (`E:\`), `dev` its serial number.
pub fn volume(path: &Path) -> Result<Volume> {
    let bad = |what: &str| Fail(format!("{}: {what}: {}", path.display(), io::Error::last_os_error()));
    let mut root = [0u16; 261];
    let mut fs = [0u16; 64];
    let (mut serial, mut flags) = (0u32, 0u32);
    let (mut free, mut total) = (0u64, 0u64);
    // SAFETY: every buffer is passed with its real length; the strings are NUL-terminated.
    unsafe {
        if GetVolumePathNameW(wide(path).as_ptr(), root.as_mut_ptr(), root.len() as u32) == 0 {
            return Err(bad("no volume"));
        }
        let r = root.as_ptr();
        if GetVolumeInformationW(
            r,
            std::ptr::null_mut(),
            0,
            &mut serial,
            std::ptr::null_mut(),
            &mut flags,
            fs.as_mut_ptr(),
            fs.len() as u32,
        ) == 0
        {
            return Err(bad("volume information"));
        }
        if GetDiskFreeSpaceExW(r, &mut free, &mut total, std::ptr::null_mut()) == 0 {
            return Err(bad("free space"));
        }
    }
    Ok(Volume {
        mount: PathBuf::from(from_wide(&root)),
        fstype: from_wide(&fs),
        readonly: flags & FILE_READ_ONLY_VOLUME != 0,
        free,
        total,
        dev: serial as u64,
    })
}

/// Copy a folder: files with their attributes and alternate streams (CopyFileEx), folders with their
/// attributes, links as links. `dst` must not exist. Nothing is ever skipped on Windows (no FIFOs or sockets
/// in folders), so the list is empty. Errors name the file they happened on.
/// shortcut: hard-linked files are copied twice (Windows has no stable file id in std); the copy still
/// verifies, it just takes more space. Permissions (ACLs) are the drive's defaults, as for any copied file.
pub fn copy_tree(src: &Path, dst: &Path) -> io::Result<Vec<PathBuf>> {
    if lexists(dst) {
        return Err(io::Error::new(io::ErrorKind::AlreadyExists, format!("{} exists", dst.display())));
    }
    copy_dir(src, dst)?;
    Ok(Vec::new())
}

fn named(p: &Path) -> impl Fn(io::Error) -> io::Error + '_ {
    move |e| io::Error::new(e.kind(), format!("{}: {e}", p.display()))
}

fn copy_dir(src: &Path, dst: &Path) -> io::Result<()> {
    std::fs::create_dir(dst).map_err(named(dst))?;
    for e in std::fs::read_dir(src).map_err(named(src))? {
        let e = e.map_err(named(src))?;
        let (s, d) = (e.path(), dst.join(e.file_name()));
        let ft = e.file_type().map_err(named(&s))?; // does not follow links
        if ft.is_symlink() {
            copy_link(&s, &d, ft.is_symlink_dir()).map_err(named(&s))?;
        } else if ft.is_dir() {
            copy_dir(&s, &d)?;
        } else {
            crate::step("copy:file");
            std::fs::copy(&s, &d).map_err(named(&s))?;
        }
    }
    copy_attributes(src, dst);
    Ok(())
}

/// A link inside the folder stays a link with the same target: a symbolic link where Windows allows this
/// user to make one, else a junction (folder links with an absolute target only).
fn copy_link(src: &Path, dst: &Path, dir: bool) -> io::Result<()> {
    let target = std::fs::read_link(src)?;
    let made = if dir {
        std::os::windows::fs::symlink_dir(&target, dst)
    } else {
        std::os::windows::fs::symlink_file(&target, dst)
    };
    match made {
        Ok(()) => Ok(()),
        Err(_) if dir && target.is_absolute() => junction(&super::read_link(src)?, dst),
        Err(e) => Err(e),
    }
}

fn copy_attributes(src: &Path, dst: &Path) {
    // SAFETY: NUL-terminated paths; a failure only leaves the default attributes.
    unsafe {
        let a = GetFileAttributesW(wide(src).as_ptr());
        if a != INVALID_FILE_ATTRIBUTES {
            SetFileAttributesW(wide(dst).as_ptr(), a);
        }
    }
}

/// Make `link` a junction to the folder `target` (absolute). A junction needs no admin rights or Developer
/// Mode, works for folders on any local drive, and programs follow it like the folder itself.
pub fn junction(target: &Path, link: &Path) -> io::Result<()> {
    if !target.is_absolute() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "a junction needs an absolute target"));
    }
    std::fs::create_dir(link)?;
    let r = set_mount_point(target, link);
    if r.is_err() {
        let _ = std::fs::remove_dir(link);
    }
    r
}

fn set_mount_point(target: &Path, link: &Path) -> io::Result<()> {
    // The NT name must use backslashes only.
    let print: Vec<u16> = target.to_string_lossy().replace('/', "\\").encode_utf16().collect();
    let sub: Vec<u16> = r"\??\".encode_utf16().chain(print.iter().copied()).collect();
    let (sub_len, print_len) = ((sub.len() * 2) as u16, (print.len() * 2) as u16);
    // REPARSE_DATA_BUFFER for a mount point: tag, data length, reserved, then the two names, each NUL-ended.
    let data_len = 8 + sub_len + 2 + print_len + 2;
    let mut buf: Vec<u8> = Vec::with_capacity(8 + data_len as usize);
    buf.extend(IO_REPARSE_TAG_MOUNT_POINT.to_le_bytes());
    buf.extend(data_len.to_le_bytes());
    buf.extend(0u16.to_le_bytes());
    for v in [0, sub_len, sub_len + 2, print_len] {
        buf.extend(v.to_le_bytes());
    }
    for c in sub.iter().chain(&[0]).chain(&print).chain(&[0]) {
        buf.extend(c.to_le_bytes());
    }
    // SAFETY: the handle is closed below; buf holds exactly the bytes we pass.
    unsafe {
        let h = CreateFileW(
            wide(link).as_ptr(),
            GENERIC_WRITE,
            0,
            std::ptr::null(),
            OPEN_EXISTING,
            FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS,
            std::ptr::null_mut(),
        );
        if h == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        let mut out = 0u32;
        let ok = DeviceIoControl(
            h,
            FSCTL_SET_REPARSE_POINT,
            buf.as_ptr().cast(),
            buf.len() as u32,
            std::ptr::null_mut(),
            0,
            &mut out,
            std::ptr::null_mut(),
        );
        let err = io::Error::last_os_error();
        CloseHandle(h);
        if ok == 0 {
            return Err(err);
        }
    }
    Ok(())
}

/// Clear the read-only attribute under `p` so a verified original can be deleted; never follows links.
pub fn unprotect(p: &Path) -> io::Result<()> {
    let m = p.symlink_metadata()?;
    if m.file_type().is_symlink() {
        return Ok(());
    }
    let mut perms = m.permissions();
    if perms.readonly() {
        #[allow(clippy::permissions_set_readonly_false)] // Windows: clears the attribute, nothing else
        perms.set_readonly(false);
        std::fs::set_permissions(p, perms)?;
    }
    if m.is_dir() {
        for e in std::fs::read_dir(p)? {
            unprotect(&e?.path())?;
        }
    }
    Ok(())
}
