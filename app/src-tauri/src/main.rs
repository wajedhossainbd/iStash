// iStash app shell: the window, the menu-bar popover and a View > Appearance menu. All data goes through
// app/ui/src/api.ts (the agent socket after integration); this process only hosts the UI.
// The same shell builds WinStash on Windows: modules with a Windows twin under src/win/ are swapped in by path,
// the rest choose per system inside. macOS behaviour is unchanged.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod addons;
mod away;
mod engine;
#[cfg_attr(windows, path = "win/fingit.rs")]
mod fingit;
#[cfg_attr(windows, path = "win/icon.rs")]
mod icon;
mod island;
#[cfg_attr(windows, path = "win/login.rs")]
mod login;
mod mem;
mod net;
#[cfg_attr(windows, path = "win/quick.rs")]
mod quick;
#[cfg_attr(windows, path = "win/sensors.rs")]
mod sensors;
#[cfg_attr(windows, path = "win/stay.rs")]
mod stay;
mod tune;
mod widget;
#[cfg(windows)]
pub mod win;

use std::path::Path;
#[cfg(not(windows))]
use std::process::Command;
use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, MenuItemKind, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, RunEvent, WindowEvent, Wry};
use tauri_plugin_window_state::StateFlags;

/// The app's name: iStash on macOS, WinStash on Windows.
const APP: &str = if cfg!(windows) { "WinStash" } else { "iStash" };
/// The popover's width in points; the UI sizes its height (native.ts `fitPopover`).
const POP_W: f64 = 380.0;
const THEMES: [(&str, &str); 3] = [("system", "System"), ("light", "Light"), ("dark", "Dark")];

/// PNG of an app's real icon, read from its bundle. Only `.app` bundles; never sandbox containers.
#[tauri::command]
fn app_icon(path: String) -> Result<tauri::ipc::Response, String> {
    let app = if cfg!(windows) {
        path.to_lowercase().ends_with(".exe") && Path::new(&path).is_file()
    } else {
        path.ends_with(".app") && Path::new(&path).is_dir()
    };
    if !app {
        return Err("not an app bundle".into());
    }
    icon::png(&path, 56).map(tauri::ipc::Response::new).ok_or_else(|| "no icon".into())
}

/// Posts a macOS notification. The text goes in as arguments, never into the script itself.
#[tauri::command]
fn notify(title: String, body: String, kind: Option<String>) -> Result<(), String> {
    island::notify(&title, &body, kind.as_deref().unwrap_or("info"));
    Ok(())
}

/// Opens one of a fixed set of places, so a "fix" button in an error state does something real.
#[cfg(windows)]
#[tauri::command]
fn open_target(target: &str) -> Result<(), String> {
    let journal = stowaway_core::journal::Journal::for_home(&stowaway_core::rules::home_dir()).path;
    let place = match target {
        "login-items" => "ms-settings:startupapps".to_string(),
        "privacy" => "ms-settings:privacy".to_string(),
        "network" => "ms-settings:network-status".to_string(),
        "accessibility" => "ms-settings:easeofaccess".to_string(),
        "disk-utility" => "diskmgmt.msc".to_string(),
        "system-settings" => "ms-settings:".to_string(),
        "activity-monitor" => "taskmgr.exe".to_string(),
        "system-information" => "msinfo32.exe".to_string(),
        "winstash-setup" => "https://github.com/wajedhossainbd/iStash/releases/latest/download/WinStash-setup.exe".to_string(),
        "journal" if journal.exists() => {
            // Explorer opens with the journal selected.
            let ok = win::cmd("explorer.exe").arg(format!("/select,{}", journal.display())).spawn().is_ok();
            return ok.then_some(()).ok_or_else(|| "Windows couldn’t open it.".into());
        }
        "journal" => return Err("There is no journal yet. It is created with the first move.".into()),
        _ => return Err(format!("unknown target {target}")),
    };
    win::open(&place).then_some(()).ok_or_else(|| "Windows couldn’t open it.".into())
}

#[cfg(not(windows))]
#[tauri::command]
fn open_target(target: &str) -> Result<(), String> {
    let home = std::env::var("HOME").map_err(|e| e.to_string())?;
    let journal = format!("{home}/Library/Application Support/Stowaway/journal.jsonl");
    let args: Vec<&str> = match target {
        "login-items" => vec!["x-apple.systempreferences:com.apple.LoginItems-Settings.extension"],
        "privacy" => vec!["x-apple.systempreferences:com.apple.preference.security?Privacy_FilesAndFolders"],
        "accessibility" => vec!["x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"],
        "screen-recording" => vec!["x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture"],
        "disk-utility" => vec!["-b", "com.apple.DiskUtility"],
        "system-settings" => vec!["-b", "com.apple.systempreferences"],
        "activity-monitor" => vec!["-b", "com.apple.ActivityMonitor"],
        "system-information" => vec!["-b", "com.apple.SystemProfiler"],
        "journal" if Path::new(&journal).exists() => vec!["-R", &journal],
        "journal" => return Err("There is no journal yet. It is created with the first move.".into()),
        _ => return Err(format!("unknown target {target}")),
    };
    let ok = Command::new("/usr/bin/open").args(&args).status().map_err(|e| e.to_string())?.success();
    ok.then_some(()).ok_or_else(|| "macOS couldn’t open it.".into())
}

/// External volumes as macOS reports them, read only: `diskutil info` on each mount in /Volumes. Never writes.
#[cfg(windows)]
#[tauri::command(async)]
fn volumes() -> Vec<serde_json::Value> {
    win::drives::volumes()
}

#[cfg(windows)]
#[tauri::command(async)]
fn disk_io() -> std::collections::HashMap<String, [u64; 2]> {
    win::drives::disk_io()
}

#[cfg(not(windows))]
#[tauri::command(async)]
fn volumes() -> Vec<serde_json::Value> {
    let Ok(dir) = std::fs::read_dir("/Volumes") else { return vec![] };
    dir.flatten()
        .filter_map(|e| {
            let out = Command::new("/usr/sbin/diskutil").arg("info").arg("-plist").arg(e.path()).output().ok()?;
            let d = plist::Value::from_reader_xml(&out.stdout[..]).ok()?.into_dictionary()?;
            let s = |k: &str| d.get(k).and_then(|v| v.as_string()).unwrap_or("").to_string();
            let n = |k: &str| d.get(k).and_then(|v| v.as_unsigned_integer()).unwrap_or(0);
            let b = |k: &str| d.get(k).and_then(|v| v.as_boolean()).unwrap_or(false);
            // The boot volume shows up here as a symlink to /; it is "This Mac", not a drive.
            if b("Internal") || s("MountPoint") == "/" {
                return None;
            }
            // An opened installer (.dmg) is a read-only disk image, not a drive: iStash's own DMG showed up as one.
            if s("BusProtocol") == "Disk Image" && !b("WritableVolume") {
                return None;
            }
            // APFS reports FreeSpace 0 and puts the real figure on the container.
            let free = if n("APFSContainerFree") > 0 { n("APFSContainerFree") } else { n("FreeSpace") };
            Some(serde_json::json!({
                "id": s("VolumeUUID"), "name": s("VolumeName"), "format": s("FilesystemUserVisibleName"),
                "bus": s("BusProtocol"), "total": n("TotalSize"), "free": free, "writable": b("WritableVolume"),
                "disk": s("ParentWholeDisk"),
            }))
        })
        .collect()
}

/// Bytes read and written since boot, per whole disk ("disk9" -> [read, written]), from the storage drivers'
/// counters. The UI turns two readings into speeds.
#[cfg(not(windows))]
#[tauri::command(async)]
fn disk_io() -> std::collections::HashMap<String, [u64; 2]> {
    let out = Command::new("/usr/sbin/ioreg")
        .args(["-r", "-c", "IOBlockStorageDriver", "-l", "-w0"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    parse_io(&out)
}

#[cfg_attr(windows, allow(dead_code))]
fn parse_io(text: &str) -> std::collections::HashMap<String, [u64; 2]> {
    let num = |line: &str, key: &str| {
        line.split(key)
            .nth(1)
            .map(|r| r.chars().take_while(|c| c.is_ascii_digit()).collect::<String>())
            .and_then(|d| d.parse::<u64>().ok())
    };
    let mut map = std::collections::HashMap::new();
    let mut pending: Option<[u64; 2]> = None;
    for line in text.lines() {
        if let (Some(r), Some(w)) = (num(line, "\"Bytes (Read)\"="), num(line, "\"Bytes (Write)\"=")) {
            pending = Some([r, w]);
        } else if let Some(name) = line.split("\"BSD Name\" = \"").nth(1).map(|r| r.trim_end_matches('"')) {
            // The first disk under a driver is the whole disk its counters belong to.
            if let Some(io) = pending.take() {
                map.insert(name.to_string(), io);
            }
        }
    }
    map
}

#[cfg(test)]
mod io_tests {
    #[test]
    fn reads_driver_counters() {
        let t = "  |   \"Statistics\" = {\"Bytes (Read)\"=500,\"Bytes (Write)\"=70,\"Errors (Read)\"=0}\n  |   \"BSD Name\" = \"disk9\"\n  \"BSD Name\" = \"disk9s1\"\n";
        assert_eq!(super::parse_io(t).get("disk9"), Some(&[500, 70]));
        assert_eq!(super::parse_io(t).len(), 1);
    }
}

/// Keeps the View > Appearance checkmarks in step with the saved setting.
#[tauri::command]
fn appearance_checked(app: AppHandle, theme: String) {
    if let Some(menu) = app.menu() {
        for (id, _) in THEMES {
            if let Some(MenuItemKind::Check(c)) = menu.get(&format!("appearance:{id}")) {
                let _ = c.set_checked(id == theme);
            }
        }
    }
}

#[cfg_attr(windows, allow(dead_code))]
fn menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let menu = Menu::default(app)?;
    let items: Vec<CheckMenuItem<Wry>> = THEMES
        .iter()
        .map(|(id, label)| {
            CheckMenuItem::with_id(app, format!("appearance:{id}"), *label, true, *id == "system", None::<&str>)
        })
        .collect::<tauri::Result<_>>()?;
    let refs: Vec<&dyn tauri::menu::IsMenuItem<Wry>> = items.iter().map(|i| i as _).collect();
    let appearance = Submenu::with_items(app, "Appearance", true, &refs)?;
    let view = menu.items()?.into_iter().find_map(|i| match i {
        MenuItemKind::Submenu(s) if s.text().ok().as_deref() == Some("View") => Some(s),
        _ => None,
    });
    match view {
        Some(v) => {
            v.prepend(&PredefinedMenuItem::separator(app)?)?;
            v.prepend(&appearance)?;
        }
        None => menu.append(&Submenu::with_items(app, "View", true, &[&appearance])?)?,
    }
    Ok(menu)
}

pub(crate) fn to_menu_bar(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.hide();
    }
    #[cfg(target_os = "macos")]
    let _ = app.set_activation_policy(tauri::ActivationPolicy::Accessory);
}

fn show_main(app: &AppHandle) {
    // Back in the Dock while the window is open.
    #[cfg(target_os = "macos")]
    let _ = app.set_activation_policy(tauri::ActivationPolicy::Regular);
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn main() {
    // The setuid fan helper is a copy of this binary: as root it does fan control and nothing else.
    #[cfg(not(windows))]
    let args: Vec<String> = std::env::args().skip(1).collect();
    // SAFETY: geteuid has no preconditions.
    #[cfg(not(windows))]
    let root = unsafe { libc::geteuid() } == 0;
    #[cfg(not(windows))]
    if root || args.first().map(String::as_str) == Some("--fan") {
        std::process::exit(if args.first().map(String::as_str) == Some("--fan") && root {
            sensors::fan_cli(&args[1..])
        } else {
            1
        });
    }

    // A move runs as this binary with --engine, so Stop can end it and recovery can undo it.
    if let Some(code) = engine::child(&std::env::args().collect::<Vec<_>>()) {
        std::process::exit(code);
    }
    let builder = tauri::Builder::default();
    #[cfg(windows)]
    let builder = builder
        // First, so a second start only shows the open window (macOS does this by itself).
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show_main(app)))
        .plugin(tauri_plugin_notification::init());
    builder
        // Size and position only: closing hides the window, and a remembered "hidden" would launch with no window.
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_denylist(&["popover", "widget", "island", "camera"])
                .with_state_flags(
                    StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED | StateFlags::FULLSCREEN,
                )
                .build(),
        )
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .invoke_handler(tauri::generate_handler![
            island::island_hide,
            island::set_island,
            island::open_camera,
            island::camera_status,
            quick::ask_permission,
            quick::permissions_status,
            sensors::sensors,
            sensors::set_fan,
            addons::addons_status,
            addons::addon_action,
            fingit::fingit_status,
            fingit::fingit_action,
            fingit::fingit_pair_start,
            fingit::fingit_pair_wait,
            fingit::fingit_pair_cancel,
            quick::keep_screen,
            net::net_info,
            net::speed_test,
            net::speed_servers,
            disk_io,
            widget::widget_mode,
            widget::widget_hover,
            login::login_status,
            login::set_login,
            tune::focus,
            tune::clean_scan,
            tune::clean_run,
            tune::free_memory,
            app_icon,
            open_target,
            notify,
            appearance_checked,
            volumes,
            mem::memory,
            mem::quit_app,
            engine::scan_home,
            engine::plan,
            engine::start_job,
            engine::jobs,
            engine::stop_job,
            engine::eject,
            engine::check_folder,
            engine::record_folder,
            engine::quit_drive_users,
            engine::set_guard,
            quick::sys_status,
            quick::keep_awake,
            quick::lock_screen,
            quick::empty_trash,
            quick::set_desktop_icons
        ])
        .setup(|app| {
            mem::start();
            engine::start();
            addons::resume(app.handle().clone());
            island::init(app.handle());
            away::start();
            stay::install(app.handle());
            widget::start(app.handle().clone());
            let handle = app.handle();
            // Windows puts an app menu on every window, popover and widget included; Appearance is in Settings there.
            #[cfg(not(windows))]
            app.set_menu(menu(handle)?)?;
            app.on_menu_event(|app, e| {
                let id = e.id().as_ref();
                if let Some(theme) = id.strip_prefix("appearance:") {
                    let _ = app.emit("appearance", theme);
                } else if id == "tray:open" {
                    show_main(app);
                } else if id == "tray:quit" {
                    stay::REAL_QUIT.store(true, std::sync::atomic::Ordering::Relaxed);
                    tune::restore();
                    quick::stop_awake();
                    app.exit(0);
                }
            });

            // Menu-bar item: left click toggles the popover under it, right click offers Open and Quit.
            let tray_menu = Menu::with_items(
                handle,
                &[
                    &MenuItem::with_id(handle, "tray:open", format!("Open {APP}"), true, None::<&str>)?,
                    &PredefinedMenuItem::separator(handle)?,
                    &MenuItem::with_id(handle, "tray:quit", format!("Quit {APP}"), true, None::<&str>)?,
                ],
            )?;
            TrayIconBuilder::with_id("main")
                .icon(Image::from_bytes(include_bytes!("../icons/tray.png"))?)
                .icon_as_template(true)
                .tooltip(APP)
                .menu(&tray_menu)
                .show_menu_on_left_click(false)
                .on_tray_icon_event(|tray, ev| {
                    let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        rect,
                        ..
                    } = ev
                    else {
                        return;
                    };
                    let Some(pop) = tray.app_handle().get_webview_window("popover") else { return };
                    if pop.is_visible().unwrap_or(false) {
                        let _ = pop.hide();
                        return;
                    }
                    let scale = pop.scale_factor().unwrap_or(2.0);
                    let (pos, size) = (rect.position.to_physical::<f64>(scale), rect.size.to_physical::<f64>(scale));
                    let x = pos.x + size.width / 2.0 - POP_W / 2.0 * scale;
                    // Windows' taskbar is usually at the bottom: open above the icon there.
                    let below = pos.y + size.height + 4.0 * scale;
                    let above = pos.y - pop.outer_size().map_or(0.0, |s| s.height as f64) - 4.0 * scale;
                    let low = pop
                        .current_monitor()
                        .ok()
                        .flatten()
                        .is_some_and(|m| pos.y > m.position().y as f64 + m.size().height as f64 / 2.0);
                    let _ = pop.set_position(PhysicalPosition::new(x, if low { above.max(0.0) } else { below }));
                    let _ = pop.show();
                    let _ = pop.set_focus();
                })
                .build(app)?;

            if let Some(pop) = app.get_webview_window("popover") {
                let p = pop.clone();
                pop.on_window_event(move |e| {
                    if let WindowEvent::Focused(false) = e {
                        let _ = p.hide();
                    }
                });
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("failed to start the app")
        .run(|app, event| match event {
            // Closing the window, or Quit from the Dock or ⌘Q, leaves iStash running in the menu bar and on the
            // screen edge, without a Dock icon. "Quit iStash" in the menu-bar icon's menu quits for real
            // (app.exit gives an exit code; the Dock and ⌘Q don't).
            RunEvent::WindowEvent { label, event: WindowEvent::CloseRequested { api, .. }, .. } if label == "main" => {
                api.prevent_close();
                to_menu_bar(app);
            }
            RunEvent::ExitRequested { api, code: None, .. } => {
                api.prevent_exit();
                to_menu_bar(app);
            }
            #[cfg(target_os = "macos")]
            RunEvent::Reopen { .. } => show_main(app),
            _ => {}
        });
}
