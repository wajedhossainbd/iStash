//! Phone unlock on Windows, powered by Fingit for Windows: a LocalSystem service (`FingitService`) and a lock-screen
//! credential provider. As on the Mac, WinStash only installs it, pairs a phone through the service's local pair pipe
//! (`\\.\pipe\fingit-pair`), and removes it, always with Fingit's own scripts. The files come from the "fingit" release
//! of the public iStash repository, checked against FINGIT_SHA256 before anything runs. Installing needs administrator
//! rights once (Windows asks); the password, PIN and Windows Hello keep working.

use crate::win::cmd;
use serde_json::{json, Value};
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const PIPE: &str = r"\\.\pipe\fingit-pair";
const RELEASE: &str = "https://github.com/wajedhossainbd/iStash/releases/download/fingit";
/// Each Fingit version gets its own file name, so older WinStash copies keep finding the file their hash matches.
const TARBALL: &str = "fingit-windows-1.1.1.tar.gz";
/// Made by `scripts/fingit-bundle-windows.ps1`; change it together with TARBALL.
const FINGIT_SHA256: &str = "f7f1520344328e348814ab4f35f5871c851052450ede51ed745d93d421879edf";
const CP_KEY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Authentication\Credential Providers\{41A8D037-EEF6-41F7-B8D7-E66CA36DAA94}";

fn program_dir() -> std::path::PathBuf {
    Path::new(&std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into())).join("Fingit")
}

/// Installed (service program and lock-screen tile), running, whether it can pair, and the Android app's QR code.
#[tauri::command(async)]
pub fn fingit_status() -> Value {
    let tile = cmd("reg").args(["query", &format!(r"HKLM\{CP_KEY}")]).output().is_ok_and(|o| o.status.success());
    let installed = tile && program_dir().join("fingit-service.exe").exists();
    let sc = cmd("sc").args(["query", "FingitService"]).output();
    let running = installed && sc.is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("RUNNING"));
    json!({ "installed": installed, "running": running, "canPair": running, "apkQr": apk_qr() })
}

/// "install" (also updates) or "remove".
#[tauri::command(async)]
pub fn fingit_action(action: String) -> Result<(), String> {
    match action.as_str() {
        "install" => admin_script("install-windows.ps1"),
        "remove" => admin_script("uninstall-windows.ps1"),
        _ => Err("Unknown phone unlock action.".into()),
    }
}

/// The open pairing and its number (tells a finished wait apart from a newer pairing started after Cancel).
/// Dropping the pipe tells the service to stop listening for the phone.
static PAIRING: Mutex<Option<(u64, File)>> = Mutex::new(None);
static PAIRINGS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Starts pairing the signed-in Windows account with its password and returns the pairing QR code as SVG.
/// The password goes only to Fingit's service, over a local pipe that rejects other computers; WinStash keeps no copy.
#[tauri::command(async)]
pub fn fingit_pair_start(password: String) -> Result<String, String> {
    fingit_pair_cancel();
    let mut pipe =
        std::fs::OpenOptions::new().read(true).write(true).open(PIPE).map_err(|e| match e.raw_os_error() {
            Some(231) => "Another pairing is in progress. Try again in a moment.".to_string(), // ERROR_PIPE_BUSY
            _ => "Phone unlock isn't running. Set it up again.".to_string(),
        })?;
    let mut line = json!({ "password": password }).to_string();
    line.push('\n');
    pipe.write_all(line.as_bytes()).map_err(|e| e.to_string())?;
    let reply = read_reply(&mut BufReader::new(&pipe))?; // a wrong password takes the service 2 s
    let qr = reply["qr"].as_str().ok_or_else(|| pair_error(&reply))?;
    let svg = qrcode::QrCode::new(qr)
        .map_err(|e| e.to_string())?
        .render::<qrcode::render::svg::Color>()
        .min_dimensions(220, 220)
        .build();
    let n = PAIRINGS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    *PAIRING.lock().unwrap() = Some((n, pipe));
    Ok(svg)
}

/// Waits until the phone finishes pairing; returns the phone's name. Polls instead of blocking in a read, so Cancel
/// (which drops the pipe) is never stuck behind this call.
#[tauri::command(async)]
pub fn fingit_pair_wait() -> Result<String, String> {
    let n = PAIRING.lock().unwrap().as_ref().map(|p| p.0).ok_or("Cancelled.")?;
    let end = Instant::now() + Duration::from_secs(150); // the code lives 120 s
    let reply = loop {
        {
            let open = PAIRING.lock().unwrap();
            let Some((_, pipe)) = open.as_ref().filter(|p| p.0 == n) else { return Err("Cancelled.".into()) };
            match available(pipe) {
                Some(0) => {}
                Some(_) => break read_reply(&mut BufReader::new(pipe)),
                None => break Err("Pairing stopped. Try again.".into()),
            }
        }
        if Instant::now() >= end {
            break Err("The code expired before the phone scanned it. Try again.".into());
        }
        std::thread::sleep(Duration::from_millis(250));
    };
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

#[tauri::command(async)]
pub fn fingit_pair_cancel() {
    PAIRING.lock().unwrap().take();
}

/// Bytes waiting in the pipe, or None once the service has closed it.
fn available(pipe: &File) -> Option<u32> {
    let mut n = 0u32;
    // SAFETY: a live pipe handle; only the byte count is read.
    let ok = unsafe {
        windows_sys::Win32::System::Pipes::PeekNamedPipe(
            pipe.as_raw_handle(),
            std::ptr::null_mut(),
            0,
            std::ptr::null_mut(),
            &mut n,
            std::ptr::null_mut(),
        )
    };
    (ok != 0).then_some(n)
}

fn read_reply(reader: &mut impl BufRead) -> Result<Value, String> {
    let mut line = String::new();
    match reader.take(64 * 1024).read_line(&mut line) {
        Ok(0) | Err(_) => Err("Pairing stopped. Try again.".into()),
        Ok(_) => {
            serde_json::from_str(&line).map_err(|_| "Phone unlock sent an answer WinStash doesn't understand.".into())
        }
    }
}

fn pair_error(reply: &Value) -> String {
    match reply["error"].as_str().unwrap_or("") {
        "wrong_password" => "That isn't the password for this PC. Try again.".into(),
        "timeout" => "The code expired before the phone scanned it. Try again.".into(),
        "bad_request" => "Phone unlock couldn't read the request. Try again.".into(),
        other if !other.is_empty() => format!("Pairing failed: {other}"),
        _ => "Pairing failed. Try again.".into(),
    }
}

/// Downloads Fingit's files, checks them against FINGIT_SHA256, and runs one of its scripts as administrator
/// (Windows shows its own permission prompt).
fn admin_script(script: &str) -> Result<(), String> {
    let dir = std::env::temp_dir().join(format!("winstash-fingit-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let result = (|| {
        let tar = dir.join(TARBALL);
        let got = cmd("curl.exe")
            .args(["-fsSL", "--max-time", "120", "-o"])
            .arg(&tar)
            .arg(format!("{RELEASE}/{TARBALL}"))
            .status()
            .map_err(|e| e.to_string())?;
        if !got.success() {
            return Err("Fingit couldn't be downloaded. Nothing was changed.".to_string());
        }
        let sum = cmd("certutil").arg("-hashfile").arg(&tar).arg("SHA256").output().map_err(|e| e.to_string())?;
        if !matches_sha(&String::from_utf8_lossy(&sum.stdout), FINGIT_SHA256) {
            return Err("The downloaded Fingit files didn't match. Nothing was changed.".into());
        }
        let x = cmd("tar.exe").arg("-xzf").arg(&tar).arg("-C").arg(&dir).status().map_err(|e| e.to_string())?;
        if !x.success() {
            return Err("Fingit's files couldn't be unpacked. Nothing was changed.".into());
        }
        let d = dir
            .to_str()
            .filter(|p| !p.contains('\'') && !p.contains('"'))
            .ok_or("The temporary folder can't be used.")?;
        let elevated = format!(
            "try {{ $p = Start-Process powershell -Verb RunAs -Wait -PassThru -WindowStyle Hidden -ArgumentList \
             '-NoProfile','-ExecutionPolicy','Bypass','-File','\"{d}\\{script}\"','-From','\"{d}\"'; exit $p.ExitCode }} \
             catch {{ exit 1223 }}"
        );
        let out = cmd("powershell").args(["-NoProfile", "-Command", &elevated]).output().map_err(|e| e.to_string())?;
        match out.status.code() {
            Some(0) => Ok(()),
            Some(1223) => Err("Cancelled. Nothing was changed.".into()), // ERROR_CANCELLED: the permission prompt was declined
            _ => Err(format!("Fingit's {script} failed. Nothing else was changed.")),
        }
    })();
    let _ = std::fs::remove_dir_all(&dir);
    result
}

/// `certutil -hashfile` prints a header line, then the hash (older Windows puts spaces between bytes).
fn matches_sha(certutil_out: &str, want: &str) -> bool {
    certutil_out.lines().nth(1).is_some_and(|l| l.replace(' ', "").trim().eq_ignore_ascii_case(want))
}

fn apk_qr() -> &'static str {
    static QR: OnceLock<String> = OnceLock::new();
    QR.get_or_init(|| {
        qrcode::QrCode::new(format!("{RELEASE}/fingit-android.apk"))
            .map(|c| c.render::<qrcode::render::svg::Color>().min_dimensions(160, 160).build())
            .unwrap_or_default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksum_must_match_exactly() {
        let out = format!(
            "SHA256 hash of x.tar.gz:\r\n{FINGIT_SHA256}\r\nCertUtil: -hashfile command completed successfully.\r\n"
        );
        assert!(matches_sha(&out, FINGIT_SHA256));
        assert!(matches_sha(&out.to_uppercase(), FINGIT_SHA256));
        assert!(!matches_sha("SHA256 hash of x:\r\ndeadbeef\r\n", FINGIT_SHA256));
        assert!(!matches_sha("", FINGIT_SHA256));
    }

    #[test]
    fn rejects_unknown_actions() {
        assert!(fingit_action("pair".into()).is_err());
    }

    #[test]
    fn pairing_errors_read_plainly() {
        assert!(pair_error(&json!({"ok": false, "error": "wrong_password"})).contains("this PC"));
        assert_eq!(pair_error(&json!({})), "Pairing failed. Try again.");
    }

    #[test]
    fn wait_without_pairing_is_cancelled() {
        assert_eq!(fingit_pair_wait(), Err("Cancelled.".to_string()));
    }
}
