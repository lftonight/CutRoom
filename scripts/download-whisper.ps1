param(
  [ValidateSet("tiny","base","small","medium","turbo")]
  [string]$Model = "base",
  [string]$Proxy = "",
  [switch]$UseHfMirror
)

$ErrorActionPreference = "Stop"

$rootDir   = Join-Path $env:LOCALAPPDATA "CutRoom\whisper"
$binDir    = Join-Path $rootDir "bin"
$modelsDir = Join-Path $rootDir "models"
New-Item -ItemType Directory -Force -Path $binDir, $modelsDir | Out-Null

$webArgs = @{}
if ($Proxy) { $webArgs["Proxy"] = $Proxy }

Write-Host "=== CutRoom Optional Local Whisper.cpp Installer ===" -ForegroundColor Cyan
Write-Host "Target directory: $rootDir"

# 1. Download official MIT whisper.cpp Windows x64 binary (~8.7 MB)
$cliExisting = Get-ChildItem -Path $binDir -Recurse -Filter "whisper-cli.exe" -ErrorAction SilentlyContinue | Select-Object -First 1
if ($cliExisting) {
  Write-Host "[1/2] whisper-cli.exe already installed -> $($cliExisting.FullName)" -ForegroundColor Green
} else {
  Write-Host "[1/2] Finding latest official ggml-org/whisper.cpp Windows x64 release..."
  $zipUrl = "https://github.com/ggml-org/whisper.cpp/releases/download/b5907/whisper-bin-x64.zip"
  try {
    $headers = @{ "Accept" = "application/vnd.github+json"; "User-Agent" = "CutRoom-Whisper-Installer" }
    $rels = Invoke-RestMethod -Uri "https://api.github.com/repos/ggml-org/whisper.cpp/releases?per_page=5" -Headers $headers @webArgs -TimeoutSec 15
    foreach ($rel in $rels) {
      $hit = $rel.assets | Where-Object { $_.name -eq "whisper-bin-x64.zip" } | Select-Object -First 1
      if ($hit) { $zipUrl = $hit.browser_download_url; break }
    }
  } catch {
    Write-Host "  (Using fallback release URL: $zipUrl)" -ForegroundColor Yellow
  }

  $tmpZip = Join-Path $env:TEMP "cutroom_whisper_bin_x64.zip"
  Write-Host "  Downloading $zipUrl ..."
  Invoke-WebRequest -Uri $zipUrl -OutFile $tmpZip -UseBasicParsing @webArgs
  Expand-Archive -Path $tmpZip -DestinationPath $binDir -Force
  Remove-Item $tmpZip -Force -ErrorAction SilentlyContinue
  $cliInstalled = Get-ChildItem -Path $binDir -Recurse -Filter "whisper-cli.exe" | Select-Object -First 1
  if (-not $cliInstalled) { throw "whisper-cli.exe not found inside extracted archive" }
  Write-Host "  Installed -> $($cliInstalled.FullName)" -ForegroundColor Green
}

# 2. Download selected GGML model (tiny 75MB | base 142MB | small 466MB | turbo 547MB)
$modelMap = @{
  "tiny"   = "ggml-tiny.bin"
  "base"   = "ggml-base.bin"
  "small"  = "ggml-small.bin"
  "medium" = "ggml-medium.bin"
  "turbo"  = "ggml-large-v3-turbo-q5_0.bin"
}
$modelFile = $modelMap[$Model]
$modelOut  = Join-Path $modelsDir $modelFile

if ((Test-Path $modelOut) -and ((Get-Item $modelOut).Length -gt 20MB)) {
  Write-Host ("[2/2] Model {0} already present ({1:F1} MB) -> {2}" -f $modelFile, ((Get-Item $modelOut).Length / 1MB), $modelOut) -ForegroundColor Green
} else {
  $hfHost = if ($UseHfMirror) { "https://hf-mirror.com" } else { "https://huggingface.co" }
  $modelUrl = "$hfHost/ggerganov/whisper.cpp/resolve/main/$modelFile"
  Write-Host "[2/2] Downloading GGML model $modelFile from $hfHost ..."
  try {
    Invoke-WebRequest -Uri $modelUrl -OutFile "$modelOut.part" -UseBasicParsing @webArgs
  } catch {
    if (-not $UseHfMirror) {
      Write-Host "  HuggingFace direct download failed, retrying via hf-mirror.com..." -ForegroundColor Yellow
      $mirrorUrl = "https://hf-mirror.com/ggerganov/whisper.cpp/resolve/main/$modelFile"
      Invoke-WebRequest -Uri $mirrorUrl -OutFile "$modelOut.part" -UseBasicParsing @webArgs
    } else {
      throw
    }
  }
  Move-Item -Force "$modelOut.part" $modelOut
  Write-Host ("  Model ready ({0:F1} MB) -> {1}" -f ((Get-Item $modelOut).Length / 1MB), $modelOut) -ForegroundColor Green
}

Write-Host "`nWHISPER_SETUP_COMPLETE — Click Refresh inside CutRoom Voice & CC tab (or call MCP tool transcribe_captions)!" -ForegroundColor Cyan
