# Add-ons

iStash (Mac) and WinStash (Windows) host the family's other apps as add-ons, on the **Add-ons** page:

| Add-on | What it does | How iStash runs it |
|---|---|---|
| Phone unlock (Fingit) | Unlock this computer with an Android phone's fingerprint | Installs Fingit's service with admin rights (`fingit.rs`) |
| View (iView / WinView) | Use another device as a monitor for this one, or mirror a screen | Installs and opens the app (`addons.rs`) |
| Switch (iSwitch / WinSwitch) | One mouse and keyboard for every device; files and copy/paste across them | Installs and opens the app |
| Remote (iRemote / WinRemote) | See and control another computer from anywhere | Installs and opens the app |

Each add-on is its own app, built in its own repository. iStash never builds it from source:

1. The add-on's prebuilt bundle is uploaded to a release of this repository whose tag is the add-on id
   (`iview`, `iswitch`, `iremote`, `fingit`). Mac bundles are signed with the "iStash Self Signed" certificate, so
   macOS keeps their Screen Recording / Accessibility permission across updates.
2. `app/src-tauri/src/addons.rs` pins each bundle's file name and SHA-256. An empty hash shows the add-on as
   "Coming soon".
3. Install downloads the bundle, checks the hash, unpacks it into `~/Applications/iStash Add-ons/<id>` (Mac) or
   `%LOCALAPPDATA%\iStash\addons\<id>` (Windows), with no admin rights, and replaces an older copy only after the new
   one checks out.
4. The add-on app is single-instance, so opening it from iStash or on its own gives the same running app.

## Bundle layout

- Mac: `<id>-macos-<version>.tar.gz` holding one `<Name>.app`.
- Windows: `<id>-windows-<version>.tar.gz` holding a folder with the app's `.exe` and anything it needs.

## Publishing a new add-on version

1. The add-on's repository builds the tarballs with its bundle script.
2. Upload them to the add-on's release here (new file name per version; never replace a file an older iStash pins).
3. Mac: sign it with the signing workflow, then pin the signed file's name and SHA-256 in `addons.rs`.
4. Ship it in a normal iStash release.
