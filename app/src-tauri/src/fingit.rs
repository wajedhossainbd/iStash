//! Phone unlock, powered by Fingit: unlock this Mac's lock screen with an Android phone's fingerprint.
//! Fingit runs on its own (a root LaunchDaemon plus a lock-screen Authorization Plugin); iStash only installs it,
//! pairs a phone through fingitd's local pair socket, and removes it, always with Fingit's own scripts.
//! Its files come from the "fingit" release of the public iStash repository, checked against FINGIT_SHA256 before
//! anything runs. Password and Touch ID login keep working: the plugin only allows a verified phone unlock.

use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::Command;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

const DAEMON: &str = "/usr/local/bin/fingitd";
const CLI: &str = "/usr/local/bin/fingit";
/// fingitd 1.1+: pairs the caller's own account once its password checks out, so no Terminal or sudo is needed.
const PAIR_SOCK: &str = "/var/run/fingit-pair.sock";
const PLIST: &str = "/Library/LaunchDaemons/dev.fingit.daemon.plist";
const PLUGIN: &str = "/Library/Security/SecurityAgentPlugins/FingitAuthPlugin.bundle";
const PORT: &str = "47821";
const RELEASE: &str = "https://github.com/wajedhossainbd/iStash/releases/download/fingit";
/// Each Fingit version gets its own file name, so older iStash copies keep finding the file their hash matches.
const TARBALL: &str = "fingit-macos-1.1.1.tar.gz";
/// Made by `scripts/fingit-bundle.sh`; change it together with TARBALL.
const FINGIT_SHA256: &str = "2c49165604243053a0b35de5de245769d8b74334e09fa415602ef4c0bb668ef5";

/// Installed, running, whether it can pair from iStash (older Fingit can't), and the Android app's QR code.
#[tauri::command(async)]
pub fn fingit_status() -> Value {
    let installed = [DAEMON, CLI, PLIST, PLUGIN].iter().all(|p| Path::new(p).exists());
    let netstat = Command::new("/usr/sbin/netstat").args(["-anp", "tcp"]).output();
    let running = installed && netstat.is_ok_and(|o| listening(&String::from_utf8_lossy(&o.stdout)));
    json!({ "installed": installed, "running": running, "canPair": Path::new(PAIR_SOCK).exists(),
        "signed": installed && signed(DAEMON), "apkQr": apk_qr() })
}

/// fingitd signed with a certificate (1.1.1+) keeps its Accessibility permission through updates; an ad-hoc one
/// lost it with every new build, so the lock screen needed a key press after a phone unlock.
fn signed(path: &str) -> bool {
    Command::new("/usr/bin/codesign").args(["-d", "-r-", path]).output()
        .is_ok_and(|o| has_cert_requirement(&String::from_utf8_lossy(&o.stdout)) || has_cert_requirement(&String::from_utf8_lossy(&o.stderr)))
}

fn has_cert_requirement(out: &str) -> bool {
    out.contains("certificate root = H")
}

/// "install" (also updates an older Fingit) or "remove".
#[tauri::command(async)]
pub fn fingit_action(action: String) -> Result<(), String> {
    match action.as_str() {
        "install" => admin_script("install-macos.sh", "iStash needs your password to set up phone unlock."),
        "remove" => admin_script("uninstall-macos.sh", "iStash needs your password to remove phone unlock."),
        _ => Err("Unknown phone unlock action.".into()),
    }
}

/// The open pairing: the reader waits for fingitd's result; the second handle lets Cancel close it from another call.
/// The number tells a finished wait apart from a newer pairing started after Cancel.
static PAIRING: Mutex<Option<(u64, BufReader<UnixStream>, UnixStream)>> = Mutex::new(None);
static PAIRINGS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Starts pairing this Mac's current user with the login password and returns the pairing QR code as SVG.
/// The password goes only to fingitd, over a local socket; iStash keeps no copy.
#[tauri::command(async)]
pub fn fingit_pair_start(password: String) -> Result<String, String> {
    fingit_pair_cancel();
    let mut sock =
        UnixStream::connect(PAIR_SOCK).map_err(|_| "Phone unlock isn't running. Set it up again.".to_string())?;
    sock.set_read_timeout(Some(Duration::from_secs(15))).ok();
    let mut line = json!({ "password": password }).to_string();
    line.push('\n');
    sock.write_all(line.as_bytes()).map_err(|e| e.to_string())?;
    let cancel = sock.try_clone().map_err(|e| e.to_string())?;
    let mut reader = BufReader::new(sock);
    let reply = read_reply(&mut reader)?;
    let qr = reply["qr"].as_str().ok_or_else(|| pair_error(&reply))?;
    let svg = qrcode::QrCode::new(qr)
        .map_err(|e| e.to_string())?
        .render::<qrcode::render::svg::Color>()
        .min_dimensions(220, 220)
        .build();
    reader.get_ref().set_read_timeout(Some(Duration::from_secs(150))).ok(); // the code lives 120 s
    let n = PAIRINGS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    *PAIRING.lock().unwrap() = Some((n, reader, cancel));
    Ok(svg)
}

/// Waits until the phone finishes pairing; returns the phone's name.
#[tauri::command(async)]
pub fn fingit_pair_wait() -> Result<String, String> {
    let (n, mut reader) = match PAIRING.lock().unwrap().as_ref() {
        Some((n, r, _)) => (*n, BufReader::new(r.get_ref().try_clone().map_err(|e| e.to_string())?)),
        None => return Err("Cancelled.".into()),
    };
    let reply = read_reply(&mut reader);
    let mut open = PAIRING.lock().unwrap();
    if open.as_ref().is_some_and(|p| p.0 == n) {
        open.take();
    }
    drop(open);
    let reply = reply?;
    match reply["ok"].as_bool() {
        Some(true) => Ok(reply["phone"].as_str().unwrap_or("your phone").to_string()),
        _ => Err(pair_error(&reply)),
    }
}

/// Closing the socket tells fingitd to stop listening for the phone.
#[tauri::command(async)]
pub fn fingit_pair_cancel() {
    if let Some((_, _, s)) = PAIRING.lock().unwrap().take() {
        let _ = s.shutdown(std::net::Shutdown::Both);
    }
}

fn read_reply(reader: &mut impl BufRead) -> Result<Value, String> {
    let mut line = String::new();
    match reader.read_line(&mut line) {
        Ok(0) | Err(_) => Err("Pairing stopped. Try again.".into()),
        Ok(_) => {
            serde_json::from_str(&line).map_err(|_| "Phone unlock sent an answer iStash doesn't understand.".into())
        }
    }
}

fn pair_error(reply: &Value) -> String {
    match reply["error"].as_str().unwrap_or("") {
        "wrong_password" => "That isn't the password for this Mac. Try again.".into(),
        "timeout" => "The code expired before the phone scanned it. Try again.".into(),
        "bad_request" => "Phone unlock couldn't read the request. Try again.".into(),
        other if !other.is_empty() => format!("Pairing failed: {other}"),
        _ => "Pairing failed. Try again.".into(),
    }
}

/// Whether netstat lists something listening on Fingit's port, on any address.
fn listening(netstat: &str) -> bool {
    netstat
        .lines()
        .any(|l| l.contains("LISTEN") && l.split_whitespace().nth(3).is_some_and(|a| a.ends_with(&format!(".{PORT}"))))
}

fn apk_qr() -> &'static str {
    static QR: OnceLock<String> = OnceLock::new();
    QR.get_or_init(|| {
        qrcode::QrCode::new(format!("{RELEASE}/fingit-android.apk"))
            .map(|c| c.render::<qrcode::render::svg::Color>().min_dimensions(160, 160).build())
            .unwrap_or_default()
    })
}

/// Downloads Fingit's files, checks them against FINGIT_SHA256, and runs one of its scripts as root.
fn admin_script(script: &str, prompt: &str) -> Result<(), String> {
    let dir = std::env::temp_dir().join(format!("istash-fingit-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let result = (|| {
        let tar = dir.join(TARBALL);
        let got = Command::new("/usr/bin/curl")
            .args(["-fsSL", "--max-time", "120", "-o"])
            .arg(&tar)
            .arg(format!("{RELEASE}/{TARBALL}"))
            .status()
            .map_err(|e| e.to_string())?;
        if !got.success() {
            return Err("Fingit couldn't be downloaded. Nothing was changed.".to_string());
        }
        let sum = Command::new("/usr/bin/shasum").args(["-a", "256"]).arg(&tar).output().map_err(|e| e.to_string())?;
        if !matches_sha(&String::from_utf8_lossy(&sum.stdout), FINGIT_SHA256) {
            return Err("The downloaded Fingit files didn't match. Nothing was changed.".into());
        }
        let x = Command::new("/usr/bin/tar")
            .arg("-xzf")
            .arg(&tar)
            .arg("-C")
            .arg(&dir)
            .status()
            .map_err(|e| e.to_string())?;
        if !x.success() {
            return Err("Fingit's files couldn't be unpacked. Nothing was changed.".into());
        }
        let path = dir.join("scripts").join(script);
        let path = path
            .to_str()
            .filter(|p| !p.contains('\'') && !p.contains('"'))
            .ok_or("The temporary folder can't be used.")?;
        let apple =
            format!("do shell script \"/bin/bash '{path}'\" with prompt \"{prompt}\" with administrator privileges");
        let out = Command::new("/usr/bin/osascript").args(["-e", &apple]).output().map_err(|e| e.to_string())?;
        if out.status.success() {
            Ok(())
        } else if String::from_utf8_lossy(&out.stderr).contains("-128") {
            Err("Cancelled. Nothing was changed.".into())
        } else {
            Err(format!("Fingit's {script} failed: {}", String::from_utf8_lossy(&out.stderr).trim()))
        }
    })();
    let _ = std::fs::remove_dir_all(&dir);
    result
}

/// `shasum` prints "<hex>  <file>"; only an exact match of the first field counts.
fn matches_sha(shasum_out: &str, want: &str) -> bool {
    shasum_out.split_whitespace().next() == Some(want)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sees_the_daemon_listening() {
        let out = "Proto Recv-Q Send-Q  Local Address          Foreign Address        (state)\n\
                   tcp4       0      0  *.47821                *.*                    LISTEN\n";
        assert!(listening(out));
        assert!(!listening(
            "tcp4  0  0  *.47822  *.*  LISTEN\ntcp4  0  0  10.0.0.2.47821  10.0.0.9.51000  ESTABLISHED\n"
        ));
    }

    #[test]
    fn checksum_must_match_exactly() {
        assert!(matches_sha(&format!("{FINGIT_SHA256}  /tmp/x.tar.gz\n"), FINGIT_SHA256));
        assert!(!matches_sha("deadbeef  /tmp/x.tar.gz\n", FINGIT_SHA256));
        assert!(!matches_sha("", FINGIT_SHA256));
    }

    #[test]
    fn tells_a_certificate_signature_from_an_ad_hoc_one() {
        assert!(has_cert_requirement(r#"designated => identifier fingitd and certificate root = H"b2f7c1d987bd65d0faec0df0abb245c057c33f1f""#));
        assert!(!has_cert_requirement(r#"designated => cdhash H"0123abcd""#));
        assert!(!has_cert_requirement(""));
    }

    #[test]
    fn qr_code_is_an_svg() {
        assert!(apk_qr().starts_with("<?xml") && apk_qr().contains("<svg"));
    }

    #[test]
    fn rejects_unknown_actions() {
        assert!(fingit_action("rm -rf".into()).is_err());
        assert!(fingit_action("pair".into()).is_err());
    }

    #[test]
    fn pairing_errors_read_plainly() {
        assert!(pair_error(&json!({"ok": false, "error": "wrong_password"})).contains("password"));
        assert!(pair_error(&json!({"ok": false, "error": "timeout"})).contains("expired"));
        assert_eq!(pair_error(&json!({})), "Pairing failed. Try again.");
    }

    #[test]
    fn wait_without_pairing_is_cancelled() {
        assert_eq!(fingit_pair_wait(), Err("Cancelled.".to_string()));
    }
}
