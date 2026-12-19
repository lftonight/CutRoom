param(
  [string]$ExePath = ""
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
if (-not $ExePath) {
  $ExePath = Join-Path $root "src-tauri\target\release\cutroom.exe"
}

function Find-Tool([string]$Name) {
  $envKey = "CUTROOM_" + $Name.ToUpper()
  $fromEnv = [Environment]::GetEnvironmentVariable($envKey)
  if ($fromEnv -and (Test-Path $fromEnv)) { return $fromEnv }
  $cmd = Get-Command $Name -ErrorAction SilentlyContinue
  if ($cmd) { return $cmd.Source }
  foreach ($cand in @(
    (Join-Path $env:USERPROFILE ".workbuddy\binaries\ffmpeg\$Name.exe"),
    (Join-Path $env:USERPROFILE "ffmpeg\bin\$Name.exe")
  )) {
    if (Test-Path $cand) { return $cand }
  }
  throw "$Name.exe not found. Please add FFmpeg to PATH or set $envKey."
}

$ff = Find-Tool "ffmpeg"
$ffp = Find-Tool "ffprobe"
$tmpDir = Join-Path $env:TEMP "cutroom_e2e"
New-Item -ItemType Directory -Force -Path $tmpDir | Out-Null

$clip1Path = Join-Path $tmpDir "clip1_3s.mp4"
$clip2Path = Join-Path $tmpDir "clip2_3s.mp4"
$testBgm = Join-Path $tmpDir "bgm_6s.wav"
Write-Host "Generating two 3-second 1080p clips (for real xfade verification) + BGM..."
& $ff -hide_banner -loglevel error -y `
  -f lavfi -i "testsrc2=duration=3:size=1920x1080:rate=30" `
  -f lavfi -i "sine=frequency=440:duration=3" `
  -c:v libx264 -preset ultrafast -pix_fmt yuv420p -c:a aac -shortest $clip1Path
& $ff -hide_banner -loglevel error -y `
  -f lavfi -i "smptehdbars=duration=3:size=1920x1080:rate=30" `
  -f lavfi -i "sine=frequency=523:duration=3" `
  -c:v libx264 -preset ultrafast -pix_fmt yuv420p -c:a aac -shortest $clip2Path
& $ff -hide_banner -loglevel error -y `
  -f lavfi -i "sine=frequency=220:duration=6" -c:a pcm_s16le $testBgm

$outMp4 = Join-Path $tmpDir "exported_phase3_e2e.mp4"
if (Test-Path $outMp4) { Remove-Item $outMp4 -Force }

Stop-Process -Name "cutroom" -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 300
Write-Host "Starting CutRoom: $ExePath"
$proc = Start-Process -FilePath $ExePath -PassThru

try {
  $ready = $false
  $health = $null
  for ($i = 0; $i -lt 30; $i++) {
    Start-Sleep -Milliseconds 400
    try {
      $h = Invoke-RestMethod -Uri "http://127.0.0.1:47920/health" -TimeoutSec 2
      if ($h.ok) {
        $health = $h
        Write-Host "HEALTH OK: v$($h.version) nvencH264=$($h.runtime.nvencH264) voices=$($h.voices) fonts=$($h.fonts) sfx=$($h.sfx) transitions=$($h.transitions) motions=$($h.motions)"
        $ready = $true
        break
      }
    } catch {}
  }
  if (-not $ready) { throw "CutRoom MCP/HTTP server did not come online on :47920" }

  function Call-Mcp([string]$Method, $Params) {
    $body = @{ jsonrpc = "2.0"; id = 1; method = $Method; params = $Params } | ConvertTo-Json -Depth 10 -Compress
    $bytes = [System.Text.Encoding]::UTF8.GetBytes($body)
    return Invoke-RestMethod -Uri "http://127.0.0.1:47920/mcp" -Method Post -ContentType "application/json; charset=utf-8" -Body $bytes -TimeoutSec 45
  }

  $init = Call-Mcp "initialize" @{ protocolVersion = "2025-03-26"; clientInfo = @{ name = "e2e-p3"; version = "3.0" }; capabilities = @{} }
  $tools = Call-Mcp "tools/list" @{}
  Write-Host "MCP READY: $($init.result.serverInfo.name) v$($init.result.serverInfo.version), tools=$($tools.result.tools.Count)"
  if ($tools.result.tools.Count -ne 42) { throw "Expected 42 MCP tools, got $($tools.result.tools.Count)" }

  # 1. Verify catalogs + HTTP /sfx endpoint
  $trs = (Call-Mcp "tools/call" @{ name = "list_transitions"; arguments = @{} }).result.content[0].text | ConvertFrom-Json
  $mots = (Call-Mcp "tools/call" @{ name = "list_motions"; arguments = @{} }).result.content[0].text | ConvertFrom-Json
  $sfxList = (Call-Mcp "tools/call" @{ name = "list_sfx"; arguments = @{} }).result.content[0].text | ConvertFrom-Json
  $fontsList = (Call-Mcp "tools/call" @{ name = "list_fonts"; arguments = @{} }).result.content[0].text | ConvertFrom-Json
  Write-Host "CATALOGS OK: transitions=$($trs.Count), motions=$($mots.Count), sfx=$($sfxList.Count), fonts=$($fontsList.Count)"

  $sfxResp = Invoke-WebRequest -Uri "http://127.0.0.1:47920/sfx/whoosh_fast" -UseBasicParsing
  if ($sfxResp.StatusCode -ne 200 -or $sfxResp.RawContentLength -lt 1000) { throw "SFX HTTP audition failed" }
  Write-Host "HTTP SFX AUDITION OK: whoosh_fast=$($sfxResp.RawContentLength)B"

  # 2. Import clips + BGM
  $imp = Call-Mcp "tools/call" @{ name = "import_media"; arguments = @{ paths = @($clip1Path, $clip2Path, $testBgm) } }
  $impJson = $imp.result.content[0].text | ConvertFrom-Json
  $v1Asset = ($impJson.imported | Where-Object { $_.name -eq "clip1_3s.mp4" } | Select-Object -First 1).id
  $v2Asset = ($impJson.imported | Where-Object { $_.name -eq "clip2_3s.mp4" } | Select-Object -First 1).id
  $bgmAsset = ($impJson.imported | Where-Object { $_.name -eq "bgm_6s.wav" } | Select-Object -First 1).id

  # 3. Place clips on V1 (0..3s and 3..6s), PiP on V2 (0.4..2.6s), BGM on A2
  $c1 = ((Call-Mcp "tools/call" @{ name = "add_clip"; arguments = @{ asset_id = $v1Asset; track = "V1"; start = 0 } }).result.content[0].text | ConvertFrom-Json).added | Where-Object { $_.kind -eq "video" } | Select-Object -First 1
  $c2 = ((Call-Mcp "tools/call" @{ name = "add_clip"; arguments = @{ asset_id = $v2Asset; track = "V1"; start = 3.0 } }).result.content[0].text | ConvertFrom-Json).added | Where-Object { $_.kind -eq "video" } | Select-Object -First 1
  $pip = ((Call-Mcp "tools/call" @{ name = "add_clip"; arguments = @{ asset_id = $v2Asset; track = "V2"; start = 0.4; duration = 2.2 } }).result.content[0].text | ConvertFrom-Json).added | Where-Object { $_.kind -eq "video" } | Select-Object -First 1
  $null = Call-Mcp "tools/call" @{ name = "add_clip"; arguments = @{ asset_id = $bgmAsset; track = "A2"; start = 0 } }

  # 4. Motions + Real FFmpeg xfade Transition (circleOpen 0.7s)
  $m1 = Call-Mcp "tools/call" @{ name = "set_motion"; arguments = @{ clip_id = $c1.id; preset = "kenBurnsIn"; intensity = 1.2; speed = 1.0 } }
  $m2 = Call-Mcp "tools/call" @{ name = "set_motion"; arguments = @{ clip_id = $c2.id; preset = "shakeImpact"; intensity = 1.1; speed = 1.0 } }
  $trRes = Call-Mcp "tools/call" @{ name = "set_transition"; arguments = @{ clip_id = $c2.id; kind = "circleOpen"; duration = 0.7 } }
  if ($m1.result.isError -or $m2.result.isError -or $trRes.result.isError) { throw "Motion or Transition failed" }

  # 5. Rounded PiP on V2
  $null = Call-Mcp "tools/call" @{ name = "set_transform"; arguments = @{ clip_id = $pip.id; scale = 0.30; x = 0.31; y = 0.28 } }
  $null = Call-Mcp "tools/call" @{ name = "set_mask"; arguments = @{ clip_id = $pip.id; enabled = $true; shape = "rounded"; corner_radius = 28; shadow = $true } }

  # 6. Animated Title (auto-uses Smiley Sans if installed, else default system font)
  $titleFont = ($fontsList | Where-Object { $_.family -eq "Smiley Sans" } | Select-Object -First 1)
  $titleArgs = @{ clip_id = ""; font_size = 76; animation = "slideUp"; bg_box = $true; bg_color = "#0f172a"; y = 0.14 }
  $tRes = Call-Mcp "tools/call" @{ name = "add_title"; arguments = @{ text = "CutRoom 开源剪辑演示"; start = 0.2; duration = 2.6 } }
  $titleArgs.clip_id = ($tRes.result.content[0].text | ConvertFrom-Json).added.id
  if ($titleFont) { $titleArgs.font_id = $titleFont.id }
  $null = Call-Mcp "tools/call" @{ name = "set_title_style"; arguments = $titleArgs }

  # 7. Open-source SFX inserts
  $null = Call-Mcp "tools/call" @{ name = "add_sfx"; arguments = @{ sfx_id = "whoosh_fast"; start = 2.75; gain_db = -1.5 } }
  $null = Call-Mcp "tools/call" @{ name = "add_sfx"; arguments = @{ sfx_id = "boom_impact"; start = 3.0; gain_db = -1.0 } }

  # 8. Voiceover + Captions + Sidechain BGM Ducking
  $voRes = Call-Mcp "tools/call" @{
    name = "generate_voiceover"
    arguments = @{
      text = "欢迎使用 CutRoom 开源视频剪辑软件，支持转场、运镜、音效与硬件导出。"
      rate = 1.05
      start = 0.3
      track = "A1"
      add_caption = $true
    }
  }
  if ($voRes.result.isError) { throw "generate_voiceover failed" }
  $null = Call-Mcp "tools/call" @{ name = "set_captions"; arguments = @{ animation = "pop"; font_size = 58; bg_opacity = 0.62 } }
  $null = Call-Mcp "tools/call" @{ name = "set_track_ducking"; arguments = @{ track = "A2"; duck_under = "A1"; duck_db = -14 } }

  # 9. Export (auto-picks h264_nvenc if available, else libx264)
  $codec = if ($health.runtime.nvencH264) { "h264_nvenc" } else { "libx264" }
  $exp = Call-Mcp "tools/call" @{
    name = "export"
    arguments = @{
      output_path = $outMp4
      shape = "original"
      height = 1080
      codec = $codec
      quality = "high"
      loudness_lufs = -14
      burn_captions = $true
    }
  }
  $jobId = ($exp.result.content[0].text | ConvertFrom-Json).job_id
  Write-Host "EXPORT STARTED ($codec): job=$jobId"

  for ($i = 0; $i -lt 120; $i++) {
    Start-Sleep -Milliseconds 500
    $st = Call-Mcp "tools/call" @{ name = "export_status"; arguments = @{ job_id = $jobId } }
    $stJson = $st.result.content[0].text | ConvertFrom-Json
    if ($stJson.state -eq "done") {
      Write-Host "EXPORT DONE: encoder=$($stJson.encoderUsed), elapsed=$([math]::Round($stJson.elapsedSecs, 2))s"
      break
    } elseif ($stJson.state -eq "failed") {
      throw "Export failed: $($stJson.message)"
    }
  }

  if (-not (Test-Path $outMp4)) { throw "Exported MP4 missing!" }
  $probe = (& $ffp -v quiet -print_format json -show_format -show_streams $outMp4) | ConvertFrom-Json
  $vs = $probe.streams | Where-Object { $_.codec_type -eq "video" } | Select-Object -First 1
  $as = $probe.streams | Where-Object { $_.codec_type -eq "audio" } | Select-Object -First 1
  Write-Host "VERIFIED MP4: $($vs.width)x$($vs.height) $($vs.codec_name), audio=$($as.codec_name), dur=$($probe.format.duration)s, size=$([math]::Round((Get-Item $outMp4).Length/1KB, 1)) KB"

  $frame1 = Join-Path $tmpDir "frame_t1.4s.jpg"
  $frame2 = Join-Path $tmpDir "frame_xfade_t3.35s.jpg"
  & $ff -hide_banner -loglevel error -y -ss 1.4 -i $outMp4 -frames:v 1 -q:v 3 $frame1
  & $ff -hide_banner -loglevel error -y -ss 3.35 -i $outMp4 -frames:v 1 -q:v 3 $frame2
  Write-Host "FRAMES CAPTURED: $frame1 & $frame2"
}
finally {
  if ($proc -and -not $proc.HasExited) {
    Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
  }
}
