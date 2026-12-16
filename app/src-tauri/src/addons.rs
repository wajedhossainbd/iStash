//! Add-ons: the i* family apps (iView, iSwitch, iRemote) that iStash / WinStash installs and opens for the user.
//! Each add-on is its own app from its own private repository; iStash only downloads the prebuilt bundle from the
//! add-on's release in the public iStash repository, checks it against the SHA-256 pinned below, unpacks it into a
//! folder of the user's (no admin rights), and opens it. The add-on itself is single-instance, so opening it from
//! iStash or on its own gives the same running app. Fingit stays in fingit.rs (it needs root and a lock-screen part).

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;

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
    },
    Addon {
        id: "iswitch",
        name: "Switch",
        blurb: "One mouse and keyboard for all your devices. Drag files and copy and paste between them.",
        version: "0.0.1",
        mac: ("iswitch-macos-0.0.1.tar.gz", "e32369d02c086f9c8674359957e8b061a108f8744862f6cb463830d3ae3b30c1"),
        win: ("", ""),
    },
    Addon {
        id: "iremote",
        name: "Remote",
        blurb: "See and control another computer from anywhere, with zoom, from a computer or a phone.",
        version: "",
        mac: ("", ""),
        win: ("", ""),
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
                json!({ "id": a.id, "name": a.name, "blurb": a.blurb, "version": a.version,
                    "available": !bundle(a).1.is_empty(), "installed": app.is_some(), "running": running })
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
        "remove" => {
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
