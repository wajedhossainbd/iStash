#![cfg(windows)]
//! WinStash: the engine's Windows parts on the real file system (temporary folders only).

use std::fs;
use std::path::{Path, PathBuf};
use stowaway_core::rules::{self, Catalog, Verdict};
use stowaway_core::{fsx, metrics, procs, scan};

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("winstash-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn copy_verify_and_junctions() {
    let d = tmp("copy");
    let src = d.join("src");
    fs::create_dir_all(src.join("sub/deeper")).unwrap();
    fs::write(src.join("a.txt"), "hello").unwrap();
    fs::write(src.join("sub/deeper/b.bin"), vec![7u8; 100_000]).unwrap();
    let outside = d.join("outside");
    fs::create_dir_all(&outside).unwrap();
    fsx::junction(&outside, &src.join("sub/jn")).unwrap();

    assert!(fsx::copy_tree(&src, &d.join("dst")).unwrap().is_empty());
    let t = fsx::verify(&src, &d.join("dst")).unwrap();
    assert_eq!(t.files, 3, "two files and the junction");
    assert!(d.join("dst/sub/jn").is_symlink(), "links copied as links");
    assert_eq!(fsx::read_link(&d.join("dst/sub/jn")).unwrap(), outside, "same target, no \\\\?\\ prefix");
    assert!(fsx::copy_tree(&src, &d.join("dst")).is_err(), "never overwrites");

    fs::write(d.join("dst/sub/deeper/b.bin"), vec![8u8; 100_000]).unwrap();
    assert!(fsx::verify(&src, &d.join("dst")).unwrap_err().0.contains("contents"));

    // A junction is followed like the folder, and removing it leaves the target alone.
    let link = d.join("link");
    fsx::link(&src, &link).unwrap();
    assert_eq!(fs::read_to_string(link.join("a.txt")).unwrap(), "hello");
    fsx::unlink(&link).unwrap();
    assert!(!fsx::lexists(&link) && src.join("a.txt").exists());

    // Read-only files are deleted too.
    let ro = d.join("dst/a.txt");
    let mut p = fs::metadata(&ro).unwrap().permissions();
    p.set_readonly(true);
    fs::set_permissions(&ro, p).unwrap();
    fsx::remove_tree(&d.join("dst")).unwrap();
    fs::remove_dir_all(&d).unwrap();
}

#[test]
fn volume_facts() {
    let v = fsx::volume(&std::env::temp_dir()).unwrap();
    assert!(v.mount.to_string_lossy().ends_with(":\\") && v.free > 0 && v.total >= v.free);
    assert_eq!(v.fstype, "NTFS");
    assert!(v.can_hold());
    assert!(!fsx::is_other_drive(&v.mount, &v), "the system drive is not a place to move to");
}

#[test]
fn windows_rules() {
    let cat = Catalog::new(r"C:\Users\x");
    let rel = cat.rel_of(Path::new(r"C:\Users\x\AppData\Local\npm-cache"));
    assert_eq!(rel, "AppData/Local/npm-cache");
    assert_eq!(cat.classify(&rel).0, Verdict::Move);
    assert_eq!(cat.show(Path::new(r"C:\Users\x\.cargo\registry")), "~/.cargo/registry");
    assert_eq!(cat.classify("Documents/Projects").0, Verdict::Keep);
    assert_eq!(cat.classify("AppData/Local/Packages/Spotify").0, Verdict::Keep);
    assert_eq!(cat.classify("AppData/Local/Docker").0, Verdict::App);
    assert!(rules::never_move("AppData/Roaming") && rules::never_move("OneDrive - Work"));
    assert!(rules::never_read("AppData/Local/Packages/x"));
    let (app, rx) = cat.owner("AppData/Roaming/Slack");
    assert_eq!(app, "Slack");
    let rx = regex::Regex::new(&rx.unwrap()).unwrap();
    assert!(rx.is_match(r"C:\Users\x\AppData\Local\slack\app-4.41\slack.exe"));
    assert!(!rx.is_match(r"C:\Program Files\Slacker\x.exe"));
    for r in rules::builtin_recipes() {
        if let Some(rx) = &r.running {
            regex::Regex::new(rx).unwrap_or_else(|e| panic!("{}: {e}", r.id));
        }
    }
}

#[test]
fn names_and_drives() {
    assert_eq!(procs::app_of(r"C:\Program Files\nodejs\node.exe"), "Node.js");
    assert_eq!(procs::app_of(r"C:\Program Files\Docker\Docker\Docker Desktop.exe"), "Docker Desktop");
    assert_eq!(scan::drive_of(Path::new(r"E:\Stowaway\.cargo")), Some("E:".into()));
    assert_eq!(scan::drive_of(Path::new(r"\\?\E:\Stowaway\.cargo")), Some("E:".into()));
    let system = std::env::var("SystemDrive").unwrap();
    assert_eq!(scan::drive_of(&Path::new(&format!(r"{system}\x"))), None);
    assert_eq!(fsx::drive_root("E:"), Path::new(r"E:\"));
}

#[test]
fn live_tables_and_sample() {
    let table = procs::process_table();
    assert!(table.len() > 10, "{} processes", table.len());
    assert!(table.iter().any(|p| p.cmd.to_lowercase().ends_with("explorer.exe")));
    let mut s = metrics::Sampler::new();
    let a = s.sample();
    std::thread::sleep(std::time::Duration::from_millis(500));
    let b = s.sample();
    assert!(a.mem_total > 1 << 30 && b.mem_free_pct > 0.0 && b.mem_free_pct < 100.0);
    assert!(b.cpu_pct >= 0.0 && b.cpu_pct <= 100.0);
    assert!(b.disk_free > 0 && b.swap_total >= b.swap_used);
    assert!(b.apps.iter().any(|a| a.rss > 0));
}
