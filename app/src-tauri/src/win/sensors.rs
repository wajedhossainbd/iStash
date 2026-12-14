//! Fans and temperatures on Windows: not shown. Windows gives ordinary apps no fan control, and temperatures only
//! through vendor drivers or admin-only WMI classes, so the Sensors card stays hidden rather than guess.

use serde_json::{json, Value};

#[tauri::command(async)]
pub fn sensors() -> Value {
    json!({ "fans": [], "cpu": null, "gpu": null, "sensors": [] })
}

pub fn fan_ready() -> bool {
    false
}

#[tauri::command(async)]
pub fn set_fan(_mode: String, _rpm: Option<u32>) -> Result<(), String> {
    Err("Fan control isn’t available on Windows. Use your PC maker’s app for it.".into())
}
