# iStash — handoff (15 Nov 2026)

Read this first. Then [`AGENTS.md`](AGENTS.md) for how to work in this repository, [`CHANGELOG.md`](CHANGELOG.md) for
what each release contains, and [`tasks/plan.md`](tasks/plan.md) / [`tasks/todo.md`](tasks/todo.md) for the roadmap.

iStash was called **Stowaway** until 14 Nov 2026 (release 0.1.11). Code, crates, data folders and the bundle
identifier still use the old name on purpose; see "Names that must not change" below.

## Where things stand

| Area | State |
|---|---|
| Rust engine (`crates/stowaway-core`, `crates/stowaway-cli`) | Done for v0.1: scan, rules, mover with journal and crash recovery, drives, eject guard, metrics, forecast. Hardened with fault-injection tests (T16). |
| App (`app/`, Tauri 2) | Shipping. Overview, Offload, Drives (cable map and per-drive pages), Memory (apps by memory and CPU, Focus), Internet (speed test), Clean, Settings, menu-bar panel (with fan control and app shortcuts), edge widget, notch island, camera window. Runs the engine itself; there is no separate login agent yet. |
| Releases | Published automatically from `main`. Latest: **0.1.113** (26 Dec, first beta); earlier **0.1.83** (19 Dec: Switch 0.0.6, View 0.1.3), **0.1.48** (WinStash Fingit for Windows 1.1.1), **0.1.45** (signed Fingit 1.1.1 for Mac; 0.1.40 WinStash Phone unlock; 0.1.38 pairing inside iStash; 0.1.30 Phone unlock with Fingit; 0.1.27 added Record now for older moves; 0.1.25 added Check and apps' own storage settings; 0.1.20 is the first signed with the iStash certificate). Release numbers follow workflow runs, so pull-request checks skip numbers (no 0.1.23 or 0.1.24). Installed copies update themselves. |
| Repository | [`wajedhossainbd/iStash`](https://github.com/wajedhossainbd/iStash), public, GPL 3.0. `main` is protected against force-pushes and deletion (owner included); normal pushes are allowed. |
| Owner's Mac | iStash 0.1.113 in `/Applications/iStash.app` with add-ons Switch 0.0.10 and View 0.1.6, Fingit 1.1.1 (signed fingitd, Accessibility granted, S9 paired), fan helper installed, Open at login on. 28 folders live on "Mac 1TB SSD" and "Mac 500 SSD": 5 moved by iStash, the rest linked by hand before it existed. |

Branches: only `main`. Pull requests 1–4 are merged; 5 was closed as a duplicate of Record now (0.1.27). Old
session worktrees under `.claude/worktrees/` hold nothing unmerged and can be removed. Start new work on a branch from
`main`.

## Beta (owner's decision, 26 Dec 2026)
- **0.1.113 is the first beta** (PRs 33 and 34), on the Mac and the laptop with Switch 0.0.10 and View 0.1.6. Switch is
  linked between them and the phone. On the Mac, iStash and its WebKit helpers used about 16% of a core over 30 s, 3
  minutes after start (about 26% in 0.1.105); WebKit's GPU part went from 11.5% to 2.5%.
- **Next release (branch `claude/feat/seamless-ui`): Switch 0.0.11 and View 0.1.7.** Tested on 26 Dec: all tests on the Mac
  and the laptop; `scripts/e2e` between the two over Wi-Fi with the release engines, 21 of 21; Chrome on the Mac used the
  laptop through View's release host (mouse, wheel, English and Bangla typing, held keys let go when the viewer dies).
  Not tested: a real Paste in Finder and Explorer, View's own window in full screen, controlling the Mac with View 0.1.7,
  the phone together with both computers.
- Limits: View has no sound, can't use Ctrl+Alt+Del, UAC prompts or the Windows lock screen, and copies files from the
  watched computer at about 5 MB/s (Switch does 15-30 MB/s).
- Launch as a beta first, without an Apple Developer ID. README and the install guide say beta and cover Windows.
- WinStash's update check failed whenever a newer version existed: `latest.json` has no Windows entry. It now reads the
  version from the Mac entry and offers the installer's download. Not yet tried in a running WinStash.
- Better, needs the owner's yes (it changes `release.yml`): sign the Windows installer with the updater key and add
  `windows-x86_64` to `latest.json`, so WinStash updates itself.
- Still to do by hand before inviting testers: Switch 0.0.10 between Mac, laptop and phone, files, and Phone unlock.

## Built-in add-ons (since 16 Dec 2026, merged)
- Owner: an iStash user must not install View/Switch/Remote as separate apps. Add-ons are added inside iStash, get
  their own sidebar page, and live in `~/Library/Application Support/iStash/addons` (old installs move on start).
- View page: Share this screen (`iview --json`), plus Open viewer (still iView's own window).
- Switch page: runs `iswitch-engine --json` (iSwitch 0.0.6): on/off, pairing code, devices with screen edge,
  Connect/Disconnect/Forget per device, Search again, Send files… (system file picker). Mac Accessibility for the engine is untested.
- Asked the iView and iSwitch sessions for headless engines (discover/watch for View; devices, pairing, clipboard,
  files for Switch). When they ship, replace those window buttons with controls on the add-on's page.
- Pinned: View 0.1.3 Mac (signed) and Windows (17 Dec; the iView app now also hosts, so it and `iview --json` must not
  both run: same ports 47900/47901); Switch 0.0.6 Mac (signed) and Windows (19 Dec; several devices at once: connect keeps a set, `place` per device, `active`).
- 19 Dec: the laptop has WinStash 0.1.83, Switch 0.0.6 and View 0.1.3 (hashes checked). With Switch 0.0.5 the Mac and laptop
  found each other, the laptop took control of the Mac, and a file sent from the laptop arrived intact.
- Not tested by hand with 0.0.6: pointer speed Mac to laptop, two-finger scroll laptop to Mac, and Mac + laptop + phone
  together (the phone needs the new DroidSwitch build, installed over USB by the iSwitch session).

### 25 Dec 2026: pointer stuck in the Mac's corner; background power use
- Cause was in Switch 0.0.9 on Windows (iSwitch PR 52, notes in that repo's HANDOFF). Fixed in 0.0.10, which is already
  on the laptop (hash checked, linked to the Mac and the phone), installed with this branch's `installs_the_published_switch`.
- **To finish:** GitHub had no Mac runner on 25 Dec (release run 51813511881 for PR 32 and signing run 51815247074 were
  queued). Signed on 26 Dec, checked, and pinned for the Mac and Windows; the owner approved the merge.
- The tucked edge widget ran an endless animation: WebKit used about 21% of a core for it, 1.2% without (same small
  window, measured on the Mac). The hidden popover also stopped polling. Installed app: see Beta above.
- Clicked through every page in 8 mock states (Mac and Windows wording): no errors, no overflow.

### 23 Dec 2026: 0.1.97 released (PR #29), on the Mac and the laptop with Switch 0.0.8 and View 0.1.4
- After the update Switch came back on by itself on the laptop and linked to the Mac.
- Why Switch and View lag from the laptop: the TV box advertises the home network (192.168.0.0/24) in Tailscale, and
  Windows prefers that route to its own Wi-Fi. Connecting to the Mac: p90 109-141 ms through it, 3-4 ms directly.
  Fix in the engines (bind to the local interface's address): asked of the iSwitch and iView sessions. On the laptop
  `tailscale set --accept-routes=false` is set since 23 Dec (owner's yes; undo with `=true`): now p90 3.4 ms, 0 of 150
  over 40 ms. The first 108-141 ms figures were partly the test script (it was slow on the direct route too); a plain
  ping, avg 60 ms before, is the fairer comparison.
- `latest.json` lists only the Mac, so WinStash is updated with its installer.
- Done: add-ons come back on after a restart or update (prefs in `addons/<id>-prefs.json`), Switch devices are
  reconnected, received files notify, a Public network is reported on Windows, two devices in one spot are pointed out.
- Tested with a WinStash build of this branch on the laptop (worktree `dev/iStash-seamless` there): the WinStash process
  went from 19.6% to 3.9% of a core idle; Switch installed, came back on after a restart and linked to the Mac and the
  S9+ together, places kept; the phone was linked again 1 s after its app came back.
- Pins Switch 0.0.8 and View 0.1.4. The laptop's Wi-Fi is Private since 23 Dec, so the Mac reaches it over Wi-Fi.
- Not tested: pointer, scrolling and files between devices by hand, the received-file notification, Mac to laptop.
- **Next** (branch `claude/fix/winstash-one-copy`): opening WinStash twice started a second copy, which ended the first
  one's Switch and View. Now it shows the open window; tested on the laptop (running, closed to the tray, minimized).
- **Released as 0.1.105** (PR #31, 25 Dec), on the Mac and the laptop: Switch 0.0.9 (dials over the shared network, not a VPN subnet route)
  and View 0.1.6 (slow links, picture back after the Windows lock screen, opens on Intel Macs). Windows files are pinned;
  so are the signed Mac files. The Mac side of View 0.1.6 works from the pinned file. Tested through WinStash on
  the laptop on 24 Dec: update, restart, killed WinStash, the Switch link to the Mac, View at 64-70 fps, and the picture
  back after a 3 second lock. Both sides run Switch 0.0.9 and are linked.
  Not tested: the Mac dialing the laptop, pointer and files by hand.
- WinStash was found closed on the laptop on 24 Dec. Likely cause: the test scripts started it from a scheduled task,
  which by default ends its program when the laptop goes to battery (the charger was off at 11:08 on 23 Dec). Not
  proven. The scripts now set `-DontStopIfGoingOnBatteries -ExecutionTimeLimit 0`; a normal start is not affected.
- View 0.1.5 (branch `claude/feat/view-015`): the rebuilt one, Windows sha256 e5c22a08..., Mac unsigned a9bf4ea3.... An
  earlier 0.1.5 (ebc24a46..., 04484091...) must not ship. Tested through WinStash on the laptop: update from 0.1.4,
  restart, killing WinStash (its engine ends), and joining while the screen is still: 63-70 fps at 1080p afterwards,
  nothing lost, 3-13 ms buffer. Released as 0.1.100 (PR #30, 23 Dec); the Mac and
  the laptop run it with View 0.1.5 and Switch 0.0.8. PR #30 was merged before its Mac check had run (no runner);
  the release job then ran the same checks and passed. Before merging, read each check's result: `gh pr checks`
  exited 0 although one had failed. A signing or check job that gets no runner: start a new run, not a rerun.
  Not tested: Intel and NVIDIA cards.
- GitHub's Mac runners were often busy for over 15 minutes on 22-23 Dec; rerun a job that never started.
- Measured with View 0.1.3: laptop to Mac 35-40 fps at 1080p; the laptop's color conversion and encoder are the limit
  (faster in 0.1.4). Wi-Fi median 5 ms, p99 about 55 ms.

## Add-ons page (16 Dec 2026, PR #16, not merged)

- New **Add-ons** page in iStash/WinStash: phone unlock (moved from Settings) plus View, Switch and Remote. How add-ons
  are installed (prebuilt bundle on the add-on's release here, pinned SHA-256, user folder, no admin):
  [`docs/ADDONS.md`](docs/ADDONS.md), code in `app/src-tauri/src/addons.rs`. Switch 0.0.1 for Mac is pinned (signed, on the
  `iswitch` release); View and Remote show "Coming soon" until their bundles are published.
- Same PR pins **Fingit 1.1.2 for Mac** (signed, on the `fingit` release, sha 4ccf9829...): fingitd presses again
  until the lock screen takes the unlock (a sleeping display swallowed the first key press), and logs times.
- PR #17 adds `.github/workflows/sign-addon.yml` (owner merges: workflows).
- Owner approved (16 Dec): merging #16/#17 and public `iswitch` / `iview` releases (not marked Latest). iSwitch's Mac bundle
  0.0.1 is ready (iSwitch #29, sha of the unsigned file 64b4c92f...); iView's is being built. After a bundle is
  signed, put its file name and sha in `ADDONS` in `addons.rs`.
- Not tested: a real add-on install (nothing published) and WinStash on the laptop (offline all day). The Windows
  Fingit fix from 0.1.48 still needs a repeat test.
- Plan for the whole family (owner-facing): a private Claude doc "iStash add-ons plan: Fingit, View, Switch, Remote".

## Phone unlock (Fingit), since 0.1.30; pairing in iStash since 0.1.38

Settings has a **Phone unlock** section that connects [Fingit](https://github.com/wajedhossainbd/Fingit) (private repo:
Android fingerprint unlock of the Mac lock screen). iStash never re-implements Fingit; it uses Fingit's own files:
- `app/src-tauri/src/fingit.rs`: status (files present, `fingitd` listening on 47821, `canPair` = fingitd 1.1's pair
  socket exists), QR code for the APK, install / update / remove, and pairing. Install downloads `TARBALL`
  (`fingit-macos-1.1.1.tar.gz`) from the **`fingit` release** of this repo, checks it against `FINGIT_SHA256`, and runs
  Fingit's `install-macos.sh` / `uninstall-macos.sh` with the admin prompt (same pattern as the fan helper; the script
  is safe to run again, which is how Update works). Pairing (`fingit_pair_start/wait/cancel`) sends the login password
  to `/var/run/fingit-pair.sock` and shows fingitd's QR in a sheet; no Terminal (Fingit `docs/PROTOCOL.md` §2a).
- `scripts/fingit-bundle.sh <Fingit checkout>`: builds Fingit and packs `dist/fingit-macos-<version>-unsigned.tar.gz`.
  Upload it to the `fingit` release, then run the **Sign Fingit for macOS** workflow (`gh workflow run sign-fingit.yml
  -f version=<v>`): it signs fingitd with "iStash Self Signed", uploads `fingit-macos-<v>.tar.gz` (never overwrites) and
  shows the SHA-256 for `TARBALL` / `FINGIT_SHA256`. Why: fingitd presses "a" + Return on the lock screen and needs
  Accessibility; an ad-hoc signature changed with every build, so macOS dropped the permission on each update and the
  lock screen waited for a key. Status reports `signed`; an unsigned fingitd gets an Update offer. After that one
  update users re-add fingitd in Accessibility once; later updates keep it. Diagnose with `/var/log/fingitd.log`
  (`triggerLockScreenSubmit: AXIsProcessTrusted=`).

The owner approved it on 14 Dec 2026 (exception recorded in `AGENTS.md`). The `fingit` release (marked "not latest", so
`releases/latest` and the updater still point at iStash releases) holds `fingit-macos.tar.gz` (Fingit 1.0, for 0.1.30),
`fingit-macos-1.1.0.tar.gz` (Fingit 1.1.0 from Fingit PR 1, branch `claude/feat/easy-pairing`) and the 1.1.0 APK
(debug-signed). Never run Set up / Update / Remove on the owner's Mac in tests. Next: a release-signed APK.

## WinStash Phone unlock (Fingit for Windows), branch `claude/feat/winstash-fingit`

- `app/src-tauri/src/win/fingit.rs`: Set up / Remove download `fingit-windows-<version>.tar.gz` from the `fingit`
  release, check FINGIT_SHA256 (certutil), and run Fingit's `install-windows.ps1` / `uninstall-windows.ps1` elevated
  (UAC; declining reads "Cancelled"). Pairing talks to `\\.\pipe\fingit-pair` (Fingit `docs/WINDOWS_ARCHITECTURE.md`);
  the wait polls with PeekNamedPipe so Cancel can close the pipe.
- `scripts/fingit-bundle-windows.ps1` builds the bundle on Windows from a Fingit checkout (Fingit PR 2,
  `claude/feat/windows`) and prints the hash. `fingit-windows-1.1.1.tar.gz` (and 1.1.0) are on the release.
- Verified on the owner's laptop (16 Dec): the S9 unlocks Windows with no key press; `C:\ProgramData\Fingit\cp.log`
  shows credential arrived → autologon → ReportResult 0 within 0.1 s. Phones that "can't reach" the laptop: same
  Wi-Fi (Home Sweet Home_5G kept phones from it) or Tailscale on both; a clock off by more than 60 s is refused as
  `clock_skew` (Fingit Android now says so instead of "can't reach").
- WinStash doesn't update itself yet (no Windows update package): users install new versions by hand, and Fingit's
  Update is only offered when Fingit can't pair.
- UI: the same Phone unlock section and pairing sheet as the Mac, with Windows wording (password not PIN).

## WinStash (Windows), branch `claude/feat/winstash` (15 Dec 2026)

Same repo, separate app: `tauri.windows.conf.json` names it WinStash (`bd.wajed.winstash`, NSIS per-user installer).
- Engine: Windows parts behind `cfg(windows)` in `fsx/win.rs` (volumes, copy, junctions), `procs/win.rs`,
  `metrics/win.rs`, `diskarb_win.rs`; Windows rules and `recipes-windows.toml`. Tests: `crates/stowaway-core/tests/windows.rs`.
- App: Windows twins in `app/src-tauri/src/win/`, swapped in by `#[cfg_attr(windows, path = ...)]` in `main.rs`.
- UI: `forWindows()` in `ui.ts` swaps Mac words at render time; `WIN` hides fan control and Fingit.
- Tested on the owner's Windows 11 laptop over SSH: engine and app tests, clippy, installer
  build, app opens. Not tested: a real move to a USB drive, Safely Remove, Focus.
- Build there: `cd app && ui\node_modules\.bin\tauri.cmd build` (or `npm run app:build` in `app/ui`).
- Next: real move test with a test folder; a Windows release job (workflow change, needs the owner); Fingit for
  Windows in the Fingit repo; volume-GUID link targets so a changed drive letter doesn't break links.

## Next

In this order, unless the owner says otherwise:
1. **T24, recipe verification** (`tasks/todo.md`): move, launch, use and bring back each listed app's data on the
   owner's Mac, and write `docs/recipes.md` with the evidence. Needs the owner present: move a real folder only when
   the owner names it.
2. **Checkpoint B**: the owner uses the app for a week; collect what breaks.
3. **T18, login agent**: ask the owner first whether it is still wanted. The app now runs the engine itself, and
   Open at login covers drive warnings and schedules; the agent would add them while the app is quit.
4. **Phase 3** (`tasks/plan.md`): D4 design, then T26 Timeline, which starts with the `state.db` deferred from T17.

## Build, run, release

```bash
scripts/check.sh                          # engine: fmt, clippy -D warnings, all tests
cd app/ui && npm install
npm test                                  # UI tests
(cd ../src-tauri && cargo test)           # shell tests
npm run dev                               # UI alone on sample data: http://127.0.0.1:1420
npm run app:build                         # app/src-tauri/target/release/bundle/macos/iStash.app (+ DMG)
```

A local build that should also produce the signed update package needs the signing key:
`TAURI_SIGNING_PRIVATE_KEY="$(cat ~/.tauri/stowaway-updater.key)" TAURI_SIGNING_PRIVATE_KEY_PASSWORD="" npm run app:build`.

**Release:** add lines under `## Unreleased` in `CHANGELOG.md`, then push to `main`.
`.github/workflows/release.yml` tests, builds version `0.1.<run number>`, and publishes `iStash.dmg`,
`iStash.app.tar.gz` (+ signature), `latest.json` and `install.sh`. Release notes come from the changelog section for
that version, or from `Unreleased`. Pushes that only change `*.md`, `docs/` or `LICENSE` don't release. After a
release, rename `Unreleased` to the version that was published.

**Code signing:** releases are signed with a self-made certificate, "iStash Self Signed" (10 years, from 15 Nov
2026). The public certificate is `app/src-tauri/signing/istash.crt`; the private key is `~/.tauri/istash-sign.p12`
(password in `~/.tauri/istash-sign.pass`) on the owner's Mac and in the repository secrets `APPLE_CERTIFICATE`
(base64 of the .p12) and `APPLE_CERTIFICATE_PASSWORD`. The workflow trusts the certificate on the runner, because
`codesign` only uses trusted identities; users' Macs don't need to. Keeping one certificate keeps privacy grants
(camera, drives, Finder) across updates. Local builds stay ad-hoc signed. Back up the .p12 with the updater key.

**Signing key:** private key at `~/.tauri/stowaway-updater.key` on the owner's Mac and in the repository secret
`TAURI_SIGNING_PRIVATE_KEY`; public key in `app/src-tauri/tauri.conf.json`. If the key is lost, installed copies can
never accept another update. Back it up.

**Install for anyone:** `curl -fsSL https://github.com/wajedhossainbd/iStash/releases/latest/download/install.sh | sh`.

## Names that must not change

Changing any of these breaks existing installs or moved data:
- Bundle identifier `bd.wajed.stowaway`: settings (WebKit storage), the login item, update checks and macOS privacy
  grants are tied to it.
- `~/Library/Application Support/Stowaway/journal.jsonl`: the move journal used for recovery and Bring back.
- `/Volumes/<drive>/Stowaway/<path under home>`: where moved folders live; every link points into it.
- `localStorage` keys `stowaway.*`, crate names `stowaway-core` / `stowaway-cli`, binary `stowaway-app`.

## Rules that must not be broken

- Tests use temporary disk images (`hdiutil`) or throwaway folders only. Never move, delete or modify the owner's
  real folders or drives unless the owner asks for that folder.
- The original is never removed before the copy is verified; every step is journaled.
- Never read `~/Library/Containers` or `~/Library/Group Containers`, and never touch ~/Documents, ~/Desktop, Photos.
  The scan also skips macOS's own `Library/Application Support/com.apple.*` and `Library/Caches/com.apple.*` (reading
  them triggers privacy prompts, such as Apple Music access).
- No root helper, except the fan helper the owner approved (see AGENTS.md). exFAT targets are refused.
- Don't push to `main` without the owner's go-ahead: every push publishes a release to everyone.

## Lessons (paid for already)

- A bare background binary is refused access to external drives; a bundle with its own id gets one prompt.
  Re-signing makes macOS ask again, which is why ad-hoc signed updates can re-prompt.
- An app updated in place keeps its old file name: copies first installed as `Stowaway.app` keep that name. The
  install script removes an old `Stowaway.app` only if its bundle id is this app's.
- A local build reports version 0.1.0, so its Settings offers the latest release as an "update" and installing it
  replaces local, unreleased work. Release first, then update.
- Web blur (`backdrop-filter`) inside a transparent window flickers on every redraw, and macOS re-traces the shadow.
  Use the window's own vibrancy (`windowEffects`) and force `theme: Dark` for floating panels so light text stays
  readable.
- Quit from the Dock or ⌘Q is answered in `stay.rs` (`applicationShouldTerminate:`, added at launch because the
  window library doesn't implement it): iStash hides to the menu bar. A real quit is the menu-bar "Quit iStash".
  Scripts must use `pkill`, not an AppleScript quit.
- A window that isn't in front gets no hover events; the edge widget follows the pointer from Rust instead.
- `pmset displaysleepnow` doesn't lock unless "require password immediately" is set; Lock uses
  `SACLockScreenImmediate` from `login.framework`, as the Apple menu does.
- Clean's orb (`orb()` in `screens.ts`, `.bloom` in `app.css`): petals drift on different periods so the motion
  never visibly repeats; the busy ring fills once (needs a length with a unit, `--len: …px`); the result shows for
  8 s, then the live figure returns. Any rule that turns the ring's svg must not reach the tick's icon inside it.
- Freeing memory without a password works by applying memory pressure (`memory_pressure`), which pushes idle memory
  to swap. `purge` needs an administrator.
- macOS can't cap another app's memory; Focus lowers other apps' priority (`taskpolicy -b`) instead.
- Per-app CPU: the sampler (`metrics.rs`) reads only the owner's processes and returns a share of the whole Mac;
  `mem.rs` multiplies by the core count (100% = one core, as Activity Monitor) and adds other users' busy processes
  (WindowServer, kernel_task) from `ps`, which reports CPU for any process without root.
- External drive temperature: USB drives don't report it to macOS apps without a third-party kernel extension, so
  it isn't offered. NVMe drives over Thunderbolt could.
- A page that redraws on every poll replaces controls under the mouse; morphdom keeps unchanged nodes.
- Fan speed needs root. The fan helper is a setuid copy of the app binary in `/Library/PrivilegedHelperTools`; as
  root, `main()` runs only `--fan auto|max|rpm N`. Apple silicon needs the `Ftst` key set before `F0Md` takes.
- Camera: WKWebView grants `getUserMedia` itself (wry), but macOS must allow iStash first, and the request is made on
  the main thread. With ad-hoc signing every build is a new app to macOS: it kept a hidden "denied" for the bundle id,
  showed no prompt and no entry in System Settings. Running `tccutil` from inside the app doesn't clear it. A stable
  signing certificate is the fix. A plain `cargo build` app loads the UI from the dev server: use `npm run app:build`.
- The island is its own page (`island.html`) in a borderless window above the menu bar (level 26, all Spaces). Its
  window is wider than the pill so the glow isn't cut square.
- Screenshots: headless Chrome won't go narrower than about 500 px, so narrow windows (panel, widget) are framed in an
  iframe on a backdrop page and cropped.

## Known gaps

- The fan helper isn't removed when iStash is deleted, and isn't updated with the app (it only drives fans).
  Remove it with `sudo rm /Library/PrivilegedHelperTools/bd.wajed.stowaway.fan`.
- Local (ad-hoc signed) builds don't share privacy grants with releases. If the camera is refused without a prompt,
  `tccutil reset Camera bd.wajed.stowaway` clears it (an app can't clear its own record).
- No login agent (T18): everything runs inside the app, so drive warnings and schedules need iStash running
  (Open at login covers this).
- Not notarised: needs an Apple Developer ID. Downloads need the quarantine flag removed (the installer does it).
- Apple Silicon only.
- Every moved folder can be re-checked (`manifest.rs`, Check on Offload). Folders moved before 0.1.25 get a record
  with Record now (or `stowaway-cli record <path>`), taken from the drive copy as it is then: damage from before
  that can't be seen. Still open from T17: no `state.db`; deferred to T26 (Timeline), its first reader.
- Recipes for specific apps aren't verified one by one (T24).
- Folders linked by hand before iStash can't be brought back by it.
- The Speedtest server list and servers belong to Ookla; iStash uses their public endpoints, as speedtest-cli does.

## Open decisions for the owner

1. Apple Developer ID ($99/yr), for signed, notarised builds.
2. Free vs paid features and price (see `tasks/plan.md`), now that the code is GPL 3.0.
3. Intel Mac builds.
4. Whether to rename the internal identifiers (would need a migration for existing users).

## Related, outside this repo

- **NetWatch** (owner's tool, http://192.168.0.122:8787): the reference for the speed test UI.
- **Prototype "System Dashboard"** (Python + Swift): `Development/Projects/Other-Projects/system-dashboard`; iStash
  replaces it.
- **Owner's drives:** "Mac 500 SSD" (projects, dev kits), "Mac 1TB SSD" (`Development/`, Docker, Gradle, Rust,
  Xcode device support), "Jetdrive" (media; slow), "Storejet" (exFAT, files only).
- **Launch agents on this Mac:** `bd.wajed.storage-guard-check` / `-clean` (`~/bin/storage-guard`),
  `bd.wajed.downloads-mover`.
