//! Open at login on Windows: WinStash's entry in the user's Run key, the list Settings → Apps → Startup and
//! Task Manager's Startup tab show, where it can also be turned off.

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Where Settings and Task Manager record that the user switched a Run entry off.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const NAME: &str = "WinStash";

fn exe() -> Option<String> {
    std::env::current_exe().ok().map(|p| format!("\"{}\"", p.display()))
}

/// Switched off in Settings or Task Manager: the entry stays, its first byte says disabled (odd numbers are off).
fn disabled_by_user() -> bool {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_BINARY};
    let mut b = [0u8; 12];
    let mut n = b.len() as u32;
    // SAFETY: a 12-byte buffer for the binary value.
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            crate::win::wide(APPROVED).as_ptr(),
            crate::win::wide(NAME).as_ptr(),
            RRF_RT_REG_BINARY,
            std::ptr::null_mut(),
            b.as_mut_ptr() as *mut _,
            &mut n,
        )
    };
    r == 0 && b[0] & 1 == 1
}

/// "on", "off", or "approve" when the user switched it off in Settings (only they can switch it back on there).
#[tauri::command]
pub fn login_status() -> &'static str {
    match crate::win::reg_string(RUN, NAME) {
        Some(v) if Some(&v) == exe().as_ref() && disabled_by_user() => "approve",
        Some(v) if Some(&v) == exe().as_ref() => "on",
        _ => "off",
    }
}

#[tauri::command]
pub fn set_login(on: bool) -> Result<&'static str, String> {
    let done = if on {
        exe().is_some_and(|e| crate::win::set_reg_string(RUN, NAME, &e))
    } else {
        crate::win::delete_reg(RUN, NAME)
    };
    if !done {
        return Err("Windows didn’t change the startup entry. Nothing was changed.".into());
    }
    Ok(login_status())
}
