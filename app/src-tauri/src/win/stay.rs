//! Windows: nothing to install. Closing the window hides WinStash to the notification area (main.rs), and Windows
//! never asks an app before logging out the way macOS's Quit does.

pub static REAL_QUIT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn install(_app: &tauri::AppHandle) {}
