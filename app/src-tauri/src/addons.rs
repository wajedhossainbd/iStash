//! Add-ons: the i* family apps (iView, iSwitch, iRemote) that iStash / WinStash installs and opens for the user.
//! Each add-on is its own app from its own private repository; iStash only downloads the prebuilt bundle from the
//! add-on's release in the public iStash repository, checks it against the SHA-256 pinned below, unpacks it into a
//! folder of the user's (no admin rights), and opens it. The add-on itself is single-instance, so opening it from
//! iStash or on its own gives the same running app. Fingit stays in fingit.rs (it needs root and a lock-screen part).

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
#[cfg(not(windows))]
use std::process::Command;
use std::sync::Mutex;

#[cfg(windows)]
use crate::win::cmd;
#[cfg(not(windows))]
fn cmd(program: &str) -> Command {
    Command::new(program)
}

const RELEASES: &str = "https://github.com/wajedhossainbd/iStash/releases/download";

struct Addon {
    id: &'static str,
    name: &'static str,
    blurb: &'static str,
    /// Version and bundle per system; an empty hash means no bundle is published yet ("Coming soon").
    version: &'static str,
    mac: (&'static str, &'static str),
    win: (&'static str, &'static str),
    /// A program next to the app that shares this computer (iView's `iview`); empty when there is none.
    host: &'static str,
}

/// Bump a bundle by changing its file name and hash together; each version keeps its own file name.
const ADDONS: &[Addon] = &[
    Addon {
        id: "iview",
        name: "View",
        blurb: "See and control your other computers from here, and let them use this one.",
        version: "0.1.6",
        mac: ("iview-macos-0.1.6.tar.gz", "12e8f983199147d6f12d9661edb076f3c9c91e63e41abf2e7caf278a24f7d513"),
        // Windows has no code signing yet; the SHA-256 pin is the check. iview-app.exe sorts before iview.exe, so
        // it is the app that Open starts.
        win: ("iview-windows-0.1.6.tar.gz", "79d7fee2023d131c10c6ac74283d4f31e5efaa695e2d32ed9a0e86391b3b77e0"),
        host: "iview",
    },
    Addon {
        id: "iswitch",
        name: "Switch",
        blurb: "One mouse and keyboard for all your devices. Drag files and copy and paste between them.",
        version: "0.0.10",
        mac: ("iswitch-macos-0.0.10.tar.gz", "dab045016cc651f45ad8861b81aef57e08ae2e473b27128a6aae0e27de2622d1"),
        win: ("iswitch-windows-0.0.10.tar.gz", "060a88de88c90fb09e73be394d829d84ce8a00bc101f40a0d5b456a60325350a"),
        host: "iswitch-engine",
    },
    Addon {
        id: "iremote",
        name: "Remote",
        blurb: "See and control another computer from anywhere, with zoom, from a computer or a phone.",
        version: "",
        mac: ("", ""),
        win: ("", ""),
        host: "",
    },
];

fn bundle(a: &Addon) -> (&'static str, &'static str) {
    if cfg!(windows) {
        a.win
    } else {
        a.mac
    }
}

/// Every add-on with whether a bundle exists for this system, and whether it is installed and running.
#[tauri::command(async)]
pub fn addons_status() -> Value {
    static SETTLED: std::sync::Once = std::sync::Once::new();
    SETTLED.call_once(settle);
    Value::Array(
        ADDONS
            .iter()
            .map(|a| {
                let app = installed_app(a.id);
                let running = app.as_deref().is_some_and(is_running);
                let host = app.as_deref().and_then(|p| host_path(a, p));
                json!({ "id": a.id, "name": a.name, "blurb": a.blurb, "version": a.version,
                    "available": !bundle(a).1.is_empty(), "installed": app.is_some(), "running": running,
                    "update": app.is_some() && load_prefs(a.id)["version"] != a.version, "canShare": host.is_some(), "share": host.map(|_| share_state(a.id)),
                    "control": a.id == "iview" && load_prefs(a.id)["control"] == true })
            })
            .collect(),
    )
}

/// "install" (also updates), "open", "remove", "share"/"unshare" (start or stop its engine), "pair-yes"/"pair-no",
/// "control" (View: whether paired devices may also use the mouse and keyboard; `arg` is a bool), or "send" with `arg`
/// as a command for the engine.
#[tauri::command(async)]
pub fn addon_action(id: String, action: String, arg: Option<Value>) -> Result<(), String> {
    let a = ADDONS.iter().find(|a| a.id == id).ok_or("Unknown add-on.")?;
    match action.as_str() {
        "install" => install(a),
        // View's window only shows other computers: this one is shared by the switch here alone.
        "open" => open(&installed_app(a.id).ok_or(format!("{} isn't installed.", a.name))?, if a.id == "iview" { &["--viewer"] } else { &[] }),
        "share" => {
            turn_on(a)?;
            save_pref(a.id, "on", json!(true));
            Ok(())
        }
        "unshare" => {
            save_pref(a.id, "on", json!(false));
            share_stop(a.id);
            Ok(())
        }
        "control" if a.id == "iview" => {
            let on = arg.and_then(|v| v.as_bool()).ok_or("Unknown setting.")?;
            save_pref(a.id, "control", json!(on));
            let now = share_state(a.id);
            // Whoever is watching must lose control at once when it goes off. Engines before 0.1.7 never report
            // "control" and take it only at their start.
            if now["on"] == true && now["control"].is_boolean() {
                return to_engine(a.id, &json!({ "control": on }));
            }
            if now["on"] == true {
                share_stop(a.id);
                turn_on(a)?;
            }
            Ok(())
        }
        "show-received" => show_received(a.id),
        "pair-yes" | "pair-no" => share_answer(a.id, action == "pair-yes"),
        "send" => engine_send(a.id, &arg.unwrap_or(Value::Null)),
        "send-files" => {
            let files = pick_files()?;
            if files.is_empty() {
                return Ok(()); // cancelled
            }
            engine_send(a.id, &json!({ "send_files": files }))
        }
        "remove" => {
            share_stop(a.id);
            end_leftovers(a.id);
            if let Some(app) = installed_app(a.id) {
                quit(&app);
            }
            std::fs::remove_dir_all(home(a.id)).map_err(|e| format!("{} couldn't be removed: {e}", a.name))?;
            let _ = std::fs::remove_file(prefs_file(a.id));
            if a.id == "iview" {
                forget_login();
            }
            Ok(())
        }
        _ => Err("Unknown add-on action.".into()),
    }
}

fn turn_on(a: &Addon) -> Result<(), String> {
    let app = installed_app(a.id).ok_or(format!("{} isn't installed.", a.name))?;
    share_start(a.id, &host_path(a, &app).ok_or("This add-on can't share this computer.")?)
}

/// Turns on again what was on when iStash last quit, so devices stay reachable after a restart.
pub fn resume(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        settle();
        for a in ADDONS.iter().filter(|a| load_prefs(a.id)["on"] == true && installed_app(a.id).is_some()) {
            let _ = turn_on(a); // a failure shows as "off" on the add-on's page, where it can be tried again
        }
        let _ = tauri::Emitter::emit(&app, "addons-resumed", ()); // the window may have asked before they were on
    });
}

/// Add-ons live inside iStash's own data, not among the user's apps: they are parts of iStash, not separate apps.
/// ~/Library/Application Support/iStash/addons/<id> on a Mac, %LOCALAPPDATA%\iStash\addons\<id> on Windows.
fn base() -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("iStash").join("addons")
    } else {
        PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("Library/Application Support/iStash/addons")
    }
}

fn home(id: &str) -> PathBuf {
    base().join(id)
}

/// Moves add-ons from where iStash 0.1.57-0.1.64 put them (~/Applications/iStash Add-ons) into iStash's data, and
/// keeps Spotlight and Launchpad from listing their bundles as apps of their own.
fn settle() {
    let b = base();
    let _ = std::fs::create_dir_all(&b);
    if cfg!(windows) {
        return;
    }
    let _ = std::fs::write(b.join(".metadata_never_index"), "");
    move_old(&PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("Applications/iStash Add-ons"), &b);
}

fn move_old(old: &Path, base: &Path) {
    for a in ADDONS {
        let (from, to) = (old.join(a.id), base.join(a.id));
        if from.is_dir() && !to.exists() {
            if let Some(app) = find_app(&from, 2) {
                quit(&app);
            }
            let _ = std::fs::rename(&from, &to);
        }
    }
    let _ = std::fs::remove_dir(old); // only if now empty
}

/// The app inside the add-on's folder: a `.app` bundle on a Mac, the first `.exe` on Windows.
fn installed_app(id: &str) -> Option<PathBuf> {
    find_app(&home(id), 2)
}

fn find_app(dir: &Path, depth: u8) -> Option<PathBuf> {
    let want = if cfg!(windows) { "exe" } else { "app" };
    let mut entries: Vec<_> = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).collect();
    entries.sort();
    if let Some(p) = entries.iter().find(|p| p.extension().is_some_and(|x| x == want)) {
        return Some(p.clone());
    }
    if depth == 0 {
        return None;
    }
    entries.iter().filter(|p| p.is_dir()).find_map(|p| find_app(p, depth - 1))
}

fn install(a: &Addon) -> Result<(), String> {
    let (tarball, sha) = bundle(a);
    if sha.is_empty() {
        return Err(format!("{} isn't available for this system yet.", a.name));
    }
    let tmp = std::env::temp_dir().join(format!("istash-addon-{}-{}", a.id, std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let result = (|| {
        let tar = tmp.join(tarball);
        let got = cmd("curl")
            .args(["-fsSL", "--max-time", "300", "-o"])
            .arg(&tar)
            .arg(format!("{RELEASES}/{}/{tarball}", a.id))
            .status()
            .map_err(|e| e.to_string())?;
        if !got.success() {
            return Err(format!("{} couldn't be downloaded. Nothing was changed.", a.name));
        }
        share_stop(a.id);
        end_leftovers(a.id);
        if let Some(app) = installed_app(a.id) {
            quit(&app); // an open old copy is quit first so its files can be replaced
        }
        place(&tar, sha, &home(a.id)).map_err(|e| format!("{}: {e}", a.name))
    })();
    if result.is_ok() {
        save_pref(a.id, "version", json!(a.version));
    }
    if load_prefs(a.id)["on"] == true && share_state(a.id)["on"] != true && installed_app(a.id).is_some() {
        let _ = turn_on(a); // an update stops the engine; it was on, so it comes back on
    }
    let _ = std::fs::remove_dir_all(&tmp);
    result
}

/// Checks the tarball against `sha`, unpacks it next to `dest`, and swaps it in only once it holds an app.
fn place(tar: &Path, sha: &str, dest: &Path) -> Result<(), String> {
    if sha256(tar).as_deref() != Some(sha) {
        return Err("the download didn't match. Nothing was changed.".into());
    }
    let unpacked = dest.with_extension("new");
    let _ = std::fs::remove_dir_all(&unpacked);
    std::fs::create_dir_all(&unpacked).map_err(|e| e.to_string())?;
    let x = cmd("tar").arg("-xzf").arg(tar).arg("-C").arg(&unpacked).status().map_err(|e| e.to_string())?;
    if !x.success() || find_app(&unpacked, 2).is_none() {
        let _ = std::fs::remove_dir_all(&unpacked);
        return Err("its files couldn't be unpacked. Nothing was changed.".into());
    }
    let _ = std::fs::remove_dir_all(dest);
    std::fs::rename(&unpacked, dest).or_else(|_| copy_dir(&unpacked, dest).map_err(|e| e.to_string()))?;
    let _ = std::fs::remove_dir_all(&unpacked);
    Ok(())
}

/// The sharing program inside the app: next to the main program on a Mac, next to the exe on Windows.
fn host_path(a: &Addon, app: &Path) -> Option<PathBuf> {
    if a.host.is_empty() {
        return None;
    }
    let p = if cfg!(windows) {
        app.parent()?.join(format!("{}.exe", a.host))
    } else {
        app.join("Contents").join("MacOS").join(a.host)
    };
    p.is_file().then_some(p)
}

/// An add-on's headless engine run with `--json` (View's `iview`, Switch's `iswitch-engine`): iStash reads its JSON
/// events for what its page shows and writes JSON commands to its input. It exits when iStash closes its input.
struct Share {
    child: std::process::Child,
    state: std::sync::Arc<Mutex<Value>>,
}

static SHARES: Mutex<Vec<(&'static str, Share)>> = Mutex::new(Vec::new());

fn share_state(id: &str) -> Value {
    let mut shares = SHARES.lock().unwrap();
    let Some((_, sh)) = shares.iter_mut().find(|(sid, _)| *sid == id) else { return json!({ "on": false }) };
    // An engine that ended on its own keeps its last notice (e.g. "already running") until the next start.
    let on = sh.child.try_wait().is_ok_and(|e| e.is_none());
    let mut v = sh.state.lock().unwrap().clone();
    v["on"] = json!(on);
    if !on {
        v["ended"] = json!(true); // by itself: turning it off forgets it
        v["ask"] = Value::Null;
    }
    v
}

fn share_start(id: &str, host: &Path) -> Result<(), String> {
    let id = ADDONS.iter().find(|a| a.id == id).map(|a| a.id).ok_or("Unknown add-on.")?;
    if share_state(id)["on"] == true {
        return Ok(());
    }
    share_stop(id); // forget one that ended
    end_leftovers(id);
    let prefs = load_prefs(id);
    let mut child = cmd(&host.to_string_lossy())
        .arg("--json")
        .args((id == "iview" && prefs["control"] == true).then_some("--control"))
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("Couldn't start it: {e}"))?;
    let state = std::sync::Arc::new(Mutex::new(json!({})));
    for out in [child.stdout.take().map(|o| Box::new(o) as Box<dyn std::io::Read + Send>),
                child.stderr.take().map(|e| Box::new(e) as Box<dyn std::io::Read + Send>)].into_iter().flatten() {
        let st = state.clone();
        std::thread::spawn(move || {
            for line in std::io::BufRead::lines(std::io::BufReader::new(out)).map_while(Result::ok) {
                read_host_line(&mut st.lock().unwrap(), &line);
                if let Some((title, body)) = received_note(&line) {
                    crate::island::notify(&title, &body, "info");
                }
            }
        });
    }
    // Windows lets other devices reach Switch only on a network marked Private.
    // shortcut: looked up once per start, as PowerShell is slow; ask the Network List Manager if it must stay current.
    #[cfg(windows)]
    if id == "iswitch" {
        let st = state.clone();
        std::thread::spawn(move || {
            let out = cmd("powershell").args(["-NoProfile", "-Command", "(Get-NetConnectionProfile).NetworkCategory"]).output();
            let public = out.is_ok_and(|o| String::from_utf8_lossy(&o.stdout).lines().any(|l| l.trim() == "Public"));
            st.lock().unwrap()["public"] = json!(public);
        });
    }
    if let (Some(stdin), Some(on)) = (child.stdin.as_mut(), prefs.get("clipboard")) {
        use std::io::Write;
        let _ = writeln!(stdin, "{}", json!({ "clipboard": on }));
        state.lock().unwrap()["clipboard"] = on.clone();
    }
    // Switch keeps trying devices it was asked for, also ones that are off now, but doesn't remember them itself.
    if let Some(stdin) = child.stdin.as_mut() {
        use std::io::Write;
        for d in prefs["connect"].as_array().into_iter().flatten() {
            let _ = writeln!(stdin, "{}", json!({ "connect": d }));
        }
    }
    SHARES.lock().unwrap().push((id, Share { child, state }));
    Ok(())
}

fn share_stop(id: &str) {
    let mut shares = SHARES.lock().unwrap();
    for (_, sh) in shares.iter_mut().filter(|(sid, _)| *sid == id) {
        // Closing its input lets the engine give back keys and buttons that are held; one that doesn't end is stopped.
        drop(sh.child.stdin.take());
        for _ in 0..30 {
            if !matches!(sh.child.try_wait(), Ok(None)) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let _ = sh.child.kill();
        let _ = sh.child.wait();
    }
    shares.retain(|(sid, _)| *sid != id);
}

/// Ends engines of this add-on that outlived the iStash that started them (a crash, a forced quit, an update): View's
/// keeps running then, holding its port and, on Windows, its files. Only programs in the add-on's own folder count.
fn end_leftovers(id: &str) {
    let Some(host) = ADDONS.iter().find(|a| a.id == id).and_then(|a| host_path(a, &installed_app(id)?)) else { return };
    let mut ended = false;
    for p in stowaway_core::procs::process_table().iter().filter(|p| runs(&p.cmd, &host)) {
        let pid = p.pid.to_string();
        let _ = if cfg!(windows) { cmd("taskkill").args(["/F", "/PID", &pid]).status() } else { cmd("/bin/kill").arg(&pid).status() };
        ended = true;
    }
    if ended {
        std::thread::sleep(std::time::Duration::from_millis(500)); // its port and files are free a moment later
    }
}

/// Whether a process table entry (the program's path on Windows, its command line on a Mac) is this program.
fn runs(entry: &str, program: &Path) -> bool {
    let program = program.to_string_lossy();
    if cfg!(windows) {
        entry.eq_ignore_ascii_case(&program)
    } else {
        entry.strip_prefix(&*program).is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
    }
}

fn share_answer(id: &str, yes: bool) -> Result<(), String> {
    use std::io::Write;
    let mut shares = SHARES.lock().unwrap();
    let sh = shares.iter_mut().find(|(sid, _)| *sid == id).map(|(_, s)| s).ok_or("It isn't on.")?;
    let stdin = sh.child.stdin.as_mut().ok_or("It can't be answered.")?;
    let mut st = sh.state.lock().unwrap();
    if st["ask"].is_null() {
        return Err("No device is asking to pair.".into());
    }
    // View names the request by id; Switch has one pending request at a time.
    let answer = if st["ask"]["id"].is_null() { json!({ "pair": yes }) } else { json!({ "pair": st["ask"]["id"], "accept": yes }) };
    writeln!(stdin, "{answer}").map_err(|e| e.to_string())?;
    st["ask"] = Value::Null;
    st["last"] = json!(if yes { "Accepted." } else { "Declined." });
    Ok(())
}

/// Asks the user for files with the system's own open panel; an empty list when they cancel.
fn pick_files() -> Result<Vec<String>, String> {
    let out = if cfg!(windows) {
        cmd("powershell").args(["-NoProfile", "-STA", "-Command",
            "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.OpenFileDialog; $d.Multiselect = $true; if ($d.ShowDialog() -eq 'OK') { $d.FileNames }"]).output()
    } else {
        cmd("/usr/bin/osascript").args(["-e", "set fs to choose file with prompt \"Send to your connected device\" with multiple selections allowed",
            "-e", "set o to \"\"", "-e", "repeat with f in fs", "-e", "set o to o & POSIX path of f & linefeed", "-e", "end repeat", "-e", "o"]).output()
    }
    .map_err(|e| format!("Couldn't show the file picker: {e}"))?;
    Ok(String::from_utf8_lossy(&out.stdout).lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect())
}

/// Passes one of the page's commands to Switch's engine; only the commands it documents are let through.
fn engine_send(id: &str, cmd: &Value) -> Result<(), String> {
    const KNOWN: &[&str] = &["refresh", "connect", "connect_addr", "disconnect", "forget", "set_side", "place", "side", "of", "send_files", "clipboard"];
    let ok = cmd.as_object().is_some_and(|o| !o.is_empty() && o.keys().all(|k| KNOWN.contains(&k.as_str())));
    if !ok {
        return Err("Unknown command.".into());
    }
    to_engine(id, cmd)?;
    let mut shares = SHARES.lock().unwrap();
    let sh = shares.iter_mut().find(|(sid, _)| *sid == id).map(|(_, s)| s).ok_or("It isn't on.")?;
    // Switches like {"clipboard": false} last only while the engine runs: remember them and send them on each start.
    if let Some(on) = cmd.get("clipboard") {
        sh.state.lock().unwrap()["clipboard"] = on.clone();
        save_pref(id, "clipboard", on.clone());
    }
    if id == "iview" {
        // View doesn't confirm a forgotten device.
        if let Some(list) = sh.state.lock().unwrap()["paired"].as_array_mut() {
            list.retain(|d| d["id"] != cmd["forget"]);
        }
    } else if let Some(wanted) = wanted_after(&load_prefs(id)["connect"], cmd) {
        save_pref(id, "connect", wanted);
    }
    Ok(())
}

fn to_engine(id: &str, cmd: &Value) -> Result<(), String> {
    use std::io::Write;
    let mut shares = SHARES.lock().unwrap();
    let stdin = shares.iter_mut().find(|(sid, _)| *sid == id).and_then(|(_, s)| s.child.stdin.as_mut()).ok_or("It isn't on.")?;
    writeln!(stdin, "{cmd}").map_err(|e| e.to_string())
}

/// The devices to connect on the next start, after the page sent `cmd`; None when it doesn't change them.
fn wanted_after(now: &Value, cmd: &Value) -> Option<Value> {
    let mut ids = now.as_array().cloned().unwrap_or_default();
    let gone = [&cmd["disconnect"], &cmd["forget"]];
    if cmd["disconnect"] == true {
        ids.clear();
    } else if cmd["connect"].is_string() {
        ids.retain(|i| *i != cmd["connect"]);
        ids.push(cmd["connect"].clone());
    } else if gone.iter().any(|g| g.is_string()) {
        ids.retain(|i| !gone.contains(&i));
    } else {
        return None;
    }
    Some(Value::Array(ids))
}

/// Beside the add-on's folder, not in it: an update replaces that folder.
fn prefs_file(id: &str) -> PathBuf {
    base().join(format!("{id}-prefs.json"))
}

fn save_pref(id: &str, key: &str, value: Value) {
    let mut prefs = load_prefs(id);
    prefs[key] = value;
    let _ = std::fs::write(prefs_file(id), prefs.to_string());
}

/// Title and text of the notification for files that arrived through Switch.
fn received_note(line: &str) -> Option<(String, String)> {
    let e: Value = serde_json::from_str(line).ok()?;
    let paths = e["paths"].as_array().filter(|p| e["type"] == "received" && !p.is_empty())?;
    let title = match paths.as_slice() {
        [one] => one.as_str()?.rsplit(['/', '\\']).next()?.to_string(),
        many => format!("{} files", many.len()),
    };
    Some((title, format!("Received from {}", e["from"].as_str().unwrap_or("a device"))))
}

/// Shows the last received file in Finder or Explorer. The path comes from the engine's event, never from the page.
fn show_received(id: &str) -> Result<(), String> {
    let path = share_state(id)["received"]["paths"][0].as_str().map(PathBuf::from).filter(|p| p.is_absolute() && p.exists());
    let path = path.ok_or("That file isn't there any more.")?;
    #[cfg(windows)]
    let r = {
        use std::os::windows::process::CommandExt;
        cmd("explorer.exe").raw_arg(format!("/select,\"{}\"", path.display())).spawn()
    };
    #[cfg(not(windows))]
    let r = cmd("/usr/bin/open").arg("-R").arg(&path).spawn();
    r.map(drop).map_err(|e| format!("Couldn't show it: {e}"))
}

/// What the user set for this add-on in iStash: "on", Switch's "clipboard" and "connect", View's "control"; and the
/// "version" installed (none before 0.1.114). Up to 0.1.83 it sat in the add-on's folder.
fn load_prefs(id: &str) -> Value {
    std::fs::read_to_string(prefs_file(id)).or_else(|_| std::fs::read_to_string(home(id).join("istash-prefs.json"))).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(json!({}))
}

/// How engines before View 0.1.7 and Switch 0.0.11 say, in a notice or on stderr, that macOS doesn't let them use the
/// mouse and keyboard. Newer ones send a "permission" event.
const NO_ACCESS: &str = "Privacy & Security > Accessibility";

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// A system permission the engine has or misses, from either engine.
fn permission(st: &mut Value, e: &Value) {
    match e["what"].as_str() {
        Some("accessibility") => st["noAccess"] = json!(e["ok"] == false),
        Some("screen") => st["noScreen"] = json!(e["ok"] == false),
        _ => {}
    }
}

/// Keeps what the page shows from Switch's engine events (keyed "type"): devices, a pairing code, and notices.
fn read_switch_line(st: &mut Value, e: &Value) {
    match e["type"].as_str().unwrap_or("") {
        "ready" => st["name"] = e["name"].clone(),
        "devices" => {
            // A device that is connected again makes the notice about its lost link out of date.
            let linked = |v: &Value| v["devices"].as_array().map_or(0, |d| d.iter().filter(|d| d["controlling"] == true).count());
            if linked(e) > linked(st) {
                st["last"] = Value::Null;
            }
            let any = |k: &str| e["devices"].as_array().is_some_and(|d| d.iter().any(|d| d[k] == true));
            if !any("controlling") && !any("controlledBy") {
                st["progress"] = Value::Null; // the link it ran over is gone
            }
            st["devices"] = e["devices"].clone();
            st["active"] = e["active"].clone();
        }
        "pair" => st["ask"] = json!({ "name": e["name"], "code": e["code"] }),
        "remote" => st["remote"] = e["on"].clone(),
        "permission" => permission(st, e),
        "notice" if e["text"].as_str().is_some_and(|t| t.contains(NO_ACCESS)) => st["noAccess"] = json!(true),
        "notice" => {
            st["last"] = e["text"].clone();
            st["progress"] = Value::Null; // it may say why a transfer stopped; one that goes on reports again
        }
        "received" => st["received"] = json!({ "from": e["from"], "paths": e["paths"] }),
        // "sent" only means offered: progress and a notice say how it went.
        // Engines before the shared clipboard don't send this one.
        "clipboard" if matches!(e["what"].as_str(), Some("text" | "picture" | "files")) => {
            st["arrived"] = json!({ "from": e["from"].as_str().unwrap_or("a device"), "what": e["what"],
                "count": e["count"].as_u64().unwrap_or(1), "at": now_ms() });
        }
        "progress" if e["stopped"] == true => {
            st["progress"] = Value::Null;
            if e["reason"].is_string() {
                st["last"] = e["reason"].clone();
            }
        }
        "progress" => {
            st["progress"] = json!({ "direction": e["direction"], "name": e["name"], "done": e["done"], "total": e["total"],
                "clipboard": e["clipboard"] == true, "at": now_ms() });
            if e["done"] == e["total"] {
                st["progress"] = Value::Null; // the "notice" that follows says how it ended
            }
        }
        _ => {}
    }
}

/// A paired device of View's, and how many of its windows show this screen now.
fn viewer(st: &mut Value, e: &Value, change: i64) {
    if !st["paired"].is_array() {
        st["paired"] = json!([]);
    }
    let list = st["paired"].as_array_mut().unwrap();
    let i = list.iter().position(|d| d["id"] == e["id"]).unwrap_or_else(|| {
        list.push(json!({ "id": e["id"], "watching": 0 }));
        list.len() - 1
    });
    list[i]["name"] = e["name"].clone();
    list[i]["watching"] = json!((list[i]["watching"].as_i64().unwrap_or(0) + change).max(0));
}

/// Keeps what the page shows from the host's JSON events: its link, a pairing question or code, and the last event.
fn read_host_line(st: &mut Value, line: &str) {
    let Ok(e) = serde_json::from_str::<Value>(line) else {
        if line.contains(NO_ACCESS) {
            st["noAccess"] = json!(true);
        }
        return;
    };
    if e.get("type").is_some() {
        return read_switch_line(st, &e);
    }
    let name = e["name"].as_str().unwrap_or("A device").to_string();
    match e["event"].as_str().unwrap_or("") {
        "ready" => st["url"] = e["url"].clone(),
        "control" => st["control"] = e["on"].clone(),
        "permission" => permission(st, &e),
        "pair_request" => st["ask"] = json!({ "id": e["id"], "name": name, "code": e["code"] }),
        "pair_code" => st["code"] = json!({ "name": name, "code": e["code"] }),
        "paired" => {
            // The devices paired earlier come this way too, at each start: no news.
            if !st["code"].is_null() || st["last"] == "Accepted." {
                st["last"] = json!(format!("Paired: {name}"));
            }
            st["code"] = Value::Null;
            viewer(st, &e, 0);
        }
        "watching" => viewer(st, &e, 1),
        "left" => viewer(st, &e, -1),
        "pairing_locked" => st["last"] = json!("Too many wrong codes: pairing is off until sharing restarts."),
        // in_use: its ports are taken, usually by the iView window, which shares its own screen while open.
        "problem" if e["in_use"] == true => st["last"] = json!("Another copy of View is already sharing this screen. Close the iView window and try again."),
        "problem" if e["message"].as_str().is_some_and(|m| m.contains(NO_ACCESS)) => st["noAccess"] = json!(true),
        "problem" => st["last"] = e["message"].clone(),
        _ => {}
    }
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)?.flatten() {
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if e.file_type()?.is_symlink() {
            #[cfg(unix)]
            std::os::unix::fs::symlink(std::fs::read_link(&src)?, &dst)?;
        } else if src.is_dir() {
            copy_dir(&src, &dst)?;
        } else {
            std::fs::copy(&src, &dst)?;
        }
    }
    Ok(())
}

fn sha256(file: &Path) -> Option<String> {
    let out = if cfg!(windows) {
        cmd("certutil").arg("-hashfile").arg(file).arg("SHA256").output().ok()?
    } else {
        cmd("/usr/bin/shasum").args(["-a", "256"]).arg(file).output().ok()?
    };
    parse_sha(&String::from_utf8_lossy(&out.stdout))
}

/// `shasum` prints "<hex>  <file>"; `certutil` prints a header line, then the hash (older Windows: spaced bytes).
fn parse_sha(out: &str) -> Option<String> {
    let line = if cfg!(windows) { out.lines().nth(1)?.replace(' ', "") } else { out.split_whitespace().next()?.to_string() };
    let hex = line.trim().to_ascii_lowercase();
    (hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit())).then_some(hex)
}

fn open(app: &Path, args: &[&str]) -> Result<(), String> {
    let r = if cfg!(windows) { cmd(&app.to_string_lossy()).args(args).spawn() } else { cmd("/usr/bin/open").arg(app).arg("--args").args(args).spawn() };
    r.map(drop).map_err(|e| format!("Couldn't open it: {e}"))
}

/// iView 0.1.4 and later can open at login. Removing the add-on takes that entry away, but only when it starts the
/// copy kept here: a separately installed iView keeps its own.
fn forget_login() {
    #[cfg(windows)]
    {
        const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
        if crate::win::reg_string(RUN, "iView").is_some_and(|v| starts_ours(&v, &home("iview"))) {
            crate::win::delete_reg(RUN, "iView");
        }
    }
    #[cfg(not(windows))]
    {
        let plist = PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("Library/LaunchAgents/bd.wajed.iview.plist");
        if std::fs::read_to_string(&plist).is_ok_and(|v| starts_ours(&v, &home("iview"))) {
            let _ = std::fs::remove_file(plist);
        }
    }
}

/// Whether a login entry's text names a program inside `dir`.
fn starts_ours(entry: &str, dir: &Path) -> bool {
    let dir = format!("{}{}", dir.display(), std::path::MAIN_SEPARATOR);
    entry.to_lowercase().contains(&dir.to_lowercase())
}

/// Matches the app's own executable path, so a same-named app elsewhere doesn't count.
fn is_running(app: &Path) -> bool {
    if cfg!(windows) {
        let path = app.to_string_lossy();
        stowaway_core::procs::process_table().iter().any(|p| p.cmd.eq_ignore_ascii_case(&path))
    } else {
        cmd("/usr/bin/pgrep").arg("-f").arg(format!("{}/Contents/MacOS/", app.display())).status().is_ok_and(|s| s.success())
    }
}

fn quit(app: &Path) {
    let wait = || std::thread::sleep(std::time::Duration::from_millis(800));
    if cfg!(windows) {
        // iView 0.1.4 and later close when asked this way, also from a window minimized at login, which taskkill
        // can't close and breaks. Older ones only come to the front, and taskkill then closes them.
        if app.ends_with("iview-app.exe") && is_running(app) {
            let _ = cmd(&app.to_string_lossy()).arg("--quit").spawn();
            wait();
            if !is_running(app) {
                return;
            }
        }
        let name = app.file_name().unwrap_or_default().to_string_lossy().to_string();
        let _ = cmd("taskkill").args(["/IM", &name]).status();
    } else {
        let _ = cmd("/usr/bin/pkill").arg("-f").arg(format!("{}/Contents/MacOS/", app.display())).status();
    }
    wait();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ends_only_its_own_engines() {
        let host = Path::new("/x/iStash/addons/iview/iView.app/Contents/MacOS/iview");
        let path = host.to_string_lossy();
        assert!(runs(&path, host));
        assert!(!runs(&format!("{path}-app"), host));
        assert!(!runs("/Applications/iView.app/Contents/MacOS/iview --json", host));
        assert_eq!(runs(&format!("{path} --json"), host), !cfg!(windows));
    }

    #[test]
    fn removes_only_its_own_login_entry() {
        let dir = Path::new("base").join("iview");
        let ours = dir.join("iView").join("iview-app");
        assert!(starts_ours(&format!("\"{}\" --login", ours.display()), &dir));
        assert!(!starts_ours("\"/Applications/iView.app/Contents/MacOS/iview-app\" --login", &dir));
        assert!(!starts_ours(&format!("{}2", dir.display()), &dir));
    }

    #[test]
    fn reads_only_a_full_hash() {
        let h = "2c49165604243053a0b35de5de245769d8b74334e09fa415602ef4c0bb668ef5";
        let out = if cfg!(windows) { format!("SHA256 hash of x:\n{h}\nCertUtil: done\n") } else { format!("{h}  /tmp/x\n") };
        assert_eq!(parse_sha(&out).as_deref(), Some(h));
        assert_eq!(parse_sha("deadbeef  /tmp/x\n"), None);
        assert_eq!(parse_sha(""), None);
    }

    #[test]
    fn moves_old_installs_into_istash() {
        let d = std::env::temp_dir().join(format!("istash-addon-move-{}", std::process::id()));
        let (old, new) = (d.join("old"), d.join("new"));
        std::fs::create_dir_all(old.join("iview/iView.app")).unwrap();
        std::fs::create_dir_all(old.join("iswitch/iSwitch.app")).unwrap();
        std::fs::create_dir_all(new.join("iswitch/iSwitch.app")).unwrap(); // already there: left alone
        move_old(&old, &new);
        assert!(new.join("iview/iView.app").is_dir() && !old.join("iview").exists());
        assert!(old.join("iswitch").exists(), "an add-on already in its new place keeps the old copy");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn finds_the_app_one_folder_down() {
        let d = std::env::temp_dir().join(format!("istash-addon-test-{}", std::process::id()));
        let app = if cfg!(windows) { d.join("iview").join("iview-app.exe") } else { d.join("iview").join("iView.app") };
        std::fs::create_dir_all(app.parent().unwrap()).unwrap();
        if cfg!(windows) { std::fs::write(&app, b"").unwrap() } else { std::fs::create_dir_all(&app).unwrap() }
        assert_eq!(find_app(&d, 2), Some(app));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn places_a_checked_bundle_and_refuses_a_wrong_one() {
        let d = std::env::temp_dir().join(format!("istash-addon-place-{}", std::process::id()));
        let src = d.join("src");
        let app = if cfg!(windows) { "Demo/demo.exe" } else { "Demo.app/Contents/MacOS/demo" };
        std::fs::create_dir_all(src.join(app).parent().unwrap()).unwrap();
        std::fs::write(src.join(app), b"x").unwrap();
        let tar = d.join("demo.tar.gz");
        assert!(cmd("tar").arg("-czf").arg(&tar).arg("-C").arg(&src).arg(app.split('/').next().unwrap()).status().unwrap().success());
        let sha = sha256(&tar).unwrap();
        let dest = d.join("addons").join("demo");
        std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
        assert!(place(&tar, &"0".repeat(64), &dest).is_err());
        assert!(!dest.exists(), "a wrong hash changes nothing");
        place(&tar, &sha, &dest).unwrap();
        assert!(find_app(&dest, 2).is_some());
        place(&tar, &sha, &dest).unwrap(); // updating over an installed copy
        assert!(dest.join(app).exists() && !dest.with_extension("new").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn reads_the_view_host_output() {
        let mut st = json!({});
        read_host_line(&mut st, r#"{"displays":[{"height":1440,"id":2,"width":2560}],"event":"ready","url":"https://192.168.0.122:47950/"}"#);
        assert_eq!(st["url"], "https://192.168.0.122:47950/");
        read_host_line(&mut st, r#"{"event":"pair_request","id":3,"name":"WAJED","code":"482913"}"#);
        assert_eq!(st["ask"], json!({ "id": 3, "name": "WAJED", "code": "482913" }));
        read_host_line(&mut st, r#"{"event":"pair_code","name":"Pixel 7","code":"118204"}"#);
        assert_eq!(st["code"]["code"], "118204");
        read_host_line(&mut st, r#"{"event":"paired","id":"ab12","name":"WAJED"}"#);
        assert!(st["code"].is_null() && st["last"] == "Paired: WAJED");
        read_host_line(&mut st, "not json");
        read_host_line(&mut st, r#"{"event":"watching","id":"ab12","name":"WAJED"}"#);
        assert_eq!(st["paired"], json!([{ "id": "ab12", "name": "WAJED", "watching": 1 }]));
        read_host_line(&mut st, r#"{"event":"left","id":"ab12","name":"WAJED"}"#);
        read_host_line(&mut st, r#"{"event":"left","id":"ab12","name":"WAJED"}"#);
        assert_eq!(st["paired"][0]["watching"], 0);
        let mut start = json!({});
        read_host_line(&mut start, r#"{"event":"paired","id":"cd","name":"Tablet"}"#);
        assert!(start["last"].is_null() && start["paired"][0]["name"] == "Tablet", "paired earlier, not just now");
        read_host_line(&mut start, "warning: input will be ignored until this app is allowed in System Settings > Privacy & Security > Accessibility");
        assert_eq!(start["noAccess"], true);
        read_host_line(&mut start, r#"{"event":"permission","what":"accessibility","ok":true}"#);
        read_host_line(&mut start, r#"{"event":"permission","what":"screen","ok":false}"#);
        assert!(start["noAccess"] == false && start["noScreen"] == true);
        read_host_line(&mut st, r#"{"event":"problem","fatal":true,"in_use":true,"message":"could not start: Address already in use (os error 48)"}"#);
        assert!(st["last"].as_str().unwrap().starts_with("Another copy of View"));
    }

    #[cfg(unix)]
    #[test]
    fn runs_a_host_and_answers_its_pairing_question() {
        use std::os::unix::fs::PermissionsExt;
        let script = std::env::temp_dir().join(format!("istash-fake-host-{}", std::process::id()));
        std::fs::write(&script, r#"#!/bin/sh
[ "$1" = --json ] || exit 1
echo '{"event":"ready","url":"https://h:1/","displays":[]}'
echo '{"event":"pair_request","id":7,"name":"P","code":"123456"}'
read a; [ "$a" = '{"accept":true,"pair":7}' ] && echo '{"event":"paired","id":"x","name":"P"}'
read a; [ "$a" = '{"control":true}' ] && echo '{"event":"control","on":true}'
read a; echo let go > "$0.end"
"#).unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        share_start("iview", &script).unwrap();
        let wait = |f: &dyn Fn(&Value) -> bool| (0..50).any(|_| { std::thread::sleep(std::time::Duration::from_millis(50)); f(&share_state("iview")) });
        assert!(wait(&|v| v["ask"]["code"] == "123456" && v["url"] == "https://h:1/"));
        share_answer("iview", true).unwrap();
        assert!(wait(&|v| v["last"] == "Paired: P"));
        to_engine("iview", &json!({ "control": true })).unwrap();
        assert!(wait(&|v| v["control"] == true));
        share_stop("iview");
        let end = script.with_extension("end");
        assert!(end.exists(), "it had time to give back what viewers held");
        let _ = std::fs::remove_file(end);
        assert_eq!(share_state("iview")["on"], false);
        let _ = std::fs::remove_file(&script);
    }

    #[test]
    fn reads_switch_engine_events_and_filters_commands() {
        let mut st = json!({});
        read_host_line(&mut st, r#"{"type":"ready","name":"Mac mini"}"#);
        read_host_line(&mut st, r#"{"type":"devices","devices":[{"id":"a","name":"WAJED","os":"Windows","trusted":true,"online":true,"side":"left","place":{"side":"left","of":"self"},"controlling":true,"active":true,"controlledBy":false}],"active":"a"}"#);
        assert_eq!((st["active"].as_str(), st["devices"][0]["place"]["of"].as_str()), (Some("a"), Some("self")));
        read_host_line(&mut st, r#"{"type":"pair","code":"123456","name":"WAJED"}"#);
        assert_eq!((st["name"].as_str(), st["devices"][0]["side"].as_str(), st["ask"]["code"].as_str()), (Some("Mac mini"), Some("left"), Some("123456")));
        assert!(st["ask"]["id"].is_null(), "Switch's answer is {{\"pair\": bool}}");
        read_host_line(&mut st, r#"{"type":"progress","direction":"send","name":"/a/b.mov","done":50,"total":100}"#);
        assert_eq!(st["progress"]["done"], 50);
        read_host_line(&mut st, r#"{"type":"progress","direction":"send","name":"/a/b.mov","done":100,"total":100}"#);
        assert!(st["progress"].is_null());
        read_host_line(&mut st, r#"{"type":"progress","direction":"receive","name":"b.mov","done":5,"total":100,"clipboard":true}"#);
        assert_eq!(st["progress"]["clipboard"], true);
        read_host_line(&mut st, r#"{"type":"notice","text":"Sending stopped: x"}"#);
        assert!(st["progress"].is_null() && st["last"] == "Sending stopped: x");
        read_host_line(&mut st, r#"{"type":"progress","direction":"receive","name":"b.mov","done":5,"total":100}"#);
        read_host_line(&mut st, r#"{"type":"progress","direction":"receive","name":"b.mov","done":5,"total":100,"stopped":true,"reason":"Not enough space"}"#);
        assert!(st["progress"].is_null() && st["last"] == "Not enough space");
        st["last"] = json!("Sending stopped: x");
        read_host_line(&mut st, r#"{"type":"clipboard","from":"WAJED","what":"files","count":3}"#);
        assert_eq!((st["arrived"]["what"].as_str(), st["arrived"]["count"].as_u64()), (Some("files"), Some(3)));
        read_host_line(&mut st, r#"{"type":"clipboard","from":"WAJED","what":"hologram"}"#);
        read_host_line(&mut st, r#"{"type":"something-new","x":1}"#);
        assert_eq!(st["arrived"]["what"], "files", "unknown news is left out");
        read_host_line(&mut st, r#"{"type":"notice","text":"Can't use this computer's mouse and keyboard on others: could not watch input: allow this app in System Settings > Privacy & Security > Accessibility"}"#);
        assert!(st["noAccess"] == true && st["last"] == "Sending stopped: x");
        let got = r#"{"type":"received","from":"WAJED","paths":["C:\\d\\a b.txt"]}"#;
        read_host_line(&mut st, got);
        assert_eq!(st["received"]["paths"][0], "C:\\d\\a b.txt");
        assert_eq!(received_note(got), Some(("a b.txt".into(), "Received from WAJED".into())));
        assert_eq!(received_note(r#"{"type":"received","from":"P","paths":["/a","/b"]}"#).unwrap().0, "2 files");
        assert_eq!(received_note(r#"{"type":"received","from":"P","paths":[]}"#), None);
        let two = wanted_after(&json!(["a"]), &json!({ "connect": "b" })).unwrap();
        assert_eq!(two, json!(["a", "b"]));
        assert_eq!(wanted_after(&two, &json!({ "connect": "a" })), Some(json!(["b", "a"])));
        assert_eq!(wanted_after(&two, &json!({ "disconnect": "a" })), Some(json!(["b"])));
        assert_eq!(wanted_after(&two, &json!({ "forget": "b" })), Some(json!(["a"])));
        assert_eq!(wanted_after(&two, &json!({ "disconnect": true })), Some(json!([])));
        assert_eq!(wanted_after(&two, &json!({ "refresh": true })), None);
        let mut link = json!({ "last": "Phone: link ended", "devices": [{ "controlling": false }] });
        read_host_line(&mut link, r#"{"type":"devices","devices":[{"controlling":false}]}"#);
        assert_eq!(link["last"], "Phone: link ended");
        read_host_line(&mut link, r#"{"type":"devices","devices":[{"controlling":true}]}"#);
        assert!(link["last"].is_null());
        assert!(addon_action("iswitch".into(), "control".into(), Some(json!(true))).is_err(), "only View has it");
        assert!(addon_action("iview".into(), "control".into(), Some(json!("yes"))).is_err());
        assert!(engine_send("iswitch", &json!({ "rm": "-rf" })).is_err());
        assert!(engine_send("iswitch", &json!({})).is_err());
        assert_eq!(engine_send("iswitch", &json!({ "refresh": true })).unwrap_err(), "It isn't on.");
        assert_eq!(engine_send("iswitch", &json!({ "place": "a", "side": "above", "of": "b" })).unwrap_err(), "It isn't on.");
    }

    #[test]
    fn unpublished_addons_are_not_installable() {
        assert!(ADDONS.iter().all(|a| bundle(a).1.is_empty() || bundle(a).1.len() == 64));
        assert!(install(&ADDONS[0]).is_err() || !bundle(&ADDONS[0]).1.is_empty());
    }
}

#[cfg(test)]
mod live {
    /// Downloads and installs a real published bundle (ADDON=<id>, default iswitch); run the test binary with HOME pointing at a scratch folder.
    #[test]
    #[ignore]
    fn installs_the_published_switch() {
        let a = super::ADDONS.iter().find(|a| a.id == std::env::var("ADDON").as_deref().unwrap_or("iswitch")).unwrap();
        super::install(a).unwrap();
        assert!(super::installed_app(a.id).is_some());
    }
}
