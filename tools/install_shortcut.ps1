<#
.SYNOPSIS
  Installs the Peripheral Studio launcher and creates its desktop shortcut.

.DESCRIPTION
  Builds the launcher (target of the shortcut) into <repo>\bin, builds the current release of the
  app once, and creates "Peripheral Studio" on the desktop with the app icon. Opening the shortcut
  later starts the newest code: the launcher rebuilds in the background when the source changed.

  Run it again only when the launcher itself (app\launcher) changes, or to repair the shortcut.
  Needs no administrator rights. Nothing is sent to any device.

.PARAMETER StartMenu
  Also add the shortcut to the Start menu.

.PARAMETER SkipAppBuild
  Install the launcher and shortcut without building the app now (the first launch builds it).
#>
param([switch]$StartMenu, [switch]$SkipAppBuild)
$ErrorActionPreference = 'Stop'

$root = Split-Path -Parent $PSScriptRoot
$bin = Join-Path $root 'bin'
$launcher = Join-Path $bin 'Peripheral Studio.exe'
New-Item -ItemType Directory -Force $bin | Out-Null

# Build tools live outside the session PATH when started from Explorer; add the standard folders.
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:ProgramFiles\nodejs;$env:Path"

Write-Host 'Building the launcher...'
# Cargo reports progress on stderr; in Windows PowerShell that must not count as a failure.
$ErrorActionPreference = 'Continue'
& cargo build --release -p peripheral-studio-launcher --manifest-path (Join-Path $root 'Cargo.toml') 2>&1 | ForEach-Object { "$_" }
$ok = $LASTEXITCODE -eq 0
$ErrorActionPreference = 'Stop'
if (-not $ok) { throw 'Launcher build failed.' }
Copy-Item (Join-Path $root 'target\release\peripheral-studio-launcher.exe') $launcher -Force

if (-not $SkipAppBuild) {
  Write-Host 'Building the app (the first release build can take several minutes)...'
  $p = Start-Process -FilePath $launcher -ArgumentList '--build-only', '--quiet' -Wait -PassThru
  if ($p.ExitCode -ne 0) { throw "App build failed (exit $($p.ExitCode)). See $bin\launcher.log" }
  Write-Host "App installed in $bin\app"
}

function New-Shortcut([string]$path) {
  $shell = New-Object -ComObject WScript.Shell
  $s = $shell.CreateShortcut($path)
  $s.TargetPath = $launcher
  $s.WorkingDirectory = $bin
  $s.IconLocation = "$launcher,0"
  $s.Description = 'Peripheral Studio: lighting and settings for your keyboard and mouse'
  $s.WindowStyle = 1
  $s.Save()
  Write-Host "Shortcut: $path"
}

New-Shortcut (Join-Path ([Environment]::GetFolderPath('Desktop')) 'Peripheral Studio.lnk')
if ($StartMenu) {
  New-Shortcut (Join-Path ([Environment]::GetFolderPath('Programs')) 'Peripheral Studio.lnk')
}
