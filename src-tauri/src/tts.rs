use crate::model::{SilenceSpan, TtsRequest, VoiceInfo};
use anyhow::{anyhow, Context, Result};
use std::path::PathBuf;
use std::process::Command;
use tokio::process::Command as AsyncCommand;
use uuid::Uuid;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

fn voiceover_dir() -> PathBuf {
    let dir = dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("CutRoom")
        .join("voiceovers");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn list_available_voices() -> Vec<VoiceInfo> {
    let mut voices = Vec::new();

    #[cfg(windows)]
    {
        let script = r#"
$ErrorActionPreference = 'SilentlyContinue'
$null = [Windows.Media.SpeechSynthesis.SpeechSynthesizer, Windows.Media.SpeechSynthesis, ContentType=WindowsRuntime]
if ([Windows.Media.SpeechSynthesis.SpeechSynthesizer]::AllVoices) {
  foreach ($v in [Windows.Media.SpeechSynthesis.SpeechSynthesizer]::AllVoices) {
    Write-Output "ONECORE|$($v.DisplayName)|$($v.Language)|$($v.Gender)"
  }
}
Add-Type -AssemblyName System.Speech
$s = New-Object System.Speech.Synthesis.SpeechSynthesizer
foreach ($v in $s.GetInstalledVoices()) {
  $vi = $v.VoiceInfo
  Write-Output "SAPI|$($vi.Name)|$($vi.Culture.Name)|$($vi.Gender)"
}
$s.Dispose()
"#;
        let mut cmd = Command::new("powershell.exe");
        cmd.creation_flags(CREATE_NO_WINDOW);
        if let Ok(out) = cmd
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                script,
            ])
            .output()
        {
            let text = String::from_utf8_lossy(&out.stdout);
            let mut seen = std::collections::HashSet::new();
            for line in text.lines() {
                let parts: Vec<&str> = line.trim().split('|').collect();
                if parts.len() >= 4 {
                    let engine = if parts[0] == "ONECORE" {
                        "windows-onecore"
                    } else {
                        "windows-sapi"
                    };
                    let name = parts[1].trim().to_string();
                    let lang = parts[2].trim().to_string();
                    let gender = parts[3].trim().to_string();
                    let key = format!("{engine}:{name}");
                    if !name.is_empty() && seen.insert(key) {
                        voices.push(VoiceInfo {
                            id: name.clone(),
                            name,
                            language: lang,
                            gender,
                            engine: engine.to_string(),
                        });
                    }
                }
            }
        }
    }

    if voices.is_empty() {
        voices.push(VoiceInfo {
            id: "Microsoft Huihui".into(),
            name: "Microsoft Huihui (中文女声)".into(),
            language: "zh-CN".into(),
            gender: "Female".into(),
            engine: "windows-onecore".into(),
        });
    }

    voices
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

pub async fn synthesize_voiceover(req: &TtsRequest) -> Result<PathBuf> {
    let text = req.text.trim();
    if text.is_empty() {
        return Err(anyhow!("Voiceover text cannot be empty"));
    }

    // Mode 1: OpenAI-compatible HTTP TTS API (e.g. local Kokoro / CosyVoice / FishSpeech / OpenAI)
    if let Some(ref endpoint) = req.api_endpoint {
        let ep = endpoint.trim();
        if !ep.is_empty() {
            let out_path = voiceover_dir().join(format!("vo_{}.mp3", Uuid::new_v4()));
            let payload_path = std::env::temp_dir().join(format!("cutroom_tts_{}.json", Uuid::new_v4()));
            let payload = serde_json::json!({
                "model": req.api_model.as_deref().unwrap_or("tts-1"),
                "input": text,
                "voice": req.voice.as_deref().unwrap_or("alloy"),
                "speed": req.rate.clamp(0.5, 2.0),
                "response_format": "mp3"
            });
            tokio::fs::write(&payload_path, serde_json::to_vec(&payload)?).await?;

            let mut cmd = AsyncCommand::new("curl.exe");
            #[cfg(windows)]
            cmd.creation_flags(CREATE_NO_WINDOW);
            cmd.args([
                "-fsSL",
                "-X",
                "POST",
                ep,
                "-H",
                "Content-Type: application/json",
                "--data-binary",
                &format!("@{}", payload_path.to_string_lossy()),
                "-o",
                &out_path.to_string_lossy(),
            ]);
            if let Some(ref key) = req.api_key {
                if !key.trim().is_empty() {
                    cmd.args(["-H", &format!("Authorization: Bearer {}", key.trim())]);
                }
            }
            let out = cmd.output().await.context("Failed to execute curl.exe for TTS")?;
            let _ = tokio::fs::remove_file(&payload_path).await;
            if !out.status.success() || !out_path.exists() {
                return Err(anyhow!(
                    "OpenAI-compatible TTS failed: {}",
                    String::from_utf8_lossy(&out.stderr)
                ));
            }
            return Ok(out_path);
        }
    }

    // Mode 2: 100% Offline Windows 11 OneCore / SAPI Speech Synthesis
    let out_path = voiceover_dir().join(format!("vo_{}.wav", Uuid::new_v4()));
    let txt_path = std::env::temp_dir().join(format!("cutroom_tts_{}.txt", Uuid::new_v4()));
    let ssml_path = std::env::temp_dir().join(format!("cutroom_tts_{}.ssml", Uuid::new_v4()));

    let rate = req.rate.clamp(0.5, 2.0);
    let voice_name = req.voice.as_deref().unwrap_or("Microsoft Huihui").trim();
    let rate_pct = format!("{}%", (rate * 100.0).round() as i32);
    // Match xml:lang dynamically so English/international Windows voices work cleanly too!
    let lower_v = voice_name.to_ascii_lowercase();
    let xml_lang = if lower_v.contains("zira")
        || lower_v.contains("david")
        || lower_v.contains("mark")
        || lower_v.contains("aria")
        || lower_v.contains("guy")
        || lower_v.contains("jenny")
        || lower_v.contains("en-")
        || (!text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)) && !lower_v.contains("huihui") && !lower_v.contains("yaoyao") && !lower_v.contains("kangkang"))
    {
        "en-US"
    } else if lower_v.contains("haruka") || lower_v.contains("ayumi") || lower_v.contains("ja-") {
        "ja-JP"
    } else {
        "zh-CN"
    };
    let ssml = format!(
        "<speak version='1.0' xmlns='http://www.w3.org/2001/10/synthesis' xml:lang='{xml_lang}'><prosody rate='{rate_pct}'>{}</prosody></speak>",
        xml_escape(text)
    );
    tokio::fs::write(&txt_path, text.as_bytes()).await?;
    tokio::fs::write(&ssml_path, ssml.as_bytes()).await?;

    let sapi_rate = (((rate - 1.0) * 6.0).round() as i32).clamp(-6, 6);

    let ps_script = r#"
param($VoiceName, $TxtPath, $SsmlPath, $OutPath, $SapiRate)
$ErrorActionPreference = 'Stop'
$useSapi = $VoiceName -like '*Desktop*'
if (-not $useSapi) {
  try {
    Add-Type -AssemblyName System.Runtime.WindowsRuntime
    $null = [Windows.Media.SpeechSynthesis.SpeechSynthesizer, Windows.Media.SpeechSynthesis, ContentType=WindowsRuntime]
    $null = [Windows.Storage.Streams.DataReader, Windows.Storage.Streams, ContentType=WindowsRuntime]
    $asTaskGeneric = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' })[0]
    function Await-WinRT($op, $resultType) {
      $m = $asTaskGeneric.MakeGenericMethod($resultType)
      $t = $m.Invoke($null, @($op))
      $t.Wait()
      return $t.Result
    }
    $synth = New-Object Windows.Media.SpeechSynthesis.SpeechSynthesizer
    $picked = [Windows.Media.SpeechSynthesis.SpeechSynthesizer]::AllVoices | Where-Object { $_.DisplayName -eq $VoiceName -or $_.DisplayName -like "*$VoiceName*" } | Select-Object -First 1
    if ($picked) { $synth.Voice = $picked }
    $ssmlContent = [System.IO.File]::ReadAllText($SsmlPath, [System.Text.Encoding]::UTF8)
    $stream = Await-WinRT ($synth.SynthesizeSsmlToStreamAsync($ssmlContent)) ([Windows.Media.SpeechSynthesis.SpeechSynthesisStream])
    $size = [uint32]$stream.Size
    $reader = New-Object Windows.Storage.Streams.DataReader($stream.GetInputStreamAt(0))
    $null = Await-WinRT ($reader.LoadAsync($size)) ([uint32])
    $bytes = New-Object byte[] $size
    $reader.ReadBytes($bytes)
    [System.IO.File]::WriteAllBytes($OutPath, $bytes)
    $reader.Dispose(); $stream.Dispose(); $synth.Dispose()
    exit 0
  } catch {
    # Fallback cleanly to SAPI
  }
}
Add-Type -AssemblyName System.Speech
$synth = New-Object System.Speech.Synthesis.SpeechSynthesizer
$match = $synth.GetInstalledVoices() | Where-Object { $_.VoiceInfo.Name -like "*$VoiceName*" } | Select-Object -First 1
if ($match) { $synth.SelectVoice($match.VoiceInfo.Name) }
$synth.Rate = [int]$SapiRate
$synth.SetOutputToWaveFile($OutPath)
$plain = [System.IO.File]::ReadAllText($TxtPath, [System.Text.Encoding]::UTF8)
$synth.Speak($plain)
$synth.Dispose()
"#;

    let script_path = std::env::temp_dir().join(format!("cutroom_tts_{}.ps1", Uuid::new_v4()));
    tokio::fs::write(&script_path, ps_script.as_bytes()).await?;

    let mut cmd = AsyncCommand::new("powershell.exe");
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = cmd
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            &script_path.to_string_lossy(),
            "-VoiceName",
            voice_name,
            "-TxtPath",
            &txt_path.to_string_lossy(),
            "-SsmlPath",
            &ssml_path.to_string_lossy(),
            "-OutPath",
            &out_path.to_string_lossy(),
            "-SapiRate",
            &sapi_rate.to_string(),
        ])
        .output()
        .await
        .context("Failed to launch Windows TTS synthesizer")?;

    let _ = tokio::fs::remove_file(&script_path).await;
    let _ = tokio::fs::remove_file(&txt_path).await;
    let _ = tokio::fs::remove_file(&ssml_path).await;

    if !out.status.success() || !out_path.exists() {
        return Err(anyhow!(
            "Windows TTS synthesis failed: {}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }

    Ok(out_path)
}

pub async fn detect_silences(
    ffmpeg: &str,
    file_path: &str,
    noise_db: f64,
    min_duration: f64,
) -> Result<Vec<SilenceSpan>> {
    let mut cmd = AsyncCommand::new(ffmpeg);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let af = format!(
        "silencedetect=noise={:.1}dB:d={:.2}",
        noise_db.clamp(-70.0, -5.0),
        min_duration.clamp(0.1, 10.0)
    );
    let out = cmd
        .args([
            "-hide_banner",
            "-i",
            file_path,
            "-af",
            &af,
            "-f",
            "null",
            "-",
        ])
        .output()
        .await
        .context("Failed to execute ffmpeg silencedetect")?;

    let stderr = String::from_utf8_lossy(&out.stderr);
    let mut spans = Vec::new();
    let mut current_start: Option<f64> = None;

    for line in stderr.lines() {
        if let Some(pos) = line.find("silence_start:") {
            let val = line[pos + "silence_start:".len()..]
                .split_whitespace()
                .next()
                .and_then(|s| s.parse::<f64>().ok());
            if let Some(s) = val {
                current_start = Some(s.max(0.0));
            }
        } else if let Some(pos) = line.find("silence_end:") {
            let rest = &line[pos + "silence_end:".len()..];
            let end_val = rest
                .split_whitespace()
                .next()
                .and_then(|s| s.parse::<f64>().ok());
            if let (Some(s), Some(e)) = (current_start.take(), end_val) {
                if e > s + 0.05 {
                    spans.push(SilenceSpan {
                        start: (s * 1000.0).round() / 1000.0,
                        end: (e * 1000.0).round() / 1000.0,
                        duration: ((e - s) * 1000.0).round() / 1000.0,
                    });
                }
            }
        }
    }

    Ok(spans)
}
