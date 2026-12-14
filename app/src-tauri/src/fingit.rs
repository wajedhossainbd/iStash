//! Phone unlock, powered by Fingit: unlock this Mac's lock screen with an Android phone's fingerprint.
//! Fingit runs on its own (a root LaunchDaemon plus a lock-screen Authorization Plugin); iStash only installs it,
//! starts pairing and removes it, always with Fingit's own install and uninstall scripts.
//! Its files come from the "fingit" release of the public iStash repository, checked against FINGIT_SHA256 before
//! anything runs. Password and Touch ID login keep working: the plugin only allows a verified phone unlock.

use serde_json::{json, Value};
use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;

const DAEMON: &str = "/usr/local/bin/fingitd";
const CLI: &str = "/usr/local/bin/fingit";
const PLIST: &str = "/Library/LaunchDaemons/dev.fingit.daemon.plist";
const PLUGIN: &str = "/Library/Security/SecurityAgentPlugins/FingitAuthPlugin.bundle";
const PORT: &str = "47821";
const RELEASE: &str = "https://github.com/wajedhossainbd/iStash/releases/download/fingit";
/// Made by `scripts/fingit-bundle.sh`; change it whenever a new fingit-macos.tar.gz is uploaded.
const FINGIT_SHA256: &str = "2feed7ff9ca5c8c65d8a24c45fec773e16e17a6227c245f1c30360cd13afba81";

/// Installed, running, and the QR code that downloads the Android app.
#[tauri::command(async)]
pub fn fingit_status() -> Value {
    let installed = [DAEMON, CLI, PLIST, PLUGIN].iter().all(|p| Path::new(p).exists());
    let netstat = Command::new("/usr/sbin/netstat").args(["-anp", "tcp"]).output();
    let running = installed && netstat.is_ok_and(|o| listening(&String::from_utf8_lossy(&o.stdout)));
    json!({ "installed": installed, "running": running, "apkQr": apk_qr() })
}

/// "install", "pair" or "remove".
#[tauri::command(async)]
pub fn fingit_action(action: String) -> Result<(), String> {
    match action.as_str() {
        "install" => admin_script("install-macos.sh", "iStash needs your password to set up phone unlock."),
        "remove" => admin_script("uninstall-macos.sh", "iStash needs your password to remove phone unlock."),
        "pair" => pair(),
        _ => Err("Unknown phone unlock action.".into()),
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

/// Pairing asks for the login password in a terminal (Fingit never stores it unencrypted) and shows the pairing code.
fn pair() -> Result<(), String> {
    if !Path::new(CLI).exists() {
        return Err("Set up phone unlock first.".into());
    }
    let file = std::env::temp_dir().join("istash-fingit-pair.command");
    std::fs::write(&file, format!("#!/bin/bash\nclear\nsudo {CLI} pair\n")).map_err(|e| e.to_string())?;
    let ok = Command::new("/bin/chmod").arg("700").arg(&file).status().is_ok_and(|s| s.success())
        && Command::new("/usr/bin/open").args(["-a", "Terminal"]).arg(&file).status().is_ok_and(|s| s.success());
    ok.then_some(()).ok_or_else(|| "Terminal didn't open for pairing.".into())
}

/// Downloads Fingit's files, checks them against FINGIT_SHA256, and runs one of its scripts as root.
fn admin_script(script: &str, prompt: &str) -> Result<(), String> {
    let dir = std::env::temp_dir().join(format!("istash-fingit-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let result = (|| {
        let tar = dir.join("fingit-macos.tar.gz");
        let got = Command::new("/usr/bin/curl")
            .args(["-fsSL", "--max-time", "120", "-o"])
            .arg(&tar)
            .arg(format!("{RELEASE}/fingit-macos.tar.gz"))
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
    fn qr_code_is_an_svg() {
        assert!(apk_qr().starts_with("<?xml") && apk_qr().contains("<svg"));
    }

    #[test]
    fn rejects_unknown_actions() {
        assert!(fingit_action("rm -rf".into()).is_err());
    }
}
