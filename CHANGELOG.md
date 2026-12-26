# Changelog

What changed in each release of iStash. The newest is at the top. Releases are published from `main`; each one
updates installed copies through the app itself.

## Unreleased

### Added
- **Copy on one device, paste on another** (Switch 0.0.11): text, pictures, files and folders, on every linked Mac and
  Windows computer. Up to 200 MB is ready to paste at once; more comes when the pointer moves to that device. What a
  password manager copies stays where it is, and the Switch page can turn this off.
- **View is a full remote desktop** (View 0.1.7): use the other computer's mouse and keyboard, in any language, with
  Alt+Tab, Cmd+Tab and the Windows key in full screen. The pointer follows your hand at once, and a bar at the top has
  full screen, special keys, View only and the connection quality.
- **Copy and paste in View**, both ways, files and folders too. Files dropped on the picture go to Downloads there.
- The View and Switch pages say what is missing (a macOS permission, for example) and open the right settings page. When
  a new version of an add-on is ready, its page offers Update.

### Changed
- **View's window no longer shares this computer** when it is opened from iStash. Only the switch on the View page does.
- Allowing or stopping control in View works at once, without ending the session.

### Fixed
- Pairing two new devices with Switch at the same moment could lose one of them.

## 0.1.113 - 26 Dec 2026

### Fixed
- **WinStash sees new versions.** Settings shows a Download button for the new installer; before, checking for updates
  failed with "couldn't reach its update page" whenever there was one.

### Added
- **Switch and View come back on by themselves** when iStash or WinStash starts again, or after an update, if they were
  on. They stay off once you turn them off.
- **Files received through Switch** show a notification, and the Switch page can show the last one in Finder or Explorer.
- **View 0.1.6**: less lag on a slow link, the picture comes back after the Windows lock screen or a Windows permission
  prompt, and View opens on Intel Macs.
- **Switch 0.0.10** on Windows: the pointer no longer gets stuck in a corner of the other device.
- **Switch 0.0.9**: connects straight over your own Wi-Fi even when a VPN such as Tailscale offers a longer way round.
- **View 0.1.5**: a Windows computer uses its graphics card to send its screen when it can, so the picture stays smooth
  while the computer is busy. View's engine also closes with iStash.
- **View 0.1.4**: about 60 frames a second from a Windows laptop (it was 40), a quicker first picture after the screen
  was still, and iView can open at login, minimized (off unless you turn it on).
- **View 0.1.3**: smoother picture on the same Wi-Fi (steady frame pacing, fewer full-frame refreshes, backs off
  when the network drops packets), and watching from away no longer gets stuck at "Connecting". The viewer window can
  also share its own screen; run either it or Share this screen in iStash, not both.
- **Switch 0.0.8: reconnects by itself.** A device that sleeps or drops off the network is connected again when it is
  back. If the device in the middle drops, the pointer returns to this computer. A new device takes a free side.
- **Switch 0.0.6: several devices at once.** Connect a computer and a phone together and place each one left, right,
  above or below this computer or another device (the phone above the laptop); the pointer moves between all of them.
  The pointer on a Windows laptop no longer creeps on scaled displays, and two-finger trackpad scroll works from Windows.
- **Switch** on Windows (WinStash), with copy and paste to and from Windows. Files can be sent from the computer being controlled too. Its page has an on/off switch for copy and paste between devices,
  which iStash remembers, and shows progress while files are sent or received.

### Changed
- iStash uses far less power in the background: the edge widget no longer redraws all day, and the closed menu bar
  panel stops reading.
- **Add-ons are part of iStash now.** Adding one gives it its own page in the sidebar, and it is kept inside iStash's
  data instead of in Applications. View and Switch that were already added move there by themselves.

### Added
- **View: share this computer's screen from iStash.** Start sharing on the Add-ons page; it shows the link to open on
  another device, the pairing code, and Accept/Decline when a device asks to pair.
- **Add-ons page.** Phone unlock moves here from Settings, next to View (use another device as a monitor),
  Switch (one mouse and keyboard, files and copy/paste across devices) and Remote (control a computer from anywhere).
  Each installs as its own app, checked against iStash's release first; the ones still being built show "Coming soon".

### Changed
- **WinStash Phone unlock unlocks without a key press.** Fingit for Windows 1.1.1 signs in as soon as the phone's
  unlock arrives, and setup turns off the Windows lock-screen picture so the sign-in screen is ready (Remove puts it
  back). Fingit now accepts phones on every network type, including Wi-Fi that Windows marks Public. Updating from
  1.1.0 no longer stops halfway when Fingit's service is running.

### Fixed
- **Opening WinStash again shows the window that is already open.** It started a second copy, which stopped the first
  one's Switch and View.
- **WinStash uses much less CPU while open.** It kept listing every running program on its window's own thread.
- **Phone unlock works when the Mac's display is asleep.** The first key press after a phone unlock only woke the
  screen, so the unlock was lost and you had to type the password. Fingit 1.1.2 checks that the lock screen took the
  unlock and presses again (up to 3 times, only while the Mac is still locked). Update phone unlock on the Add-ons page.
- **Phone unlock no longer needs a key press after updates.** macOS dropped fingitd's Accessibility permission with
  every new Fingit, so after a phone unlock the lock screen waited for a key. Fingit 1.1.1 is signed with iStash's
  certificate, so the permission now survives updates. Settings > Phone unlock offers the update; afterwards allow
  fingitd in Accessibility one last time.

### Added
- **Phone unlock in WinStash.** Settings > Phone unlock sets up Fingit for Windows (Windows asks for permission once),
  pairs your Android phone right in WinStash with your Windows password and a code to scan, and removes it again. The
  lock screen gets a Fingit option; your password, PIN and Windows Hello keep working.

### Added
- **WinStash**, the Windows version, from the same code. It moves app data (AppData caches, models, SDKs) to another
  drive and leaves a junction behind, so apps keep working; no administrator rights or Developer Mode needed. It has
  the drive list with Safely Remove, Memory and Focus, the cleaner, the speed test, quick toggles (keep awake, lock,
  Recycle Bin, desktop icons), start at login and Windows notifications. Not on Windows yet: fan control and
  temperatures. Every release includes `WinStash-setup.exe`; it doesn't
  update itself yet, so download new versions from the release page.

### Changed
- **Pair your phone without Terminal.** Phone unlock's Pair now asks for your Mac password in iStash itself, shows
  the code to scan right there, and tells you when the phone is paired. Set up goes straight on to pairing. If you set
  up phone unlock with 0.1.30, Settings offers **Update** first (Fingit 1.1.0, checked before it installs).
- The Fingit Android app is redesigned: a step-by-step first run, clearer Unlock and Lock, plain messages, and an
  About page with the iStash download link.

## 0.1.30 — 14 Dec 2026

### Added
- **Phone unlock** in Settings: unlock this Mac's lock screen with your Android phone's fingerprint, powered by
  [Fingit](https://github.com/wajedhossainbd/iStash/releases/tag/fingit). The section shows whether it's on, a QR code
  that downloads the Android app, and Set up, Pair, Open Accessibility and Remove. Set up downloads Fingit's files from
  the `fingit` release, checks them against a fixed SHA-256 and installs them with your password; Remove puts the lock
  screen back as it was. Your password and Touch ID keep working. Nothing is installed or downloaded until you press
  Set up.

## 0.1.27 — 15 Nov 2026

### Added
- **Record now** for folders moved before 0.1.25. Check used to stop with "No manifest"; it now says there's no record
  yet and offers to make one from the drive copy as it is today, so later checks have something to compare with.
  Nothing on the drive changes, and an existing record is never replaced. Also `stowaway-cli record <path>`.

## 0.1.25 — 15 Nov 2026

### Added
- **Check a moved folder.** Every move now records each file's size, date and content hash; Check (next to Bring
  back) and `stowaway-cli check <path>` read the drive copy again and name missing, damaged, changed and new files.
  Changes nothing. Folders moved before this release have no record yet.
- Xcode (Derived Data, Archives), Docker, Ollama, Hugging Face and Gradle: Offload now shows how to move their data
  with the app's own storage setting, which survives app updates and needs no link. Moving with a link stays
  available in the same sheet. iStash shows the steps and changes no other app's settings.

## 0.1.22 — 15 Nov 2026

### Fixed
- An open installer disk image (such as iStash.dmg) no longer shows up as a drive.

## 0.1.21 — 15 Nov 2026

### Added
- **Apps using the most CPU** on the Memory page, busiest first, with Quit for apps; the two busiest also show on the
  menu-bar panel's CPU tile. macOS's own busy processes, such as WindowServer, are included.

### Fixed
- CPU per app is shown as Activity Monitor shows it: 100% is one full core. It used to be a share of the whole Mac,
  so an app using one core showed about 10%.

## 0.1.20 — 15 Nov 2026

### Changed
- **Releases are signed with iStash's own certificate**, the same one every time, so macOS recognises each update as
  the same app and keeps its permissions (camera, external drives, Finder). Before, each update looked like a new app:
  the camera could stay refused without a prompt, and other permissions were asked again. After this update macOS may
  ask once more; from then on, permissions carry over.

## 0.1.18 — 15 Nov 2026

### Added
- **Notch island.** iStash's notifications (drive disconnected or back, memory running out, update ready) drop from
  the top of the screen as a black pill with a neon edge, then shrink back. Choose its glow colour and how long it
  stays in Settings, or turn it off to get macOS banners again.
- **Menu-bar panel:** shortcuts to System Settings, Disk Utility, Activity Monitor and System Information; a Camera
  button that opens a small window with the camera's picture; a **Screen on** toggle that keeps the display awake
  (Awake now keeps the Mac awake but lets the display sleep).
- **Fan control** in the menu-bar panel: System (macOS decides), Max, or Manual with a speed slider, plus every
  temperature sensor. The first change asks for your password once, to install a small helper that can only set fan
  speed. A manual speed lasts until you pick System or restart.
- The edge widget shows the fan speed and CPU temperature.
- **Permissions** in Settings and during setup: removable volumes, notifications, camera, Finder (for Empty Trash) and
  fan control, each with Allow, or Allow all at once, so iStash doesn't stop to ask later.
- An RGB glow for the island.

## 0.1.17 — 14 Nov 2026

### Changed
- **New cleaner design.** Memory and storage each show soft, translucent petals drifting round a solid centre with
  the amount, airy in the light theme and glowing in the dark. While cleaning, the petals speed up, particles drift
  in, and a thin ring fills once round the centre; when done, a tick appears with what was freed.
  In the dark theme it looks like a black hole: a dark centre brightening to a glowing coloured edge.
- While cleaning, the ring fills once from empty, quickly at first and slowing near the end, instead of a sweep
  that went round and round.
- After cleaning, the ring shows what was freed for a few seconds, then goes back to the live figure.
- **Measure again** is now **Refresh sizes**: it measures how much each kind of file takes up right now.

### Fixed
- The cleaner rings use the theme's colours, so they read well in the light theme.

## 0.1.16 — 14 Nov 2026

### Fixed
- The tick in the cleaner ring was turned sideways; it now sits upright.
- The cleaner animation no longer repeats one pattern: particles come from varied distances, at their own speed,
  with a swirl, and the sweep speeds up and slows down.
- An empty storage ring shows no stray dot, and Clean says how much it keeps back because it is newer than your
  "Only files untouched for" rule, instead of just showing 0.0 GB.

## 0.1.15 — 14 Nov 2026

### Changed
- **Clean looks like a phone cleaner.** Memory and storage each get a ring with the amount in the middle. While
  cleaning, the ring sweeps round and particles are pulled into it; rows being cleaned slide aside. When it's done,
  a tick pops in with what was freed.
- The memory card no longer carries a line of help text.

## 0.1.14 — 14 Nov 2026

### Changed
- **Quit from the Dock or ⌘Q now keeps iStash in the menu bar.** The window and Dock icon go away; the menu-bar
  panel, edge widget, drive warnings and schedules keep running. To quit completely, choose **Quit iStash** from the
  menu-bar icon's right-click menu. Logging out, restarting and shutting down are never held up.
- The install script quits a running iStash for real before replacing it, and refuses while a folder is being moved.

## 0.1.12 — 14 Nov 2026

### Added
- **Control-centre menu-bar panel.** Live tiles for CPU (user, system, idle), memory (with Free up memory), the
  internal disk (read and write speed) and internet, each drive's free space, quick toggles (Dark, Keep awake, Lock,
  Empty Trash, desktop icons, edge widget, Focus) and uptime.

### Fixed
- The panel's glass no longer changes transparency when its numbers refresh; it now uses macOS's own window glass.
- Text in the panel and the edge widget is readable over any wallpaper and in either app theme.
- **Lock** locks the screen, the same as Apple menu › Lock Screen. It used to turn the display off only.
- An active quick toggle stays lit when you hover over it.

## 0.1.11 — 14 Nov 2026

### Changed
- **Stowaway is now iStash**, with a new icon and menu-bar icon. Settings, moved folders and the login item carry
  over. The repository moved to `wajedhossainbd/iStash`; the old address still redirects.
- Release files are `iStash.dmg` and `iStash.app.tar.gz`. The install command removes an old `Stowaway.app`.

## 0.1.10 — 14 Nov 2026

### Added
- **Internet page.** A speed gauge whose needle follows the test live; Full, download-only or upload-only tests;
  public IP, provider, location, local network and router; a table of every past test.
- **Server picker.** One box that searches the Speedtest server list by city, country or provider, with the nearest
  servers, recently used ones with their last result, regional download files, or a link to any large file.

### Changed
- The Overview keeps a one-line internet summary and links to the Internet page.

## 0.1.8 — 14 Nov 2026

### Added
- Choose the speed-test server: Washington DC, Oregon, Montréal, Singapore, Germany, Finland, France, or a custom
  file.

### Fixed
- The edge widget is readable over light wallpapers, its rows no longer overlap, and it fits its height.

## 0.1.7 — 14 Nov 2026

### Added
- **Edge widget.** A thin glass column on the left or right screen edge with CPU, memory, network, disk and each
  drive; off, show on hover, or always.
- **Speed test** with download, upload, ping and jitter, public IP and provider, and a history of past tests.
- **Drive activity.** Read and write speed for each drive, its average, and when it was last active.
- **Livelier drive map.** Data flows along each cable, hovering lifts one, a missing drive's port pulses, and
  clicking a drive opens it.

### Changed
- The swap chart scales to the swap line and shows the disk limit only when swap is heading for it.
- Scrollbars are thin, and the layout reflows smoothly when the window is resized.

### Fixed
- The scan no longer asks for Apple Music access on every launch; it skips macOS's own Library folders.

## 0.1.6 — 14 Nov 2026

### Changed
- New project page: features, screenshots, install and update steps, and a GPL 3.0 licence.

## 0.1.5 — 14 Nov 2026

### Added
- **Open at login**, through macOS's Login Items.

### Changed
- **Free up memory** no longer asks for your password. It makes macOS compress and move idle apps' memory to disk.
- Help text across the app is shorter.

## 0.1.4 — 14 Nov 2026

The first release built and published automatically from `main`.

### Added
- **In-app updates.** iStash checks for new versions at launch and every six hours, and installs signed updates
  from Settings.
- **Missing-drive warnings.** A notification when a drive with moved folders disconnects or returns, and a prompt
  to connect it when an app that needs it is opened.
- **Focus.** Give one app priority over the others.
- **Clean.** Remove caches, logs, Xcode build files and old temporary files by hand, on a schedule, or once they pass
  a size; free up memory.
- Drive pages listing every folder linked to a drive, and a drive picker on Offload.
- One-command install script.

## 0.1.0 — 13 Nov 2026

The first release.

### Added
- Scan the home folder for big app folders that can live on an external drive.
- Move a folder to a drive and bring it back: copy, check every file, link, then remove the original. Stop at any
  time to put everything back; interrupted moves are finished or undone at the next launch.
- Eject guard: macOS asks iStash before any eject and it refuses while an app still needs the drive.
- Live CPU, memory, disk and network, and a forecast of when memory will run out.
- Dark and light themes, with glass surfaces.
