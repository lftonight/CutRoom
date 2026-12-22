//! Timeline markers are integer samples at 48 kHz. The backing audio remains
//! untouched. A replayable recipe and a derived WAV keep playback and export
//! on the same clock, without modifying motion assets or their caches.
use crate::{
    mcp::SharedState,
    model::{ClipKind, MediaAsset, MediaKind, Project},
    motion_edit::replay,
    motion_render::Temp,
};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, path::Path};
use uuid::Uuid;

const RATE: usize = 48000;
const LIMIT: usize = 300 * RATE;
const NOTE: &str = "CutRoom beat render";

fn digest(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Beat {
    id: String,
    sample: usize,
    #[serde(default)]
    label: String,
    #[serde(default)]
    strong: bool,
    #[serde(default)]
    locked: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Warp {
    lo: usize,
    from: usize,
    to: usize,
    hi: usize,
}
impl Warp {
    fn validate(&self, n: usize) -> Result<()> {
        let l = self.from.min(self.to);
        let r = self.from.max(self.to);
        ensure!(self.hi<=n && self.lo<=l && r<=self.hi && l-self.lo>=480 && self.hi-r>=480 &&
            self.hi-self.lo<=4*RATE && r-l<=RATE/2, "Beat shift must stay between adjacent beats with 10 ms clearance and within 500 ms of the original");
        Ok(())
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Render {
    pub(crate) asset_id: String,
    pub(crate) source_id: String,
    moves: Vec<Warp>,
    #[serde(default)]
    source_hash: String,
    #[serde(default)]
    output_hash: String,
}
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Edit {
    Put {
        beat: Beat,
    },
    Delete {
        id: String,
    },
    Snap {
        id: String,
        clip_id: String,
    },
    Shift {
        id: String,
        clip_id: String,
        sample: usize,
    },
}
fn sample(t: f64) -> usize {
    (t * RATE as f64).round() as usize
}
fn find(p: &Project, id: &str) -> Result<usize> {
    p.beats
        .iter()
        .position(|b| b.id == id)
        .context("NO_TARGET: beat")
}
fn audio(p: &Project, id: &str) -> Result<usize> {
    let i = p
        .clips
        .iter()
        .position(|c| c.id == id)
        .context("NO_TARGET: clip")?;
    let c = &p.clips[i];
    ensure!(
        c.kind == ClipKind::Audio && c.link_id.is_none(),
        "Select an unlinked audio clip"
    );
    ensure!(
        !p.track_by_ref(&c.track_id).context("Missing track")?.locked,
        "Audio track is locked"
    );
    Ok(i)
}
fn unique(p: &Project) -> Result<()> {
    ensure!(p.beats.len() <= 8192, "Too many beats");
    let mut ids = BTreeSet::new();
    let mut times = BTreeSet::new();
    for b in &p.beats {
        ensure!(
            !b.id.trim().is_empty()
                && b.id.len() <= 128
                && b.label.len() <= 512
                && b.sample <= 86400 * RATE,
            "Invalid beat"
        );
        ensure!(
            ids.insert(&b.id) && times.insert(b.sample),
            "Duplicate beat ID or time"
        );
    }
    Ok(())
}

fn patch(p: &mut Project, ops: Vec<Edit>, reply: &mut Value) -> Result<BTreeSet<String>> {
    ensure!(
        (1..=256).contains(&ops.len()),
        "Invalid beat operation count"
    );
    unique(p)?;
    let mut pending = BTreeSet::new();
    let mut moves = vec![];
    for op in ops {
        match op {
            Edit::Put { beat } => {
                if let Ok(i) = find(p, &beat.id) {
                    ensure!(
                        !p.beats[i].locked || p.beats[i].sample == beat.sample,
                        "Beat locked"
                    );
                    p.beats[i] = beat;
                } else {
                    p.beats.push(beat);
                }
                unique(p)?;
            }
            Edit::Delete { id } => {
                let i = find(p, &id)?;
                ensure!(!p.beats[i].locked, "Beat locked");
                p.beats.remove(i);
            }
            Edit::Snap { id, clip_id } => {
                let b = &p.beats[find(p, &id)?];
                let i = audio(p, &clip_id)?;
                let c = &p.clips[i];
                let end = b.sample.saturating_add(sample(c.duration));
                ensure!(
                    !p.clips.iter().any(|k| k.track_id == c.track_id
                        && k.id != c.id
                        && sample(k.start) < end
                        && sample(k.end()) > b.sample),
                    "Audio clip would overlap"
                );
                p.clips[i].start = b.sample as f64 / RATE as f64;
                p.clips
                    .sort_by(|a, b| a.start.total_cmp(&b.start).then_with(|| a.id.cmp(&b.id)));
                reply["audioChanged"] = json!(true);
            }
            Edit::Shift {
                id,
                clip_id,
                sample: to,
            } => {
                let bi = find(p, &id)?;
                ensure!(!p.beats[bi].locked, "Beat locked");
                let from = p.beats[bi].sample;
                ensure!(to != from, "Beat is already aligned");
                let ci = audio(p, &clip_id)?;
                let c = &p.clips[ci];
                ensure!((c.speed - 1.).abs() < 1e-9, "Select normal-speed music");
                let at = sample(c.start);
                let start = sample(c.source_start);
                ensure!(
                    start < LIMIT && sample(c.duration) <= LIMIT,
                    "Only clips up to 300 seconds support local retiming"
                );
                let lo = p
                    .beats
                    .iter()
                    .map(|b| b.sample)
                    .filter(|&s| s < from)
                    .max()
                    .unwrap_or(at)
                    .max(at)
                    .max(from.saturating_sub(2 * RATE));
                let hi = p
                    .beats
                    .iter()
                    .map(|b| b.sample)
                    .filter(|&s| s > from)
                    .min()
                    .unwrap_or(sample(c.end()))
                    .min(sample(c.end()))
                    .min(from + 2 * RATE);
                Warp { lo, from, to, hi }.validate(sample(c.end()))?;
                let local = |n: usize| n - at + start;
                let w = Warp {
                    lo: local(lo),
                    from: local(from),
                    to: local(to),
                    hi: local(hi),
                };
                let aid = c.asset_id.clone().context("Missing audio ID")?;
                let mut r = p
                    .beat_edits
                    .iter()
                    .find(|r| r.asset_id == aid)
                    .cloned()
                    .unwrap_or_else(|| Render {
                        source_id: aid.clone(),
                        asset_id: aid.clone(),
                        moves: vec![],
                        source_hash: String::new(),
                        output_hash: String::new(),
                    });
                let src = p.asset(&r.source_id).context("Missing original audio")?;
                ensure!(
                    src.kind == MediaKind::Audio && src.has_audio && src.duration <= 300.001,
                    "Use a separate audio track up to 300 seconds"
                );
                w.validate(sample(src.duration))?;
                ensure!(
                    r.moves.len() < 128,
                    "Too many beat shifts on a single source"
                );
                r.moves.push(w);
                r.output_hash.clear();
                if !pending.contains(&aid)
                    || p.clips
                        .iter()
                        .filter(|c| c.asset_id.as_ref() == Some(&aid))
                        .count()
                        > 1
                {
                    let mut dst = src.clone();
                    dst.id = Uuid::new_v4().to_string();
                    dst.path.clear();
                    dst.notes = Some(NOTE.into());
                    dst.name = format!("{} · Beat", src.name);
                    dst.thumb_path = None;
                    r.asset_id = dst.id.clone();
                    pending.insert(dst.id.clone());
                    p.clips[ci].asset_id = Some(dst.id.clone());
                    p.assets.push(dst);
                }
                p.beat_edits.retain(|k| k.asset_id != r.asset_id);
                p.beat_edits.push(r);
                p.beats[bi].sample = to;
                moves.push(json!({"id":id,"from":from,"to":to,"lo":lo,"hi":hi}));
                reply["audioChanged"] = json!(true);
            }
        }
    }
    ensure!(pending.len() <= 8, "Too many audio renders");
    p.beats.sort_by_key(|b| b.sample);
    p.beat_edits.retain(|k| {
        p.clips
            .iter()
            .any(|c| c.asset_id.as_ref() == Some(&k.asset_id))
    });
    p.assets.retain(|a| {
        a.notes.as_deref() != Some(NOTE) || p.beat_edits.iter().any(|r| r.asset_id == a.id)
    });
    reply["moves"] = json!(moves);
    reply["beats"] = json!(p.beats);
    Ok(pending)
}

type Stereo = [f32; 2];

// Pitch-preserving overlap-add with linked stereo channels. The first and
// last grains are pinned, so an impulse at a knot stays sample-exact.
fn stretch(src: &[Stereo], dst: &mut [Stereo]) {
    let n = src.len();
    let m = dst.len();
    if n == m {
        dst.copy_from_slice(src);
        return;
    }
    let hop = 720.min(n.min(m) / 4);
    let width = hop * 2;
    dst[..width].copy_from_slice(&src[..width]);
    let count = (m - width).div_ceil(hop);
    let mut last = 0;
    for k in 1..=count {
        let i = k * (m - width) / count;
        let overlap = last + width - i;
        let ideal = k * (n - width) / count;
        let mut offset = ideal;
        if k < count {
            // Search a few milliseconds around the nominal alignment.
            let mut best = f32::NEG_INFINITY;
            let first = ideal.saturating_sub(180).max(hop);
            let end = (ideal + 180).min(n - width - hop);
            for candidate in (first..=end).step_by(3) {
                let mut dot = 0.;
                let mut power = 1e-12;
                for j in (0..overlap).step_by(9) {
                    let [a, b] = dst[i + j];
                    let [c, d] = src[candidate + j];
                    dot += a * c + b * d;
                    power += a * a + b * b + c * c + d * d;
                }
                let score = 2. * dot / power - 0.00012 * candidate.abs_diff(ideal) as f32;
                if score > best {
                    best = score;
                    offset = candidate;
                }
            }
        }
        for j in 0..overlap {
            let x = j as f32 / (overlap - 1) as f32;
            let t = x * x * (3. - 2. * x);
            for ch in 0..2 {
                dst[i + j][ch] += (src[offset + j][ch] - dst[i + j][ch]) * t;
            }
        }
        dst[i + overlap..i + width].copy_from_slice(&src[offset + overlap..offset + width]);
        last = i;
    }
}
fn retime(samples: &mut [Stereo], moves: &[Warp]) -> Result<()> {
    ensure!(
        (1..=128).contains(&moves.len()),
        "Invalid beat recipe length"
    );
    for w in moves {
        w.validate(samples.len())?;
        let old = samples[w.lo..w.hi].to_vec();
        // Pin up to 20 ms on both sides of each knot. Adjacent
        // locked downbeats and the exact transient remain untouched.
        let l = 960.min((w.from.min(w.to) - w.lo) / 4);
        let r = 960.min((w.hi - w.from.max(w.to)) / 4);
        stretch(&old[l..w.from - w.lo - l], &mut samples[w.lo + l..w.to - l]);
        samples[w.to - l..w.to + r].copy_from_slice(&old[w.from - w.lo - l..w.from - w.lo + r]);
        stretch(
            &old[w.from - w.lo + r..old.len() - r],
            &mut samples[w.to + r..w.hi - r],
        );
    }
    Ok(())
}
fn waveform(samples: &[Stereo]) -> Vec<f32> {
    samples
        .chunks(samples.len().div_ceil(1200).max(1))
        .map(|chunk| {
            chunk
                .iter()
                .map(|s| s[0].abs().max(s[1].abs()))
                .fold(0., f32::max)
        })
        .collect()
}
fn wav(samples: &[Stereo]) -> Vec<u8> {
    let len = (samples.len() * 6) as u32;
    let mut bytes = Vec::with_capacity(44 + len as usize);
    bytes.extend(b"RIFF");
    bytes.extend((len + 36).to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    bytes.extend(16u32.to_le_bytes());
    bytes.extend(1u16.to_le_bytes());
    bytes.extend(2u16.to_le_bytes());
    bytes.extend((RATE as u32).to_le_bytes());
    bytes.extend((6 * RATE as u32).to_le_bytes());
    bytes.extend(6u16.to_le_bytes());
    bytes.extend(24u16.to_le_bytes());
    bytes.extend(b"data");
    bytes.extend(len.to_le_bytes());
    for &s in samples.iter().flatten() {
        let v = (s * 8388608.).round().clamp(-8388608., 8388607.) as i32;
        bytes.extend_from_slice(&v.to_le_bytes()[..3]);
    }
    bytes
}
async fn render(
    ff: &str,
    r: &mut Render,
    asset: &mut MediaAsset,
    src: &MediaAsset,
) -> Result<Temp> {
    ensure!(
        src.kind == MediaKind::Audio && src.duration <= 300.001 && Path::new(&src.path).is_file(),
        "Beat source must be a local audio asset up to 300 seconds"
    );
    ensure!(
        asset.id != src.id
            && asset.kind == MediaKind::Audio
            && asset.notes.as_deref() == Some(NOTE),
        "Invalid beat asset"
    );
    let mut cmd = tokio::process::Command::new(ff);
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);
    let raw = cmd
        .kill_on_drop(true)
        .args([
            "-nostdin",
            "-loglevel",
            "error",
            "-protocol_whitelist",
            "file,pipe",
            "-i",
            &src.path,
            "-t",
            "300.01",
            "-vn",
            "-map",
            "0:a:0",
            "-ac",
            "2",
            "-ar",
            "48000",
            "-f",
            "f32le",
            "pipe:1",
        ])
        .output()
        .await?;
    ensure!(
        raw.status.success() && raw.stdout.len() % 8 == 0 && raw.stdout.len() / 8 <= LIMIT,
        "Invalid decoded audio or exceeds 300 s"
    );
    let seq = r.moves.clone();
    let (hash, n, preview, packed) = tokio::task::spawn_blocking(move || -> Result<_> {
        let hash = digest(&raw.stdout);
        let mut frames: Vec<Stereo> = raw
            .stdout
            .chunks_exact(8)
            .map(|x| {
                [
                    f32::from_le_bytes(x[..4].try_into().unwrap()),
                    f32::from_le_bytes(x[4..].try_into().unwrap()),
                ]
            })
            .collect();
        drop(raw);
        retime(&mut frames, &seq)?;
        Ok((hash, frames.len(), waveform(&frames), wav(&frames)))
    })
    .await??;
    ensure!(
        r.source_hash.is_empty() || r.source_hash == hash,
        "Beat source changed. Restore the original audio before reopening"
    );
    r.source_hash = hash;
    r.output_hash = digest(&packed);
    let temp = Temp(crate::ffmpeg::cache_dir().join(format!("beat-{}.wav", Uuid::new_v4())));
    tokio::fs::write(&temp.0, packed).await?;
    asset.path = temp.0.to_string_lossy().into_owned();
    asset.audio_sample_rate = RATE as u32;
    asset.codec = "pcm_s24le".into();
    asset.waveform = preview;
    asset.duration = n as f64 / RATE as f64;
    Ok(temp)
}
async fn bake(ff: &str, p: &mut Project, pending: Option<&BTreeSet<String>>) -> Result<Vec<Temp>> {
    let mut temp = vec![];
    for r in &mut p.beat_edits {
        if pending.is_some_and(|ids| !ids.contains(&r.asset_id)) {
            continue;
        }
        let original = p
            .assets
            .iter()
            .find(|a| a.id == r.source_id)
            .context("Missing beat source")?
            .clone();
        let asset = p
            .assets
            .iter_mut()
            .find(|a| a.id == r.asset_id)
            .context("Missing edited audio")?;
        if pending.is_none()
            && !r.output_hash.is_empty()
            && tokio::fs::metadata(&asset.path)
                .await
                .is_ok_and(|m| m.is_file() && m.len() <= 44 + 6 * LIMIT as u64)
        {
            if let Ok(bytes) = tokio::fs::read(&asset.path).await {
                if digest(&bytes) == r.output_hash {
                    continue;
                }
            }
        }
        temp.push(render(ff, r, asset, &original).await?);
    }
    Ok(temp)
}
pub async fn restore(ff: &str, p: &mut Project) -> Result<()> {
    for f in bake(ff, p, None).await? {
        f.keep();
    }
    Ok(())
}
pub async fn execute(state: &SharedState, args: &Value, human: bool) -> Result<Value> {
    let ticket = state.motion_jobs.generation();
    let req = args["request_id"]
        .as_str()
        .filter(|s| !s.is_empty() && s.len() <= 256)
        .context("Invalid request_id")?;
    let dry = args["dry_run"].as_bool().context("Invalid dry_run")?;
    let payload = format!("beat_patch:{args}");
    ensure!(payload.len() < 1_048_576, "Request too large");
    let (mut p, rev, ff) = {
        let st = state.store.lock().await;
        ensure!(args["project_id"] == st.project.id, "REV_CONFLICT");
        if let Some(v) = replay(&st, req, &payload)? {
            return Ok(v);
        }
        ensure!(
            args["expected_rev"].as_u64() == Some(st.project_rev),
            "REV_CONFLICT"
        );
        (
            st.project.clone(),
            st.project_rev,
            st.runtime.ffmpeg_path.clone(),
        )
    };
    let mut reply =
        json!({"ok":true,"dryRun":dry,"projectId":p.id,"projectRev":rev,"audioChanged":false});
    let pending = patch(
        &mut p,
        serde_json::from_value(args["ops"].clone())?,
        &mut reply,
    )?;
    let temp = if !dry && !pending.is_empty() {
        bake(&ff.context("FFmpeg not found")?, &mut p, Some(&pending)).await?
    } else {
        vec![]
    };
    {
        let meta = state.session_meta.lock().await;
        let mut st = state.store.lock().await;
        ensure!(human || meta.control_mode != "human", "HUMAN_CONTROL");
        if let Some(v) = replay(&st, req, &payload)? {
            return Ok(v);
        }
        ensure!(
            st.project.id == p.id && st.project_rev == rev,
            "REV_CONFLICT"
        );
        ensure!(ticket == state.motion_jobs.generation(), "STALE_JOB");
        if dry {
            return Ok(reply);
        }
        p.file_path = st.project.file_path.clone();
        st.push_undo();
        st.project = p;
        for f in temp {
            f.keep();
        }
        reply["projectRev"] = json!(st.project_rev);
        if st.scene_requests.len() >= 64 {
            st.scene_requests.pop_front();
        }
        st.scene_requests
            .push_back((req.into(), payload, reply.clone()));
    }
    state.emit_project_updated();
    Ok(reply)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independently_aligned_transients() -> Result<()> {
        let mut audio = vec![[0., 0.]; RATE * 74];
        for i in [678000, 714000, 720000, 768000] {
            audio[i] = [0.8, -0.8];
        }
        retime(
            &mut audio,
            &[
                Warp {
                    lo: 648000,
                    from: 678000,
                    to: 672000,
                    hi: 714000,
                },
                Warp {
                    lo: 672000,
                    from: 714000,
                    to: 708000,
                    hi: 720000,
                },
            ],
        )?;
        let peaks = audio
            .iter()
            .enumerate()
            .filter_map(|(i, v)| (v[0].abs() > 0.001).then_some(i))
            .collect::<Vec<_>>();
        assert_eq!(peaks, [672000, 708000, 720000, 768000]);
        assert_eq!(audio[672000], [0.8, -0.8]);
        assert_eq!(audio.len(), 3_552_000);
        Ok(())
    }
    #[test]
    fn locked_and_conflicting_markers() -> Result<()> {
        let mut p = Project::default();
        let mut reply = json!({});
        let beat = Beat {
            id: "beat".into(),
            sample: 12345,
            label: String::new(),
            strong: false,
            locked: true,
        };
        patch(&mut p, vec![Edit::Put { beat: beat.clone() }], &mut reply)?;
        assert!(patch(&mut p, vec![Edit::Delete { id: "beat".into() }], &mut reply).is_err());
        assert!(patch(
            &mut p,
            vec![Edit::Put {
                beat: Beat {
                    sample: 12346,
                    ..beat.clone()
                }
            }],
            &mut reply
        )
        .is_err());
        patch(
            &mut p,
            vec![Edit::Put {
                beat: Beat {
                    locked: false,
                    ..beat.clone()
                },
            }],
            &mut reply,
        )?;
        patch(&mut p, vec![Edit::Delete { id: beat.id }], &mut reply)?;
        assert!(p.beats.is_empty());
        Ok(())
    }
}
