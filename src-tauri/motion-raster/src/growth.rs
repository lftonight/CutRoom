//! Layer-local arrival fields. Alpha and color stay in the original PNG.
//! Only the PNG digest and source-space seeds affect the path calculation.
use super::{smooth, Sprite};
use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, VecDeque},
    sync::{Arc, Mutex},
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Growth {
    pub frames: u32,
    #[serde(default = "default_feather")]
    pub feather: f64,
    #[serde(default)]
    pub seeds: Vec<[u32; 2]>,
    // A guide, not a seed. Each unseeded island starts at its closest pixel.
    pub origin: Option<[i32; 2]>,
}
fn default_feather() -> f64 {
    0.025
}

#[derive(PartialEq, Eq)]
struct MapKey {
    hash: String,
    seeds: Vec<[u32; 2]>,
    origin: Option<[i32; 2]>,
}
type Field = Arc<Vec<u16>>;
static MAPS: Mutex<VecDeque<(MapKey, Field)>> = Mutex::new(VecDeque::new());
const LAST: u16 = u16::MAX - 1;
const LIMIT: usize = 128 * 1024 * 1024;
const ORTHO: u64 = 1_000_000_000;
const DIAG: u64 = 1_414_213_562;
const UNSEEN: u64 = u64::MAX;
const QUEUED: u64 = UNSEEN - 1;

pub(super) struct Reveal {
    field: Field,
    progress: f64,
    feather: f64,
}
impl Reveal {
    #[inline]
    pub(super) fn coverage(&self, pixel: usize) -> f64 {
        let d = self.field[pixel] as f64;
        if self.feather == 0. {
            return if d <= self.progress.round() { 1. } else { 0. };
        }
        smooth(0.5 + (self.progress - d) / (2. * self.feather))
    }
}

impl Growth {
    pub(super) fn validate(&self) -> Result<()> {
        ensure!(
            (2..=18000).contains(&self.frames),
            "growth.frames must be 2–18000"
        );
        ensure!(
            (0.0..=1.0).contains(&self.feather),
            "growth.feather must be 0–1"
        );
        ensure!(
            self.seeds.len() <= 4096 && self.seeds.iter().flatten().all(|&v| v < 8192),
            "Bad growth seeds"
        );
        ensure!(
            self.origin
                .iter()
                .flatten()
                .all(|&v| v.unsigned_abs() <= 65536),
            "Bad growth origin"
        );
        Ok(())
    }

    pub(super) fn reveal(&self, hash: &str, img: &Sprite, t: u32) -> Result<Reveal> {
        Ok(Reveal {
            field: self.map(hash, img)?,
            progress: t as f64 * LAST as f64 / (self.frames - 1) as f64,
            feather: self.feather * LAST as f64,
        })
    }
    pub(super) fn map(&self, hash: &str, img: &Sprite) -> Result<Field> {
        self.validate()?;
        let key = MapKey {
            hash: hash.into(),
            seeds: self.seeds.clone(),
            origin: self.origin,
        };
        {
            let mut cache = MAPS.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(index) = cache.iter().position(|v| v.0 == key) {
                let entry = cache.remove(index).unwrap();
                let data = entry.1.clone();
                cache.push_front(entry);
                return Ok(data);
            }
        }
        // Do not hold the cache mutex while finding distances.
        let field = Arc::new(build(img, &key)?);
        let mut cache = MAPS.lock().unwrap_or_else(|e| e.into_inner());
        cache.retain(|v| v.0 != key);
        cache.push_front((key, field.clone()));
        while cache.len() > 128 || cache.iter().map(|v| v.1.len() * 2).sum::<usize>() > LIMIT {
            cache.pop_back();
        }
        Ok(field)
    }
}

fn sq_dist(i: usize, w: usize, x: i32, y: i32) -> i64 {
    (x as i64 - (i % w) as i64).pow(2) + (y as i64 - (i / w) as i64).pow(2)
}

#[inline]
fn neighbors(i: usize, w: usize, h: usize, mut visit: impl FnMut(usize, u64)) {
    let (x, y) = (i % w, i / w);
    for yy in y.saturating_sub(1)..=(y + 1).min(h - 1) {
        for xx in x.saturating_sub(1)..=(x + 1).min(w - 1) {
            if xx != x || yy != y {
                visit(yy * w + xx, if xx != x && yy != y { DIAG } else { ORTHO });
            }
        }
    }
}

fn build(img: &Sprite, key: &MapKey) -> Result<Vec<u16>> {
    let (w, h) = (img.w, img.h);
    let active = |p: usize| img.rgba[p * 4 + 3] != 0;
    let mut arrival = vec![0u16; w * h];
    for &[x, y] in &key.seeds {
        if x as usize >= w || y as usize >= h || !active(y as usize * w + x as usize) {
            let p = (0..w * h)
                .filter(|&i| active(i))
                .min_by_key(|&i| sq_dist(i, w, x as i32, y as i32))
                .context("GROWTH_EMPTY: blank layer")?;
            bail!(
                "GROWTH_SEED_OFF_MASK: [{x},{y}]; nearest [{},{}]",
                p % w,
                p / w
            );
        }
        arrival[y as usize * w + x as usize] = u16::MAX;
    }
    let mut distance = vec![UNSEEN; w * h];
    let mut component: Vec<u32> = Vec::new();
    let mut queue: BinaryHeap<Reverse<(u64, u32)>> = BinaryHeap::new();
    let mut implicit = 0;
    let mut singletons = 0;
    let mut found = false;
    for root in 0..w * h {
        if !active(root) || distance[root] != UNSEEN {
            continue;
        }
        found = true;
        component.clear();
        component.push(root as u32);
        distance[root] = QUEUED;
        let mut fallback = (i64::MAX, root);
        let mut pos = 0;
        while pos < component.len() {
            let i = component[pos] as usize;
            pos += 1;
            if arrival[i] == u16::MAX {
                distance[i] = 0;
                queue.push(Reverse((0, i as u32)));
            }
            if let Some([x, y]) = key.origin {
                fallback = fallback.min((sq_dist(i, w, x, y), i));
            }
            neighbors(i, w, h, |j, _| {
                if distance[j] == UNSEEN && active(j) {
                    distance[j] = QUEUED;
                    component.push(j as u32);
                }
            });
        }
        if queue.is_empty() {
            implicit += 1;
            distance[fallback.1] = 0;
            queue.push(Reverse((0, fallback.1 as u32)));
        }

        // Dijkstra on only the current component. The 16M-pixel image limit
        // bounds even the longest possible path far below u64::MAX.
        let mut max = 0;
        while let Some(Reverse((d, i))) = queue.pop() {
            if d != distance[i as usize] {
                continue;
            }
            max = d;
            neighbors(i as usize, w, h, |j, cost| {
                let next = d + cost;
                if distance[j] != UNSEEN && next < distance[j] {
                    distance[j] = next;
                    queue.push(Reverse((next, j as u32)));
                }
            });
        }
        if max == 0 {
            singletons += 1;
        }
        for &index in &component {
            let i = index as usize;
            arrival[i] = (distance[i] as f64 * LAST as f64 / max.max(1) as f64).round() as u16;
        }
    }
    ensure!(found, "GROWTH_EMPTY: blank layer");
    if (implicit > 0 && key.origin.is_none()) || singletons > 0 {
        eprintln!("GROWTH_DEFAULTS: {implicit} unseeded components use origin or first pixel, {singletons} zero-length components appear on first positive frame");
    }
    Ok(arrival)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sprite(rows: &[&str]) -> Sprite {
        let w = rows[0].len();
        let h = rows.len();
        let rgba = rows
            .iter()
            .flat_map(|row| {
                row.bytes().flat_map(|p| {
                    [
                        255,
                        0,
                        0,
                        match p {
                            b'.' => 0,
                            b'+' => 128,
                            _ => 255,
                        },
                    ]
                })
            })
            .collect();
        Sprite { w, h, rgba }
    }
    fn config() -> Growth {
        Growth {
            frames: 5,
            feather: 0.,
            seeds: vec![],
            origin: None,
        }
    }

    #[test]
    fn dijkstra_stays_on_branches_and_uses_diagonal_costs() -> Result<()> {
        let img = sprite(&["#.#...#", "#.#...#", "###...."]);
        let g = config();
        let field = g.map("branch", &img)?;
        // The shortcut across transparent (1,0) is forbidden. Use the lower bend.
        assert_eq!(field[0], 0);
        assert_eq!(field[2], LAST);
        assert_eq!(field[15], LAST / 2);
        assert!(
            (field[7] as f64 / LAST as f64 - 1. / (2. + 2. * std::f64::consts::SQRT_2)).abs()
                < 0.00001
        );
        assert_eq!((field[6], field[13]), (0, LAST));
        Ok(())
    }
    #[test]
    fn seeds_and_guide_are_independent_of_retiming() -> Result<()> {
        let img = sprite(&["#####.###.#"]);
        let mut g = config();
        g.seeds = vec![[0, 0], [4, 0]];
        g.origin = Some([8, 1]);
        let field = g.map("multisource", &img)?;
        assert_eq!(&field[..5], &[0, LAST / 2, LAST, LAST / 2, 0]);
        assert_eq!(&field[6..9], &[LAST, LAST / 2, 0]);
        assert_eq!(field[10], 0);
        assert_eq!(g.reveal("multisource", &img, 2)?.coverage(1), 1.);
        g.frames = 21;
        g.feather = 0.1;
        assert!(Arc::ptr_eq(&field, &g.map("multisource", &img)?));
        assert_eq!(g.reveal("multisource", &img, 10)?.coverage(1), 0.5);
        g.seeds.clear();
        assert_ne!(field, g.map("multisource", &img)?);
        Ok(())
    }
    #[test]
    fn seed_in_space_is_rejected_with_a_preview_coordinate() {
        let img = sprite(&[".#."]);
        let mut g = config();
        g.seeds = vec![[2, 0]];
        let err = g.map("snap", &img).unwrap_err().to_string();
        assert!(err.contains("nearest [1,0]"), "{err}");
        assert!(g.map("blank", &sprite(&["..."])).is_err());
        g.frames = 1;
        assert!(g.validate().is_err());
    }
    #[test]
    fn preserve_alpha_and_hold_after_last_reveal_frame() -> Result<()> {
        let img = sprite(&["+#.##"]);
        let hash = "f".repeat(64);
        crate::SPRITES
            .lock()
            .unwrap()
            .push_front((hash.clone(), Arc::new(img)));
        let layer = crate::Overlay {
            id: "branch".into(),
            kind: "image".into(),
            start: 2,
            end: 10,
            visible: true,
            style: String::new(),
            text: String::new(),
            color: "#ffffff".into(),
            color2: "#ff0000".into(),
            size: 30.,
            max_width: 100.,
            amplitude: 0.,
            glow: 0.,
            follow: String::new(),
            opacity: 1.,
            fade_in: 0,
            fade_out: 0,
            x: 2.5,
            y: 0.5,
            scale: 1.,
            to_scale: None,
            to_x: None,
            to_y: None,
            width: 0.,
            height: 0.,
            radius: 0.,
            asset_id: "file".into(),
            hash,
            path: vec![],
            mask: None,
            growth: Some(config()),
            type_frames: 0,
            clock_offset: 0,
        };
        let render = |f: u32| -> Result<Vec<u8>> {
            let mut b = [0u8; 20];
            crate::draw(&mut b, 5, 1, f, 30., &layer, (0., 0.))?;
            Ok(b.chunks_exact(4).map(|p| p[0]).collect())
        };
        assert_eq!(render(2)?, vec![0; 5]);
        assert_eq!(render(4)?, vec![128, 0, 0, 255, 0]);
        assert_eq!(render(6)?, vec![128, 255, 0, 255, 255]);
        assert_eq!(render(9)?, render(6)?);
        Ok(())
    }
}
