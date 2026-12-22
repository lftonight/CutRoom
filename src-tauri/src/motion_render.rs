//! Stream one frame at a time. Preview and lossless export have disjoint caches.
use crate::model::{MediaAsset, MediaKind, Project};
use crate::motion_cache::{self as cache, active, Cache};
use crate::motion_jobs::Progress;
use crate::motion_scene::{self as scene, Scene};
use anyhow::{ensure, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use std::{
    path::{Path, PathBuf},
    process::Stdio,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::{Child, Command},
};
use uuid::Uuid;

fn command(ff: &str) -> Command {
    let mut c = Command::new(ff);
    #[cfg(windows)]
    c.creation_flags(0x08000000);
    c.args(["-nostdin", "-hide_banner", "-loglevel", "error"])
        .kill_on_drop(true)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    c
}
pub struct Temp(pub PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        if !self.0.as_os_str().is_empty() {
            let _ = std::fs::remove_file(&self.0);
        }
    }
}
impl Temp {
    pub fn keep(mut self) -> String {
        std::mem::take(&mut self.0).to_string_lossy().into_owned()
    }
}
fn background<'a>(p: &'a Project, s: &Scene) -> Result<Option<&'a MediaAsset>> {
    let Some(ref id) = s.background_asset_id else {
        return Ok(None);
    };
    let a = p.asset(id).context("MISSING_ASSET: background")?;
    ensure!(
        a.kind == MediaKind::Video && Path::new(&a.path).is_file(),
        "MISSING_ASSET: background video"
    );
    ensure!(
        (a.fps - p.fps).abs() < 0.001
            && a.width > 0
            && a.height > 0
            && a.duration * p.fps + 0.1 >= s.duration_frames as f64,
        "Background must match frame rate and duration"
    );
    Ok(Some(a))
}
pub fn check(p: &Project, s: &Scene) -> Result<()> {
    scene::validate(s)?;
    ensure!(
        s.width == p.width
            && s.height == p.height
            && s.width % 2 == 0
            && s.height % 2 == 0
            && (s.fps.num as f64 / s.fps.den as f64 - p.fps).abs() < 0.00001,
        "Scene must match project size and frame rate"
    );
    ensure!(
        (s.duration_frames as f64 / p.fps) >= 0.05,
        "Scene too short"
    );
    background(p, s)?;
    crate::motion_graphics::prepare(p, s)?;
    Ok(())
}
fn decoder(ff: &str, p: &Project, s: &Scene, first: u32, end: u32) -> Result<Option<Child>> {
    let Some(a) = background(p, s)? else {
        return Ok(None);
    };
    let mut c = command(ff);
    c.args(["-protocol_whitelist", "file,pipe", "-i"])
        .arg(&a.path)
        .args(["-map", "0:v:0", "-an"]);
    let mut filters = format!("trim=start_frame={first}:end_frame={end}");
    if (a.width, a.height) != (s.width, s.height) {
        filters.push_str(&format!(
            ",scale={}:{}:force_original_aspect_ratio=increase,crop={}:{},setsar=1",
            s.width, s.height, s.width, s.height
        ));
    }
    c.args(["-vf", &filters]);
    c.args([
        "-frames:v",
        &(end - first).to_string(),
        "-fps_mode",
        "passthrough",
        "-f",
        "rawvideo",
        "-pix_fmt",
        "rgba",
        "pipe:1",
    ]);
    Ok(Some(c.stdout(Stdio::piped()).spawn()?))
}
fn raw(ff: &str, s: &Scene) -> Command {
    let mut c = command(ff);
    c.args([
        "-f",
        "rawvideo",
        "-pixel_format",
        "rgba",
        "-video_size",
        &format!("{}x{}", s.width, s.height),
        "-framerate",
        &format!("{}/{}", s.fps.num, s.fps.den),
        "-i",
        "pipe:0",
        "-an",
    ])
    .stdin(Stdio::piped());
    c
}
async fn read(d: &mut Option<Child>, rgba: &mut [u8]) -> Result<()> {
    if let Some(child) = d {
        child
            .stdout
            .as_mut()
            .context("Missing decoder output")?
            .read_exact(rgba)
            .await
            .context("Background decode failed or short video")?;
    }
    Ok(())
}
async fn finish(d: &mut Option<Child>) -> Result<()> {
    if let Some(child) = d {
        ensure!(child.wait().await?.success(), "Background decode failed");
    }
    Ok(())
}
pub async fn png(ff: &str, p: &Project, s: &Scene, f: u32) -> Result<String> {
    check(p, s)?;
    ensure!(f < s.duration_frames, "FRAME_OUT_OF_RANGE");
    let mut buf = vec![0; (s.width * s.height * 4) as usize];
    let mut d = decoder(ff, p, s, f, f + 1)?;
    read(&mut d, &mut buf).await?;
    finish(&mut d).await?;
    scene::draw(s, f, &mut buf)?;
    let mut c = raw(ff, s)
        .args([
            "-frames:v",
            "1",
            "-vf",
            "scale=640:-2",
            "-c:v",
            "png",
            "-f",
            "image2pipe",
            "pipe:1",
        ])
        .stdout(Stdio::piped())
        .spawn()?;
    c.stdin
        .take()
        .context("PNG encoder")?
        .write_all(&buf)
        .await?;
    let o = c.wait_with_output().await?;
    ensure!(
        o.status.success() && !o.stdout.is_empty(),
        "PNG encode failed"
    );
    Ok(STANDARD.encode(o.stdout))
}

// A single permit bounds concurrent ffmpeg workers even when an export, user
// edit and background render race. Queued identical plans reuse completed blocks.
static RENDERER: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

async fn cancellable<T>(
    f: impl std::future::Future<Output = Result<T>>,
    progress: &Progress,
) -> Result<T> {
    tokio::pin!(f);
    loop {
        active(progress)?;
        tokio::select! {
            result = &mut f => return result,
            _ = tokio::time::sleep(std::time::Duration::from_millis(50)) => {}
        }
    }
}

async fn encode(
    ff: &str,
    s: &Scene,
    frames: std::ops::Range<u32>,
    lossless: bool,
    d: &mut Option<Child>,
    output: &Path,
    progress: &Progress,
) -> Result<()> {
    active(progress)?;
    let mut enc = raw(ff, s);
    if lossless {
        enc.args([
            "-c:v",
            "libx264rgb",
            "-preset",
            "ultrafast",
            "-crf",
            "0",
            "-pix_fmt",
            "rgb24",
        ]);
    } else {
        enc.args([
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-crf",
            "14",
            "-pix_fmt",
            "yuv420p",
            "-movflags",
            "+faststart",
            "-g",
            "15",
        ]);
    }
    // All fragments start with a keyframe. No reordering across fragment
    // boundaries, including a final fragment containing only a single frame.
    let mut e = enc
        .args(["-threads", "3", "-bf", "0", "-n"])
        .arg(output)
        .spawn()?;
    let result = cancellable(
        async {
            let mut sink = e.stdin.take().context("Encoder unavailable")?;
            let mut buf = vec![0; (s.width * s.height * 4) as usize];
            for f in frames {
                active(progress)?;
                read(d, &mut buf).await?;
                scene::draw(s, f, &mut buf)?;
                sink.write_all(&buf)
                    .await
                    .context("ENCODE_FAILED: motion frames")?;
            }
            drop(sink);
            ensure!(e.wait().await?.success(), "ENCODE_FAILED: scene");
            Ok(())
        },
        progress,
    )
    .await;
    if result.is_err() {
        let _ = e.kill().await;
    }
    result
}

async fn join(
    ff: &str,
    s: &Scene,
    cache: &Cache,
    chunks: &[cache::Block],
    output: &Path,
    progress: &Progress,
) -> Result<()> {
    // All paths are generated hex basenames, without project-provided text.
    let list = cache.temp("ffconcat");
    let mut body = String::from("ffconcat version 1.0\n");
    for b in chunks {
        let seconds = (b.end - b.first) as f64 * s.fps.den as f64 / s.fps.num as f64;
        body.push_str(&format!("file {}.mp4\nduration {seconds:.9}\n", b.key));
    }
    tokio::fs::write(&list.0, body)
        .await
        .context("CACHE_FULL: concat index")?;
    active(progress)?;
    let mut mux = command(ff)
        .args([
            "-protocol_whitelist",
            "file",
            "-f",
            "concat",
            "-safe",
            "1",
            "-i",
        ])
        .arg(&list.0)
        .args([
            "-map",
            "0:v:0",
            "-an",
            "-c:v",
            "copy",
            "-movflags",
            "+faststart",
            "-n",
        ])
        .arg(output)
        .spawn()?;
    let result = cancellable(
        async {
            ensure!(
                mux.wait().await?.success(),
                "ENCODE_FAILED: concatenate motion blocks"
            );
            Ok(())
        },
        progress,
    )
    .await;
    if result.is_err() {
        let _ = mux.kill().await;
    }
    result
}

pub async fn render_tracked(
    ff: &str,
    p: &Project,
    s: &Scene,
    lossless: bool,
    progress: &Progress,
) -> Result<Temp> {
    let _permit = cancellable(async { Ok(RENDERER.lock().await) }, progress).await?;
    check(p, s)?;
    let file = Temp(crate::ffmpeg::cache_dir().join(format!("motion-{}.mp4", Uuid::new_v4())));
    if !cache::enabled() {
        let mut d = decoder(ff, p, s, 0, s.duration_frames)?;
        let result = encode(
            ff,
            s,
            0..s.duration_frames,
            lossless,
            &mut d,
            &file.0,
            progress,
        )
        .await;
        if result.is_err() {
            if let Some(child) = &mut d {
                let _ = child.kill().await;
            }
        }
        result?;
        finish(&mut d).await?;
        active(progress)?;
        progress.block(0, s.duration_frames, false);
        return Ok(file);
    }
    let plate = match background(p, s)? {
        Some(a) => Some(cache::fingerprint(Path::new(&a.path), progress).await?),
        None => None,
    };
    let store = Cache::open(ff, &p.id, s, plate.as_deref(), lossless, progress).await?;
    let chunks = store.plan(s, progress).await?;
    let mut i = 0;
    while i < chunks.len() {
        active(progress)?;
        let b = &chunks[i];
        if b.hit {
            progress.block(b.first, b.end, true);
            i += 1;
            continue;
        }
        // One background decoder per contiguous dirty run, not one per block.
        let mut j = i + 1;
        while j < chunks.len() && !chunks[j].hit {
            j += 1;
        }
        let mut d = decoder(ff, p, s, b.first, chunks[j - 1].end)?;
        let result: Result<()> = async {
            for part in &chunks[i..j] {
                let tmp = store.temp("mp4");
                encode(
                    ff,
                    s,
                    part.first..part.end,
                    lossless,
                    &mut d,
                    &tmp.0,
                    progress,
                )
                .await?;
                store.publish(part, tmp, progress).await?;
                progress.block(part.first, part.end, false);
            }
            finish(&mut d).await
        }
        .await;
        if let Err(e) = result {
            if let Some(child) = &mut d {
                let _ = child.kill().await;
            }
            return Err(e);
        }
        i = j;
    }
    join(ff, s, &store, &chunks, &file.0, progress).await?;
    active(progress)?;
    Ok(file)
}

pub async fn render(ff: &str, p: &Project, s: &Scene, lossless: bool) -> Result<Temp> {
    render_tracked(ff, p, s, lossless, &Progress::default()).await
}
pub fn bind(p: &mut Project, scene: &Scene, path: String) -> Result<()> {
    let asset = MediaAsset {
        id: Uuid::new_v4().to_string(),
        name: format!("Motion · {}", scene.layers[0].id),
        path,
        kind: MediaKind::Video,
        duration: scene.duration_frames as f64 / p.fps,
        width: scene.width,
        height: scene.height,
        fps: p.fps,
        has_audio: false,
        audio_sample_rate: 0,
        codec: "h264".into(),
        notes: Some("CutRoom motion proxy".into()),
        thumb_path: None,
        waveform: vec![],
    };
    let mut obsolete = Vec::new();
    for c in p
        .clips
        .iter_mut()
        .filter(|c| c.scene_id.as_deref() == Some(scene.id.as_str()))
    {
        if let Some(id) = c.asset_id.replace(asset.id.clone()) {
            obsolete.push(id);
        }
    }
    p.assets.retain(|a| {
        !obsolete.contains(&a.id)
            || a.notes.as_deref() != Some("CutRoom motion proxy")
            || p.motion_scenes
                .as_ref()
                .and_then(|t| t["scenes"].as_array())
                .is_some_and(|rows| rows.iter().any(|r| r["backgroundAssetId"] == a.id))
            || p.clips.iter().any(|c| c.asset_id.as_ref() == Some(&a.id))
    });
    p.assets.push(asset);
    Ok(())
}
pub async fn materialize(ff: &str, project: &mut Project, export: bool) -> Result<Vec<Temp>> {
    let mut files = vec![];
    let mut ids = std::collections::BTreeSet::new();
    for c in &project.clips {
        if let Some(ref id) = c.scene_id {
            if export
                || !c
                    .asset_id
                    .as_ref()
                    .and_then(|a| project.asset(a))
                    .is_some_and(|a| Path::new(&a.path).is_file())
            {
                ids.insert(id.clone());
            }
        }
    }
    for id in ids {
        let s = match scene::get_scene(project, &id) {
            Ok(s) => s,
            Err(_) if !export => continue,
            Err(e) => return Err(e),
        };
        for c in project
            .clips
            .iter()
            .filter(|c| c.scene_id.as_ref() == Some(&id))
        {
            ensure!(
                (c.speed - 1.).abs() < 1e-6
                    && c.source_start >= 0.
                    && (c.source_start + c.duration) * project.fps
                        <= s.duration_frames as f64 + 0.001,
                "Unsupported scene speed or trim"
            );
        }
        let file = render(ff, project, &s, export).await?;
        bind(project, &s, file.0.to_string_lossy().into_owned())?;
        if export {
            files.push(file);
        } else {
            file.keep();
        }
    }
    Ok(files)
}
