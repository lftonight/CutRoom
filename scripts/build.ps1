param(
  [ValidateSet("dev", "debug", "release")]
  [string]$Mode = "release"
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$nodeDir = "$env:LOCALAPPDATA\Programs\nodejs"
$cargoBin = "$env:USERPROFILE\.cargo\bin"

# Prepend user-local Node / Cargo if present
$extraPaths = @()
if (Test-Path $nodeDir) { $extraPaths += $nodeDir }
if (Test-Path $cargoBin) { $extraPaths += $cargoBin }

# Optional portable MSVC/SDK via xwin (zero-admin build environment);
# if not present, Cargo automatically uses standard Visual Studio Build Tools.
$xwin = "$env:LOCALAPPDATA\xwin"
$vcBin = "$xwin\VC\Tools\MSVC\14.44.35207\bin\Hostx64\x64"
$vcRoot = "$xwin\VC\Tools\MSVC\14.44.17.14"
$sdkInc = "$xwin\Windows Kits\10\Include\10.0.26100"
$sdkLib = "$xwin\Windows Kits\10\Lib\10.0.26100"
$sdkBin = "$xwin\Windows Kits\10\bin\10.0.26100\x64"

if ((Test-Path $vcBin) -and (Test-Path $sdkLib)) {
  $extraPaths = @($vcBin, $sdkBin) + $extraPaths
  $env:INCLUDE = "$vcRoot\include;$sdkInc\ucrt;$sdkInc\um;$sdkInc\shared;$sdkInc\winrt;$sdkInc\cppwinrt"
  $env:LIB = "$vcRoot\lib\x86_64;$sdkLib\ucrt\x86_64;$sdkLib\um\x86_64"
  $env:CC_x86_64_pc_windows_msvc = "$vcBin\cl.exe"
  $env:CXX_x86_64_pc_windows_msvc = "$vcBin\cl.exe"
  $env:AR_x86_64_pc_windows_msvc = "$vcBin\lib.exe"
  $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER = "$vcBin\link.exe"
}

if ($extraPaths.Count -gt 0) {
  $env:PATH = ($extraPaths -join ";") + ";" + $env:PATH
}

Set-Location $root

if ($Mode -eq "dev") {
  npm.cmd run tauri dev
} elseif ($Mode -eq "debug") {
  npm.cmd run build
  Set-Location "$root\src-tauri"
  cargo build --features custom-protocol
} else {
  npm.cmd run build
  Set-Location "$root\src-tauri"
  cargo build --release --features custom-protocol
  $exe = "$root\src-tauri\target\release\cutroom.exe"
  if (Test-Path $exe) {
    $mb = [math]::Round((Get-Item $exe).Length / 1MB, 2)
    Write-Host "`nCutRoom release build succeeded: $exe ($mb MB)" -ForegroundColor Green
  }
}
