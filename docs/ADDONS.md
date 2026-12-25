# Add-ons

iStash (Mac) and WinStash (Windows) host the family's other apps as add-ons, on the **Add-ons** page:

| Add-on | What it does | How iStash runs it |
|---|---|---|
| Phone unlock (Fingit) | Unlock this computer with an Android phone's fingerprint | Installs Fingit's service with admin rights (`fingit.rs`) |
| View (iView / WinView) | See and control another computer, and let others use this one | Runs `iview --json` for sharing, with `--control` when the user allows it (`addons.rs`); the viewer opens its own window |
| Switch (iSwitch / WinSwitch) | One mouse and keyboard for every device; files and copy/paste across them | Runs `iswitch-engine --json` (`addons.rs`) |
| Remote (iRemote / WinRemote) | See and control another computer from anywhere | Not published yet |

**An add-on is a part of iStash, not a separate app (owner, 16 Dec 2026).** The user adds it on the Add-ons page;
it then gets its own page in iStash's sidebar, and iStash starts and stops its engine. It is stored in iStash's own
data, never in Applications. The same add-on also exists as a standalone app for people without iStash.

Each add-on is built in its own repository. iStash never builds it from source:

1. The add-on's prebuilt bundle is uploaded to a release of this repository whose tag is the add-on id
   (`iview`, `iswitch`, `iremote`, `fingit`). Mac bundles are signed with the "iStash Self Signed" certificate, so
   macOS keeps their Screen Recording / Accessibility permission across updates.
2. `app/src-tauri/src/addons.rs` pins each bundle's file name and SHA-256. An empty hash shows the add-on as
   "Coming soon".
3. Adding it downloads the bundle, checks the hash, and unpacks it into
   `~/Library/Application Support/iStash/addons/<id>` (Mac; marked `.metadata_never_index` so Spotlight and Launchpad
   don't list it) or `%LOCALAPPDATA%\iStash\addons\<id>` (Windows), with no admin rights. An older copy is replaced
   only after the new one checks out. Copies that 0.1.57–0.1.64 put in `~/Applications/iStash Add-ons` are moved
   there on start.
4. Engines are headless programs inside the bundle, run by iStash with `--json`: one JSON event per line on stdout,
   one JSON command per line on stdin. View's is `iview` (`Contents/MacOS/iview`, `iview.exe`). Until an add-on
   has one, its page opens the add-on's own window.

## Bundle layout

- Mac: `<id>-macos-<version>.tar.gz` holding one `<Name>.app`.
- Windows: `<id>-windows-<version>.tar.gz` holding a folder with the app's `.exe` and anything it needs.

## Publishing a new add-on version

1. The add-on's repository builds the tarballs with its bundle script.
2. Upload them to the add-on's release here (new file name per version; never replace a file an older iStash pins).
3. Mac: sign it with the signing workflow, then pin the signed file's name and SHA-256 in `addons.rs`.
4. Ship it in a normal iStash release.
