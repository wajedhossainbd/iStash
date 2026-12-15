//! Phone unlock (Fingit) on Windows: not yet. Fingit's Windows side (a service and a credential provider) is being
//! built in Fingit's own repository; until it ships, WinStash reports it as unavailable and installs nothing.

use serde_json::{json, Value};

#[tauri::command]
pub fn fingit_status() -> Value {
    json!({ "installed": false, "running": false, "apkQr": "", "available": false })
}

#[tauri::command(async)]
pub fn fingit_action(_action: String) -> Result<(), String> {
    Err("Phone unlock isn’t available on Windows yet.".into())
}

#[tauri::command(async)]
pub fn fingit_pair_start(_password: String) -> Result<String, String> {
    Err("Phone unlock isn’t available on Windows yet.".into())
}

#[tauri::command(async)]
pub fn fingit_pair_wait() -> Result<String, String> {
    Err("Phone unlock isn’t available on Windows yet.".into())
}

#[tauri::command(async)]
pub fn fingit_pair_cancel() {}
