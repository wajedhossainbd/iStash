<#
  Packs Fingit's Windows files into dist\fingit-windows-<version>.tar.gz for WinStash's "Phone unlock" setup and prints
  the SHA-256 for FINGIT_SHA256 in app/src-tauri/src/win/fingit.rs. Run on Windows with Rust and the MSVC tools:
    powershell -ExecutionPolicy Bypass -File scripts\fingit-bundle-windows.ps1 [-Fingit <Fingit checkout>] [-Version 1.1.0]
  Upload the file (a new name for each version; keep older ones) to the "fingit" release of wajedhossainbd/iStash.
  The layout is flat: the three programs and Fingit's install-windows.ps1 / uninstall-windows.ps1.
#>
param([string]$Fingit = "$HOME\dev\Fingit", [string]$Version = '1.1.0')
$ErrorActionPreference = 'Stop'
Push-Location "$Fingit\windows"; cargo build --release; if ($LASTEXITCODE) { throw 'cargo build failed' }; Pop-Location
$stage = Join-Path $env:TEMP "fingit-bundle-$PID"
New-Item -ItemType Directory -Force $stage | Out-Null
foreach ($f in 'fingit-service.exe', 'fingit.exe', 'fingit_cp.dll') { Copy-Item "$Fingit\windows\target\release\$f" $stage }
foreach ($f in 'install-windows.ps1', 'uninstall-windows.ps1') { Copy-Item "$Fingit\scripts\$f" $stage }
$out = Join-Path (Split-Path $PSScriptRoot) "dist\fingit-windows-$Version.tar.gz"
New-Item -ItemType Directory -Force (Split-Path $out) | Out-Null
tar -czf $out -C $stage *
Remove-Item -Recurse -Force $stage
(Get-FileHash -Algorithm SHA256 $out).Hash.ToLower() + "  $out"
