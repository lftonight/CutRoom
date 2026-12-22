//! Deterministic local shot detection and subject framing for ordinary media.
//! Positions are source-space centres. No sampled pixels are written to disk.
use crate::model::{Clip, MediaAsset, MediaKind};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::{path::Path, process::Stdio, time::Duration};
use tokio::{io::AsyncReadExt, process::Command};

const W: usize = 96;
const H: usize = 54;
const FRAME: usize = W * H * 3;
const MAX_FRAMES: usize = 480;
const MAX_SHOTS: usize = 64;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Shot {
    /// Half-open interval in clip-local seconds, including speed changes.
    pub start: f64,
    pub end: f64,
    pub x: f64,
    pub y: f64,
    /// Keep the entire source visible if one crop cannot contain its content.
    pub protect: bool,
}

pub async fn analyze(asset: &MediaAsset, clip: &Clip, w: u32, h: u32) -> Result<Vec<Shot>> {
    let still = asset.kind == MediaKind::Image;
    let duration = clip.duration;
    let source_seconds = duration * clip.speed;
    ensure!(
        asset.kind != MediaKind::Audio
            && asset.width > 0
            && asset.height > 0
            && w > 0
            && h > 0
            && duration.is_finite()
            && duration > 0.0
            && clip.source_start.is_finite()
            && clip.source_start >= 0.0
            && source_seconds.is_finite()
            && source_seconds > 0.0,
        "Invalid source or trim for reframing"
    );
    let ratio = w as f64 * asset.height as f64 / (h as f64 * asset.width as f64);
    if (ratio - 1.0).abs() < 0.001 {
        return Ok(vec![Shot {
            start: 0.0,
            end: duration,
            x: 0.5,
            y: 0.5,
            protect: false,
        }]);
    }

    // Preserve source-frame cuts for short clips. Limit longer clips by sampling
    // evenly across the *trimmed* range rather than only its first seconds.
    let native_rate = if asset.fps.is_finite() && asset.fps > 0.0 {
        asset.fps
    } else {
        30.0
    };
    let rate = native_rate
        .min(60.0)
        .min(MAX_FRAMES as f64 / source_seconds);
    let frames = if still { 1 } else { MAX_FRAMES };
    let ff = crate::ffmpeg::find_binary("ffmpeg").context("FFmpeg unavailable")?;
    let mut cmd = Command::new(ff);
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);
    cmd.kill_on_drop(true)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .args([
            "-nostdin",
            "-hide_banner",
            "-loglevel",
            "error",
            "-filter_threads",
            "1",
            "-threads",
            "2",
            "-protocol_whitelist",
            "file",
        ]);
    let mut vf = String::new();
    if !still {
        cmd.args([
            "-ss",
            &format!("{:.8}", clip.source_start),
            "-t",
            &format!("{source_seconds:.8}"),
        ]);
        vf = format!("fps=fps={rate:.10}:start_time=0:round=up:eof_action=pass,");
    }
    vf.push_str(&format!("scale={W}:{H}:flags=area"));
    let path = Path::new(&asset.path);
    ensure!(
        !asset.path.starts_with('-')
            && !asset.path.starts_with("//")
            && !asset.path.starts_with(r"\\")
            && path.is_file(),
        "Expected a local file"
    );
    cmd.arg("-i").arg(path).args([
        "-map",
        "0:v:0",
        "-an",
        "-sn",
        "-dn",
        "-vf",
        &vf,
        "-frames:v",
        &frames.to_string(),
        "-fps_mode",
        "passthrough",
        "-threads",
        "1",
        "-pix_fmt",
        "rgb24",
        "-f",
        "rawvideo",
        "pipe:1",
    ]);
    let raw = tokio::time::timeout(Duration::from_secs(15), async {
        let mut child = cmd.spawn()?;
        let mut raw = Vec::new();
        let bound = frames * FRAME;
        child
            .stdout
            .take()
            .context("Missing sample pipe")?
            .take((bound + 1) as u64)
            .read_to_end(&mut raw)
            .await?;
        ensure!(
            raw.len() <= bound
                && child.wait().await?.success()
                && !raw.is_empty()
                && raw.len() % FRAME == 0,
            "Invalid reframing samples"
        );
        Ok::<_, anyhow::Error>(raw)
    })
    .await
    .context("Local reframing timed out")??;
    let step = if still {
        duration
    } else {
        1.0 / (rate * clip.speed)
    };
    tokio::task::spawn_blocking(move || plan(&raw, duration, step, ratio))
        .await
        .context("Framing worker failed")
}

// A small pan can put a sharp edge on a new sample column. Genuine cuts
// usually retain their contrast when averaged over spatial neighbourhoods.
fn coarse_change(a: &[u8], b: &[u8]) -> f64 {
    const SIDE: usize = 6;
    let mut energy = 0.0;
    for top in (0..H).step_by(SIDE) {
        for left in (0..W).step_by(SIDE) {
            let mut diff = [0.0; 3];
            for y in top..top + SIDE {
                for x in left..left + SIDE {
                    let k = 3 * (y * W + x);
                    for c in 0..3 {
                        diff[c] += a[k + c] as f64 - b[k + c] as f64;
                    }
                }
            }
            energy += diff.iter().map(|v| v * v).sum::<f64>();
        }
    }
    (energy / (FRAME * SIDE * SIDE) as f64).sqrt()
}

fn plan(raw: &[u8], duration: f64, step: f64, ratio: f64) -> Vec<Shot> {
    let frames: Vec<_> = raw.chunks_exact(FRAME).collect();
    // RMS detects a jump between small subjects even on a constant backdrop.
    // Require an isolated peak above BOTH neighbours to reject motion and flashes.
    let mut delta = vec![0.0; frames.len() + 1];
    for (i, pair) in frames.windows(2).enumerate() {
        let square: f64 = pair[0]
            .iter()
            .zip(pair[1])
            .map(|(a, b)| (*a as f64 - *b as f64).powi(2))
            .sum();
        delta[i + 1] = (square / FRAME as f64).sqrt();
    }
    let mut candidates = (1..frames.len())
        .filter(|&i| {
            delta[i] > 15.0
                && delta[i] > 7.0 + 1.65 * delta[i - 1].max(delta[i + 1])
                && duration - i as f64 * step >= 0.15
                && coarse_change(frames[i - 1], frames[i]) > delta[i] * 0.48
        })
        .collect::<Vec<_>>();
    candidates.sort_by(|a, b| delta[*b].total_cmp(&delta[*a]));
    let mut cuts = vec![0];
    for i in candidates {
        if cuts.len() >= MAX_SHOTS {
            break;
        }
        if cuts.iter().all(|&b| i.abs_diff(b) as f64 * step >= 0.15) {
            cuts.push(i);
        }
    }
    cuts.sort_unstable();
    cuts.push(frames.len());
    cuts.windows(2)
        .map(|bounds| {
            let (first, last) = (bounds[0], bounds[1]);
            let (x, y, protect) = focus(&frames[first..last], ratio);
            Shot {
                start: first as f64 * step,
                end: if last == frames.len() {
                    duration
                } else {
                    last as f64 * step
                },
                x,
                y,
                protect,
            }
        })
        .collect()
}

fn distance(a: &[u8], b: &[u8]) -> f64 {
    a[0].abs_diff(b[0]) as f64 * 0.3
        + a[1].abs_diff(b[1]) as f64 * 0.5
        + a[2].abs_diff(b[2]) as f64 * 0.2
}

fn focus(frames: &[&[u8]], ratio: f64) -> (f64, f64, bool) {
    let mut cols = [0.0; W];
    let mut rows = [0.0; H];
    let mut broad = 0;
    // A few distributed observations give each part of the shot equal weight.
    // Motion uses adjacent frames, never frames across a cut.
    for i in (0..frames.len()).step_by(frames.len().div_ceil(32)) {
        let f = frames[i];
        let prev = frames[i.saturating_sub(1)];
        let pixel = |k: usize| &f[3 * k..3 * k + 3];
        let mut border = [0usize; 3];
        let rim = (0..W)
            .flat_map(|x| [x, x + W * (H - 1)])
            .chain((1..H - 1).flat_map(|y| [y * W, (y + 1) * W - 1]));
        for k in rim.clone() {
            for c in 0..3 {
                border[c] += pixel(k)[c] as usize;
            }
        }
        let n = (2 * (W + H - 2)) as f64;
        let bg = border.map(|c| (c as f64 / n).round() as u8);
        let spread = rim.map(|k| distance(pixel(k), &bg)).sum::<f64>() / n;
        let mut cx = [0.0; W];
        let mut cy = [0.0; H];
        let mut text_rows = 0;
        for y in 1..H - 1 {
            let (mut transitions, mut left, mut right) = (0, W, 0);
            for x in 1..W - 1 {
                let k = y * W + x;
                let rgb = pixel(k);
                let dx = distance(rgb, pixel(k - 1));
                let dy = distance(rgb, pixel(k - W));
                if dx > 42.0 {
                    transitions += 1;
                    left = left.min(x);
                    right = x;
                }
                let edge = (dx.max(dy) - 12.0).max(0.0);
                let motion = (distance(rgb, &prev[k * 3..k * 3 + 3]) - 15.0).max(0.0);
                let fg = (distance(rgb, &bg) - spread - 15.0).max(0.0);
                let score = edge * edge + 2.0 * motion * motion + fg * fg / (4.0 + spread);
                cx[x] += score;
                cy[y] += score;
            }
            // Horizontal runs of many alternating edges are a screen/text clue.
            if transitions >= 9 && (right - left) as f64 > ratio * W as f64 {
                text_rows += 1;
            }
        }
        if text_rows >= 2 {
            broad += 1;
        }
        let total = cx.iter().sum::<f64>().max(1.0);
        for (dst, v) in cols.iter_mut().zip(cx) {
            *dst += v / total;
        }
        for (dst, v) in rows.iter_mut().zip(cy) {
            *dst += v / total;
        }
    }
    let (x, lost_x) = window(&cols, ratio.min(1.0));
    let (y, lost_y) = window(&rows, (1.0 / ratio).min(1.0));
    (x, y, lost_x || lost_y || broad > 0)
}

// Prefer the most informative crop. The output centre is fixed across a shot,
// so an unstable detector cannot cause visible frame-to-frame shaking.
fn window(mass: &[f64], fraction: f64) -> (f64, bool) {
    let n = mass.len();
    let width = (fraction * n as f64).round().clamp(1.0, n as f64) as usize;
    let total = mass.iter().sum::<f64>();
    if total <= 1e-9 {
        return (0.5, false);
    }
    let mut best = (0.0, 0.0, 0.5);
    for (start, slice) in mass.windows(width).enumerate() {
        let covered = slice.iter().sum::<f64>();
        let centre = start as f64 + width as f64 * 0.5;
        let penalty = slice
            .iter()
            .enumerate()
            .map(|(i, v)| v * ((i as f64 + 0.5) / width as f64 - 0.5).powi(2))
            .sum::<f64>();
        let score = covered - penalty;
        if score > best.0 {
            best = (score, covered, centre / n as f64);
        }
    }
    (best.2, best.1 < total * 0.68)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(left: usize) -> Vec<u8> {
        let mut raw = vec![10; FRAME];
        for y in 10..28 {
            for x in left..left + 12 {
                let i = 3 * (y * W + x);
                raw[i..i + 3].copy_from_slice(&[135, 180, 250]);
            }
        }
        raw
    }

    #[test]
    fn hard_cut_tracks_left_and_right_in_both_portraits() {
        let mut raw = card(7).repeat(20);
        raw.extend(card(78).repeat(15));
        for ratio in [3.0 / 4.0, 9.0 / 16.0] {
            // Clip plays at 2x, so 20 samples at 25 Hz span 0.4 timeline seconds.
            let s = plan(&raw, 0.7, 1.0 / 50.0, ratio * 9.0 / 16.0);
            assert_eq!(s.len(), 2);
            assert_eq!(
                (s[0].start, s[0].end, s[1].start, s[1].end),
                (0.0, 0.4, 0.4, 0.7)
            );
            assert!(s[0].x < 0.25 && s[1].x > 0.75);
            assert!(s.iter().all(|shot| !shot.protect));
        }
    }

    #[test]
    fn camera_drift_and_one_frame_flash_do_not_jump() {
        let raw: Vec<u8> = (0..45)
            .flat_map(|i| {
                if i == 22 {
                    vec![230; FRAME]
                } else {
                    card(9 + i / 5)
                }
            })
            .collect();
        let s = plan(&raw, 1.5, 1.0 / 30.0, 0.32);
        assert_eq!(s.len(), 1);
        assert!(s[0].x < 0.3 && !s[0].protect);
    }

    #[test]
    fn distributed_content_is_protected() {
        let raw: Vec<u8> = card(4)
            .into_iter()
            .zip(card(76))
            .map(|(a, b)| a.max(b))
            .collect();
        assert!(plan(&raw, 4.0, 4.0, 0.42)[0].protect);
        let mut text = card(4);
        for x in (8..88).step_by(4) {
            for y in 39..43 {
                let p = (y * W + x) * 3;
                text[p..p + 3].fill(240);
            }
        }
        assert!(plan(&text, 1.0, 1.0, 0.32)[0].protect);
    }

    #[test]
    fn uniform_picture_and_tall_source() {
        let blank = plan(&vec![200; FRAME], 0.05, 0.05, 0.32)[0];
        assert_eq!((blank.x, blank.y), (0.5, 0.5));
        let portrait = plan(&card(20), 2.0, 2.0, 2.0)[0];
        assert!(portrait.y < 0.42 && !portrait.protect);
    }

    #[test]
    fn busy_edits_have_bounded_contiguous_intervals() {
        let raw: Vec<u8> = (0..80)
            .flat_map(|i| card(if i % 2 == 0 { 5 } else { 75 }).repeat(3))
            .collect();
        let shots = plan(&raw, 24.0, 0.1, 0.32);
        assert_eq!(shots.len(), MAX_SHOTS);
        assert!(shots
            .windows(2)
            .all(|p| p[0].end == p[1].start && p[0].end > p[0].start));
        assert_eq!(shots.last().unwrap().end, 24.0);
    }
}
