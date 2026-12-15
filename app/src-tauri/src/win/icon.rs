//! A program's real icon as PNG, read from its .exe through the shell (as Explorer shows it).

use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetObjectW, BITMAP, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    DIB_RGB_COLORS,
};
use windows_sys::Win32::UI::Shell::{SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON};
use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, ICONINFO};

/// PNG of the icon of the program at `path` (32 px, the shell's large icon); `_px` is the macOS size hint.
pub fn png(path: &str, _px: isize) -> Option<Vec<u8>> {
    // SAFETY: Win32 calls with owned buffers; every handle made here is released before returning.
    unsafe {
        let mut fi: SHFILEINFOW = std::mem::zeroed();
        let w = crate::win::wide(path);
        if SHGetFileInfoW(
            w.as_ptr(),
            0,
            &mut fi,
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        ) == 0
            || fi.hIcon.is_null()
        {
            return None;
        }
        let mut ii: ICONINFO = std::mem::zeroed();
        let got = GetIconInfo(fi.hIcon, &mut ii) != 0;
        DestroyIcon(fi.hIcon);
        if !got {
            return None;
        }
        let mut bm: BITMAP = std::mem::zeroed();
        GetObjectW(ii.hbmColor, std::mem::size_of::<BITMAP>() as i32, &mut bm as *mut _ as *mut _);
        let (wd, ht) = (bm.bmWidth, bm.bmHeight);
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: wd,
            biHeight: -ht, // top-down rows
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..std::mem::zeroed()
        };
        let mut px = vec![0u8; (wd * ht * 4).max(0) as usize];
        let dc = CreateCompatibleDC(std::ptr::null_mut());
        let rows = GetDIBits(dc, ii.hbmColor, 0, ht as u32, px.as_mut_ptr().cast(), &mut info, DIB_RGB_COLORS);
        DeleteDC(dc);
        DeleteObject(ii.hbmColor);
        DeleteObject(ii.hbmMask);
        if rows == 0 || wd <= 0 {
            return None;
        }
        // BGRA to RGBA. Old icons without alpha come out fully transparent; make them opaque.
        let has_alpha = px.chunks(4).any(|c| c[3] != 0);
        for c in px.chunks_mut(4) {
            c.swap(0, 2);
            if !has_alpha {
                c[3] = 255;
            }
        }
        let mut out = Vec::new();
        let mut enc = png::Encoder::new(&mut out, wd as u32, ht as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().ok()?.write_image_data(&px).ok()?;
        Some(out)
    }
}
