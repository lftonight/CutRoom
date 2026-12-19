<#
.SYNOPSIS
  One-click downloader for 8 curated SIL Open Font License 1.1 (free commercial use)
  Chinese & English fonts into %LOCALAPPDATA%\CutRoom\fonts.
.EXAMPLE
  powershell -ExecutionPolicy Bypass -File .\scripts\download-ofl-fonts.ps1
  powershell -ExecutionPolicy Bypass -File .\scripts\download-ofl-fonts.ps1 -Proxy http://127.0.0.1:7890
#>
param(
  [string]$Proxy = ""
)

$ErrorActionPreference = "Stop"
$fontsDir = Join-Path $env:LOCALAPPDATA "CutRoom\fonts"
New-Item -ItemType Directory -Force -Path $fontsDir | Out-Null

$fonts = @(
  @{
    Name = "SmileySans-Oblique.ttf"
    Title = "得意黑 (Smiley Sans, SIL OFL 1.1)"
    Url = "https://github.com/atelier-anchor/smiley-sans/releases/download/v2.0.1/smiley-sans-v2.0.1.zip"
    ZipEntry = "SmileySans-Oblique.ttf"
  },
  @{
    Name = "LXGWWenKai-Medium.ttf"
    Title = "霞鹜文楷 (LXGW WenKai, SIL OFL 1.1)"
    Url = "https://github.com/lxgw/LxgwWenKai/releases/download/v1.501/LXGWWenKai-Medium.ttf"
  },
  @{
    Name = "ZCOOLKuaiLe-Regular.ttf"
    Title = "站酷快乐体 (ZCOOL KuaiLe, SIL OFL 1.1)"
    Url = "https://raw.githubusercontent.com/google/fonts/main/ofl/zcoolkuaile/ZCOOLKuaiLe-Regular.ttf"
  },
  @{
    Name = "ZCOOLQingKeHuangYou-Regular.ttf"
    Title = "站酷庆科黄油体 (ZCOOL QingKe HuangYou, SIL OFL 1.1)"
    Url = "https://raw.githubusercontent.com/google/fonts/main/ofl/zcoolqingkehuangyou/ZCOOLQingKeHuangYou-Regular.ttf"
  },
  @{
    Name = "ZCOOLXiaoWei-Regular.ttf"
    Title = "站酷小薇LOGO体 (ZCOOL XiaoWei, SIL OFL 1.1)"
    Url = "https://raw.githubusercontent.com/google/fonts/main/ofl/zcoolxiaowei/ZCOOLXiaoWei-Regular.ttf"
  },
  @{
    Name = "MaShanZheng-Regular.ttf"
    Title = "马善政毛笔楷书 (Ma Shan Zheng, SIL OFL 1.1)"
    Url = "https://raw.githubusercontent.com/google/fonts/main/ofl/mashanzheng/MaShanZheng-Regular.ttf"
  },
  @{
    Name = "ZhiMangXing-Regular.ttf"
    Title = "钟齐志莽行书 (Zhi Mang Xing, SIL OFL 1.1)"
    Url = "https://raw.githubusercontent.com/google/fonts/main/ofl/zhimangxing/ZhiMangXing-Regular.ttf"
  },
  @{
    Name = "JetBrainsMono-Variable.ttf"
    Title = "JetBrains Mono (SIL OFL 1.1)"
    Url = "https://raw.githubusercontent.com/google/fonts/main/ofl/jetbrainsmono/JetBrainsMono%5Bwght%5D.ttf"
  }
)

Write-Host "Target fonts directory: $fontsDir" -ForegroundColor Cyan

foreach ($f in $fonts) {
  $dest = Join-Path $fontsDir $f.Name
  if ((Test-Path $dest) -and (Get-Item $dest).Length -gt 50000) {
    Write-Host "[SKIP] $($f.Title) already installed." -ForegroundColor DarkGray
    continue
  }

  Write-Host "[GET ] $($f.Title) ..." -ForegroundColor Yellow
  $curlArgs = @("-sSL")
  if ($Proxy) { $curlArgs += @("-x", $Proxy) }

  if ($f.ZipEntry) {
    $tmpZip = Join-Path $env:TEMP ("cutroom_font_" + [guid]::NewGuid().ToString("N") + ".zip")
    $tmpDir = Join-Path $env:TEMP ("cutroom_font_" + [guid]::NewGuid().ToString("N"))
    & curl.exe @curlArgs -o $tmpZip $f.Url
    Expand-Archive -Path $tmpZip -DestinationPath $tmpDir -Force
    $found = Get-ChildItem -Path $tmpDir -Recurse -Filter $f.ZipEntry | Select-Object -First 1
    if ($found) { Copy-Item $found.FullName $dest -Force }
    Remove-Item $tmpZip, $tmpDir -Recurse -Force -ErrorAction SilentlyContinue
  } else {
    & curl.exe @curlArgs -o $dest $f.Url
  }

  if ((Test-Path $dest) -and (Get-Item $dest).Length -gt 50000) {
    $kb = [math]::Round((Get-Item $dest).Length / 1KB, 1)
    Write-Host "[ OK ] $($f.Name) ($kb KB)" -ForegroundColor Green
  } else {
    Remove-Item $dest -Force -ErrorAction SilentlyContinue
    Write-Host "[WARN] Failed to download $($f.Name); you can re-run with -Proxy if GitHub is slow." -ForegroundColor Red
  }
}

Write-Host "`nDone! Restart CutRoom or click Refresh in the Font Picker." -ForegroundColor Green
