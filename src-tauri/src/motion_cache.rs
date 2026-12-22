//! Private content-addressed video fragments. Readers hold the lease until muxing
//! completes, so pruning never invalidates an input of an active render. Neither
//! projects nor the preview player reference fragments directly.
use crate::{
    motion_jobs::Progress,
    motion_render::Temp,
    motion_scene::{frame_signature, Scene},
};
use anyhow::{ensure, Context, Result};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};
use tokio::io::AsyncReadExt;
use uuid::Uuid;

pub const CHUNK_FRAMES: u32 = 30;
// Bump when rasterization, color handling, or either encoder preset changes.
const PIPELINE: &str = "motion-v2/rgba8-srgb-straight/h264-v1";

pub fn enabled() -> bool {
    !matches!(
        std::env::var("CUTROOM_MOTION_CHUNKS").as_deref(),
        Ok("0" | "false" | "off")
    )
}

pub fn active(progress: &Progress) -> Result<()> {
    ensure!(!progress.cancelled(), "CANCELLED");
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub async fn fingerprint(path: &Path, progress: &Progress) -> Result<String> {
    let mut input = tokio::fs::File::open(path).await?;
    let mut h = Sha256::new();
    let mut buffer = vec![0; 256 * 1024];
    loop {
        active(progress)?;
        let n = input.read(&mut buffer).await?;
        if n == 0 {
            return Ok(hex(&h.finalize()));
        }
        h.update(&buffer[..n]);
    }
}

fn key(seed: &Sha256, s: &Scene, first: u32, end: u32) -> Result<String> {
    let mut hash = seed.clone();
    hash.update(first.to_le_bytes());
    hash.update(end.to_le_bytes());
    // Hash evaluated attributes, including interpolation from neighboring keys.
    // A change outside this block must not invalidate its frames.
    for f in first..end {
        let signature = serde_json::to_vec(&frame_signature(s, f)?)?;
        hash.update((signature.len() as u64).to_le_bytes());
        hash.update(signature);
    }
    Ok(hex(&hash.finalize()))
}

pub struct Block {
    pub first: u32,
    pub end: u32,
    pub key: String,
    pub hit: bool,
}

pub struct Cache {
    pub dir: PathBuf,
    _lease: File,
    seed: Sha256,
}

impl Cache {
    pub async fn open(
        ff: &str,
        project: &str,
        s: &Scene,
        plate: Option<&str>,
        lossless: bool,
        progress: &Progress,
    ) -> Result<Self> {
        let root = crate::ffmpeg::cache_dir().join("motion-chunks-v1");
        let ns = match progress.namespace() {
            "" => "default",
            name => name,
        };
        let domain = Sha256::digest(serde_json::to_vec(&(ns, project))?);
        let dir = root.join(hex(&domain[..12]));
        tokio::fs::create_dir_all(&dir)
            .await
            .context("CACHE_FULL: create")?;
        // Independent CutRoom processes can share a data root. A single OS lease
        // protects the index and all active fragments across those processes.
        let lease = File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(root.join("cache.lock"))
            .context("CACHE_LOCK")?;
        loop {
            active(progress)?;
            match lease.try_lock() {
                Ok(()) => break,
                Err(fs::TryLockError::WouldBlock) => {
                    tokio::time::sleep(Duration::from_millis(50)).await
                }
                Err(fs::TryLockError::Error(e)) => return Err(e).context("CACHE_LOCK"),
            }
        }
        let executable = fs::metadata(ff).ok().map(|m| (m.len(), m.modified().ok()));
        let mut seed = Sha256::new();
        seed.update(serde_json::to_vec(&(
            if (s.width, s.height) != (1920, 1080) && s.overlays.iter().any(|l| l.kind == "waves") {
                "motion-v3/ribbon-space/rgba8-srgb-straight/h264-v1"
            } else { PIPELINE },
            executable,
            s.width,
            s.height,
            &s.fps,
            &s.background,
            plate,
            if lossless {
                "libx264rgb/crf0"
            } else {
                "libx264/crf14"
            },
        ))?);
        Ok(Self {
            dir,
            _lease: lease,
            seed,
        })
    }

    async fn contains(&self, key: &str, progress: &Progress) -> Result<bool> {
        let index = self.dir.join(format!("{key}.json"));
        let movie = self.dir.join(format!("{key}.mp4"));
        let meta = index.symlink_metadata()?;
        if !meta.is_file() || meta.len() > 1024 {
            return Ok(false);
        }
        let record: serde_json::Value = serde_json::from_slice(&tokio::fs::read(&index).await?)?;
        let media = movie.symlink_metadata()?;
        if !media.is_file()
            || media.len() == 0
            || record["key"] != key
            || record["bytes"] != media.len()
        {
            return Ok(false);
        }
        if record["sha256"] != fingerprint(&movie, progress).await? {
            return Ok(false);
        }
        if let Ok(file) = File::options().write(true).open(&index) {
            let _ = file.set_modified(SystemTime::now());
        }
        Ok(true)
    }

    pub async fn plan(&self, s: &Scene, progress: &Progress) -> Result<Vec<Block>> {
        let mut blocks = Vec::new();
        for first in (0..s.duration_frames).step_by(CHUNK_FRAMES as usize) {
            active(progress)?;
            let end = (first + CHUNK_FRAMES).min(s.duration_frames);
            let key = key(&self.seed, s, first, end)?;
            // Invalid/missing metadata or media is a cache miss, not a failed job.
            let hit = self.contains(&key, progress).await.unwrap_or(false);
            active(progress)?;
            blocks.push(Block {
                first,
                end,
                key,
                hit,
            });
        }
        Ok(blocks)
    }

    pub fn temp(&self, suffix: &str) -> Temp {
        Temp(
            self.dir
                .join(format!("tmp-{}.{suffix}", Uuid::new_v4().simple())),
        )
    }

    pub async fn publish(&self, block: &Block, movie: Temp, progress: &Progress) -> Result<()> {
        let key = &block.key;
        let bytes = movie.0.metadata()?.len();
        ensure!(bytes > 0, "ENCODE_FAILED: empty block");
        let sha = fingerprint(&movie.0, progress).await?;
        let record = json!({"key":key,"bytes":bytes,"sha256":sha,"frames":[block.first,block.end]});
        let index = self.temp("json");
        tokio::fs::write(&index.0, serde_json::to_vec(&record)?)
            .await
            .context("CACHE_FULL: index")?;
        active(progress)?;
        // Publish the index last. Interrupted publishes leave either a valid
        // old pair or a cache miss, never a trusted partially-written block.
        fs::rename(&movie.0, self.dir.join(format!("{key}.mp4")))
            .context("CACHE_PUBLISH: video")?;
        fs::rename(&index.0, self.dir.join(format!("{key}.json")))
            .context("CACHE_PUBLISH: index")?;
        Ok(())
    }
}

impl Drop for Cache {
    fn drop(&mut self) {
        let mb = std::env::var("CUTROOM_MOTION_CACHE_MB")
            .ok()
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(1024);
        if let Some(root) = self.dir.parent() {
            prune(root, mb.saturating_mul(1024 * 1024));
        }
    }
}

fn hex_name(s: &str, len: usize) -> bool {
    s.len() == len && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn prune(root: &Path, budget: u64) {
    // Only private, generated names under the cache root. Never follow a
    // directory link or touch the full-length files bound to timeline clips.
    let mut entries = vec![];
    let mut total = 0u64;
    let Ok(dirs) = fs::read_dir(root) else { return };
    for dir in dirs.flatten() {
        if !dir.file_type().is_ok_and(|t| t.is_dir())
            || !hex_name(&dir.file_name().to_string_lossy(), 24)
        {
            continue;
        }
        let Ok(files) = fs::read_dir(dir.path()) else {
            continue;
        };
        for file in files.flatten() {
            let media = file.path();
            if !file.file_type().is_ok_and(|t| t.is_file())
                || media.extension().and_then(|x| x.to_str()) != Some("mp4")
                || !media
                    .file_stem()
                    .and_then(|x| x.to_str())
                    .is_some_and(|n| hex_name(n, 64))
            {
                continue;
            }
            let Ok(metadata) = file.metadata() else {
                continue;
            };
            let index = media.with_extension("json");
            let age = index
                .symlink_metadata()
                .ok()
                .and_then(|m| m.modified().ok())
                .unwrap_or(SystemTime::UNIX_EPOCH);
            total = total.saturating_add(metadata.len());
            entries.push((age, metadata.len(), media, index));
        }
    }
    entries.sort_unstable_by_key(|r| r.0);
    for (_, size, media, index) in entries {
        if total <= budget {
            break;
        }
        if fs::remove_file(media).is_ok() {
            let _ = fs::remove_file(index);
            total -= size;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_reuse_only_unchanged_chunks() -> Result<()> {
        let s = crate::motion_scene::template();
        let mut modified = s.clone();
        modified.layers[0].keys[3].x = 1300.0;
        let seed = Sha256::new();
        for i in 0..4 {
            let range = (i * CHUNK_FRAMES, (i + 1) * CHUNK_FRAMES);
            let original = key(&seed, &s, range.0, range.1)?;
            let changed = key(&seed, &modified, range.0, range.1)?;
            assert_eq!(original == changed, i == 0);
        }
        Ok(())
    }

    #[tokio::test]
    async fn integrity_and_lru() -> Result<()> {
        // Use a private test directory, never the user's application cache.
        let root = std::env::temp_dir().join(format!("cutroom-cache-test-{}", Uuid::new_v4()));
        let dir = root.join("f".repeat(24));
        fs::create_dir_all(&dir)?;
        let lock = root.join("lease");
        let cache = Cache {
            dir: dir.clone(),
            _lease: File::create(&lock)?,
            seed: Sha256::new(),
        };
        let progress = Progress::default();
        let plan = cache
            .plan(&crate::motion_scene::template(), &progress)
            .await?;
        let paths = |i: usize| dir.join(format!("{}.mp4", plan[i].key));
        for b in &plan[..2] {
            let temp = cache.temp("mp4");
            fs::write(&temp.0, b"test")?;
            cache.publish(b, temp, &progress).await?;
            assert!(cache.contains(&b.key, &progress).await?);
        }
        fs::write(paths(0), b"fail")?;
        assert!(!cache.contains(&plan[0].key, &progress).await?);
        File::options()
            .write(true)
            .open(paths(0).with_extension("json"))?
            .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_600_000_000))?;
        prune(&root, 4);
        assert!(!paths(0).exists() && paths(1).exists());
        prune(&root, 0);
        assert!(!paths(1).exists());
        drop(cache);
        fs::remove_file(lock)?;
        fs::remove_dir(dir)?;
        fs::remove_dir(root)?;
        Ok(())
    }
}
