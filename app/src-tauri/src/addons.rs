//! Add-ons: the i* family apps (iView, iSwitch, iRemote) that iStash / WinStash installs and opens for the user.
//! Each add-on is its own app from its own private repository; iStash only downloads the prebuilt bundle from the
//! add-on's release in the public iStash repository, checks it against the SHA-256 pinned below, unpacks it into a
//! folder of the user's (no admin rights), and opens it. The add-on itself is single-instance, so opening it from
//! iStash or on its own gives the same running app. Fingit stays in fingit.rs (it needs root and a lock-screen part).

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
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
        blurb: "Use another computer, tablet or phone as a monitor for this one, or mirror a screen to it.",
        version: "",
        mac: ("", ""),
        win: ("", ""),
        host: "iview",
    },
    Addon {
        id: "iswitch",
        name: "Switch",
        blurb: "One mouse and keyboard for all your devices. Drag files and copy and paste between them.",
        version: "0.0.1",
        mac: ("iswitch-macos-0.0.1.tar.gz", "e32369d02c086f9c8674359957e8b061a108f8744862f6cb463830d3ae3b30c1"),
        win: ("", ""),
        host: "",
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
    Value::Array(
        ADDONS
            .iter()
            .map(|a| {
                let app = installed_app(a.id);
                let running = app.as_deref().is_some_and(is_running);
                let host = app.as_deref().and_then(|p| host_path(a, p));
                json!({ "id": a.id, "name": a.name, "blurb": a.blurb, "version": a.version,
                    "available": !bundle(a).1.is_empty(), "installed": app.is_some(), "running": running,
                    "canShare": host.is_some(), "share": host.map(|_| share_state(a.id)) })
            })
            .collect(),
    )
}

/// "install" (also updates), "open" or "remove".
#[tauri::command(async)]
pub fn addon_action(id: String, action: String) -> Result<(), String> {
    let a = ADDONS.iter().find(|a| a.id == id).ok_or("Unknown add-on.")?;
    match action.as_str() {
        "install" => install(a),
        "open" => open(&installed_app(a.id).ok_or(format!("{} isn't installed.", a.name))?),
        "share" => {
            let app = installed_app(a.id).ok_or(format!("{} isn't installed.", a.name))?;
            share_start(a.id, &host_path(a, &app).ok_or("This add-on can't share this computer.")?)
        }
        "unshare" => {
            share_stop(a.id);
            Ok(())
        }
        "pair-yes" | "pair-no" => share_answer(a.id, action == "pair-yes"),
        "remove" => {
            share_stop(a.id);
            if let Some(app) = installed_app(a.id) {
                quit(&app);
            }
            std::fs::remove_dir_all(home(a.id)).map_err(|e| format!("{} couldn't be removed: {e}", a.name))
        }
        _ => Err("Unknown add-on action.".into()),
    }
}

/// Each add-on gets its own folder: ~/Applications/iStash Add-ons/<id> on a Mac, %LOCALAPPDATA%\iStash\addons\<id>.
fn home(id: &str) -> PathBuf {
    let base = if cfg!(windows) {
        PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("iStash").join("addons")
    } else {
        PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("Applications").join("iStash Add-ons")
    };
    base.join(id)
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
        if let Some(app) = installed_app(a.id) {
            quit(&app); // an open old copy is quit first so its files can be replaced
        }
        place(&tar, sha, &home(a.id)).map_err(|e| format!("{}: {e}", a.name))
    })();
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

/// A running sharing program: iStash reads its output for the link and pairing requests, and answers those on its
/// input, the way its Terminal user would. shortcut: parses iView's printed lines; switch to a JSON event output
/// when iView offers one.
struct Share {
    child: std::process::Child,
    state: std::sync::Arc<Mutex<Value>>,
}

static SHARES: Mutex<Vec<(&'static str, Share)>> = Mutex::new(Vec::new());

fn share_state(id: &str) -> Value {
    let mut shares = SHARES.lock().unwrap();
    if let Some(i) = shares.iter_mut().position(|(sid, sh)| *sid == id && sh.child.try_wait().is_ok_and(|e| e.is_none())) {
        let mut v = shares[i].1.state.lock().unwrap().clone();
        v["on"] = json!(true);
        return v;
    }
    shares.retain(|(sid, _)| *sid != id); // ended on its own
    json!({ "on": false })
}

fn share_start(id: &str, host: &Path) -> Result<(), String> {
    let id = ADDONS.iter().find(|a| a.id == id).map(|a| a.id).ok_or("Unknown add-on.")?;
    if share_state(id)["on"] == true {
        return Ok(());
    }
    let mut child = cmd(&host.to_string_lossy())
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("Couldn't start sharing: {e}"))?;
    let state = std::sync::Arc::new(Mutex::new(json!({})));
    for out in [child.stdout.take().map(|o| Box::new(o) as Box<dyn std::io::Read + Send>),
                child.stderr.take().map(|e| Box::new(e) as Box<dyn std::io::Read + Send>)].into_iter().flatten() {
        let st = state.clone();
        std::thread::spawn(move || {
            for line in std::io::BufRead::lines(std::io::BufReader::new(out)).map_while(Result::ok) {
                read_host_line(&mut st.lock().unwrap(), &line);
            }
        });
    }
    SHARES.lock().unwrap().push((id, Share { child, state }));
    Ok(())
}

fn share_stop(id: &str) {
    let mut shares = SHARES.lock().unwrap();
    for (_, sh) in shares.iter_mut().filter(|(sid, _)| *sid == id) {
        let _ = sh.child.kill();
        let _ = sh.child.wait();
    }
    shares.retain(|(sid, _)| *sid != id);
}

fn share_answer(id: &str, yes: bool) -> Result<(), String> {
    use std::io::Write;
    let mut shares = SHARES.lock().unwrap();
    let sh = shares.iter_mut().find(|(sid, _)| *sid == id).map(|(_, s)| s).ok_or("Sharing isn't on.")?;
    let stdin = sh.child.stdin.as_mut().ok_or("Sharing can't be answered.")?;
    stdin.write_all(if yes { b"y\n" } else { b"n\n" }).map_err(|e| e.to_string())?;
    sh.state.lock().unwrap()["ask"] = Value::Null;
    Ok(())
}

/// Keeps what the page shows from the host's output: its link, a pairing question or code, and the last event.
fn read_host_line(st: &mut Value, line: &str) {
    let quoted = |l: &str| l.split('"').nth(1).map(str::to_string);
    let word_after = |l: &str, key: &str| l.split(key).nth(1).and_then(|r| r.split_whitespace().next()).map(|w| w.trim_end_matches(['?', '.']).to_string());
    if let Some(url) = line.split("Open on another device: ").nth(1) {
        st["url"] = json!(url.trim());
    } else if line.contains("wants to pair") {
        st["ask"] = json!({ "name": quoted(line), "code": word_after(line, "Does it show") });
    } else if line.starts_with("Pairing code for") {
        st["code"] = json!({ "name": quoted(line), "code": line.rsplit(": ").next().map(str::trim) });
    } else if line.starts_with("Paired: ") || line == "Accepted." || line == "Declined." {
        st["ask"] = Value::Null;
        st["code"] = Value::Null;
        st["last"] = json!(line.trim());
    } else if line.ends_with(" is watching") || line.ends_with(" left") || line.starts_with("Too many wrong codes") {
        st["last"] = json!(line.trim());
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

fn open(app: &Path) -> Result<(), String> {
    let r = if cfg!(windows) { cmd(&app.to_string_lossy()).spawn() } else { cmd("/usr/bin/open").arg(app).spawn() };
    r.map(drop).map_err(|e| format!("Couldn't open it: {e}"))
}

/// Matches the app's own executable path, so a same-named app elsewhere doesn't count.
fn is_running(app: &Path) -> bool {
    if cfg!(windows) {
        let name = app.file_name().unwrap_or_default().to_string_lossy().to_string();
        cmd("tasklist").args(["/FI", &format!("IMAGENAME eq {name}"), "/NH"]).output()
            .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).to_ascii_lowercase().contains(&name.to_ascii_lowercase()))
    } else {
        cmd("/usr/bin/pgrep").arg("-f").arg(format!("{}/Contents/MacOS/", app.display())).status().is_ok_and(|s| s.success())
    }
}

fn quit(app: &Path) {
    if cfg!(windows) {
        let name = app.file_name().unwrap_or_default().to_string_lossy().to_string();
        let _ = cmd("taskkill").args(["/IM", &name]).status();
    } else {
        let _ = cmd("/usr/bin/pkill").arg("-f").arg(format!("{}/Contents/MacOS/", app.display())).status();
    }
    std::thread::sleep(std::time::Duration::from_millis(800));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_only_a_full_hash() {
        let h = "2c49165604243053a0b35de5de245769d8b74334e09fa415602ef4c0bb668ef5";
        let out = if cfg!(windows) { format!("SHA256 hash of x:\n{h}\nCertUtil: done\n") } else { format!("{h}  /tmp/x\n") };
        assert_eq!(parse_sha(&out).as_deref(), Some(h));
        assert_eq!(parse_sha("deadbeef  /tmp/x\n"), None);
        assert_eq!(parse_sha(""), None);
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
        read_host_line(&mut st, "iView: 1 display(s) (1920x1080). Open on another device: https://192.168.0.122:47900/");
        assert_eq!(st["url"], "https://192.168.0.122:47900/");
        read_host_line(&mut st, "The app on \"WAJED\" wants to pair. Does it show 482913? Type y and Enter to accept, n to decline.");
        assert_eq!(st["ask"], json!({ "name": "WAJED", "code": "482913" }));
        read_host_line(&mut st, "Pairing code for \"Pixel 7\": 118204");
        assert_eq!(st["code"]["code"], "118204");
        read_host_line(&mut st, "Paired: WAJED (id ab12)");
        assert!(st["ask"].is_null() && st["code"].is_null());
        read_host_line(&mut st, "WAJED is watching");
        assert_eq!(st["last"], "WAJED is watching");
    }

    #[cfg(unix)]
    #[test]
    fn runs_a_host_and_answers_its_pairing_question() {
        use std::os::unix::fs::PermissionsExt;
        let script = std::env::temp_dir().join(format!("istash-fake-host-{}", std::process::id()));
        std::fs::write(&script, "#!/bin/sh\necho 'iView: 1 display(s) (1x1). Open on another device: https://h:1/'\necho 'The app on \"P\" wants to pair. Does it show 123456? Type y'\nread a; [ \"$a\" = y ] && echo Accepted.\nsleep 30\n").unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        share_start("iview", &script).unwrap();
        let wait = |f: &dyn Fn(&Value) -> bool| (0..50).any(|_| { std::thread::sleep(std::time::Duration::from_millis(50)); f(&share_state("iview")) });
        assert!(wait(&|v| v["ask"]["code"] == "123456" && v["url"] == "https://h:1/"));
        share_answer("iview", true).unwrap();
        assert!(wait(&|v| v["last"] == "Accepted."));
        share_stop("iview");
        assert_eq!(share_state("iview")["on"], false);
        let _ = std::fs::remove_file(&script);
    }

    #[test]
    fn unpublished_addons_are_not_installable() {
        assert!(ADDONS.iter().all(|a| bundle(a).1.is_empty() || bundle(a).1.len() == 64));
        assert!(install(&ADDONS[0]).is_err() || !bundle(&ADDONS[0]).1.is_empty());
    }
}

#[cfg(test)]
mod live {
    /// Downloads and installs the real published Switch bundle; run with HOME pointing at a scratch folder.
    #[test]
    #[ignore]
    fn installs_the_published_switch() {
        let a = super::ADDONS.iter().find(|a| a.id == "iswitch").unwrap();
        super::install(a).unwrap();
        assert!(super::installed_app("iswitch").is_some());
    }
}
