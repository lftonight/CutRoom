//! V1 full-frame motion source. Random-access evaluation is shared by preview and export.
use crate::model::Project;
use anyhow::{anyhow, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashSet;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Scene {
    pub schema_version: u32,
    pub id: String,
    pub width: u32,
    pub height: u32,
    pub fps: Fps,
    pub duration_frames: u32,
    pub background: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_asset_id: Option<String>,
    pub layers: Vec<RingLayer>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub overlays: Vec<crate::motion_graphics::Overlay>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fps {
    pub num: u32,
    pub den: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RingLayer {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub keys: Vec<Key>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Ease {
    Hold,
    Linear,
    Smoothstep,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Key {
    pub id: String,
    pub frame: u32,
    pub x: f64,
    pub y: f64,
    pub rx: f64,
    pub ry: f64,
    pub hole: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hole_y: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glow: Option<f64>,
    pub rgb: [u8; 3],
    pub ease: Ease,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shape {
    pub x: f64,
    pub y: f64,
    pub rx: f64,
    pub ry: f64,
    pub hole: f64,
    pub hole_y: f64,
    pub glow: f64,
    pub rgb: [u8; 3],
}

pub fn template() -> Scene {
    serde_json::from_str(include_str!("../../docs/motion/pulse.scene.json"))
        .expect("embedded motion template")
}

fn valid_id(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= 256 && !s.chars().any(char::is_control)
}

fn color(s: &str) -> Result<[u8; 4]> {
    ensure!(
        s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit()),
        "INVALID_BACKGROUND: expected #RRGGBB"
    );
    let [_, r, g, b] = u32::from_str_radix(&s[1..], 16)?.to_be_bytes();
    Ok([r, g, b, 255])
}

fn validate_geometry(k: &Key) -> Result<()> {
    ensure!(
        k.x.abs() <= 65536.0
            && k.y.abs() <= 65536.0
            && k.rx > 0.0
            && k.rx <= 65536.0
            && k.ry > 0.0
            && k.ry <= 65536.0
            && (0.0..1.0).contains(&k.hole)
            && (0.0..1.0).contains(&k.hole_y.unwrap_or(k.hole))
            && (0.0..=1.0).contains(&k.glow.unwrap_or(0.0)),
        "INVALID_KEY: geometry at frame {}",
        k.frame
    );
    Ok(())
}

pub fn validate(scene: &Scene) -> Result<()> {
    ensure!(scene.schema_version == 1, "UNSUPPORTED_VERSION: scene");
    ensure!(valid_id(&scene.id), "INVALID_SCENE_ID");
    if let Some(id) = &scene.background_asset_id {
        ensure!(valid_id(id), "INVALID_BACKGROUND_ASSET_ID");
    }
    color(&scene.background)?;
    ensure!(
        (1..=8192).contains(&scene.width)
            && (1..=8192).contains(&scene.height)
            && scene.width * scene.height <= 4096 * 2304,
        "INVALID_DIMENSIONS"
    );
    let fps = scene.fps.num as f64 / scene.fps.den as f64;
    ensure!((1.0..=240.0).contains(&fps), "INVALID_FPS");
    ensure!(
        (1..=18_000).contains(&scene.duration_frames),
        "INVALID_DURATION"
    );
    ensure!(
        scene.layers.len() == 1 && scene.layers[0].kind == "ring",
        "UNSUPPORTED_VERSION: expected one ring layer"
    );
    let layer = &scene.layers[0];
    ensure!(valid_id(&layer.id), "INVALID_LAYER_ID");
    ensure!(scene.overlays.len() <= 160, "Too many graphic layers");
    let mut names = HashSet::from([&layer.id]);
    for item in &scene.overlays {
        item.validate(scene.duration_frames, &layer.id)?;
        ensure!(names.insert(&item.id), "Duplicate layer ID");
    }
    ensure!(
        (1..=4096).contains(&layer.keys.len()) && layer.keys[0].frame == 0,
        "INVALID_KEY: expected 1 to 4096 keys starting at frame 0"
    );
    let mut ids = HashSet::new();
    for (i, k) in layer.keys.iter().enumerate() {
        ensure!(
            valid_id(&k.id) && ids.insert(&k.id),
            "INVALID_KEY: missing or duplicate ID"
        );
        ensure!(
            k.frame < scene.duration_frames && (i == 0 || k.frame > layer.keys[i - 1].frame),
            "INVALID_KEY: invalid frame {}",
            k.frame
        );
        validate_geometry(k)?;
    }
    Ok(())
}

// Caller has validated the scene and frame. Use the left key's curve, never the playhead.
fn sample(scene: &Scene, frame: u32) -> Shape {
    let keys = &scene.layers[0].keys;
    let i = keys.partition_point(|key| key.frame <= frame);
    let a = &keys[i - 1];
    let b = keys.get(i).unwrap_or(a);
    let t = (frame - a.frame) as f64 / (b.frame - a.frame).max(1) as f64;
    let u = match a.ease {
        Ease::Hold => 0.0,
        Ease::Linear => t,
        Ease::Smoothstep => t * t * (3.0 - 2.0 * t),
    };
    let mix = |x: f64, y: f64| x + u * (y - x);
    Shape {
        x: mix(a.x, b.x),
        y: mix(a.y, b.y),
        rx: mix(a.rx, b.rx),
        ry: mix(a.ry, b.ry),
        hole: mix(a.hole, b.hole),
        hole_y: mix(a.hole_y.unwrap_or(a.hole), b.hole_y.unwrap_or(b.hole)),
        glow: mix(a.glow.unwrap_or(0.0), b.glow.unwrap_or(0.0)),
        rgb: std::array::from_fn(|i| mix(a.rgb[i] as f64, b.rgb[i] as f64).round() as u8),
    }
}

pub fn evaluate(scene: &Scene, frame: u32) -> Result<Shape> {
    validate(scene)?;
    ensure!(frame < scene.duration_frames, "FRAME_OUT_OF_RANGE");
    Ok(sample(scene, frame))
}

pub fn frame_signature(scene: &Scene, frame: u32) -> Result<Value> {
    ensure!(frame < scene.duration_frames, "FRAME_OUT_OF_RANGE");
    let active = scene
        .overlays
        .iter()
        .filter(|l| l.active(frame))
        .map(|l| Ok((l, l.font_digest()?)))
        .collect::<Result<Vec<_>>>()?;
    Ok(json!({"graphics":4,"bg":scene.background,"dot":sample(scene,frame),"stack":active}))
}

// Distance to the nearest and farthest pixel corners bounds the ellipse test.
// Supersample only boundary pixels when compositing on a video plate.
fn coverage(x: f64, y: f64, rx: f64, ry: f64) -> f64 {
    if rx <= 0.0 || ry <= 0.0 {
        return 0.0;
    }
    let d = |dx: f64, dy: f64| (dx / rx).powi(2) + (dy / ry).powi(2);
    if d(x.abs() + 0.5, y.abs() + 0.5) <= 1.0 {
        return 1.0;
    }
    if d((x.abs() - 0.5).max(0.0), (y.abs() - 0.5).max(0.0)) >= 1.0 {
        return 0.0;
    }
    let mut hits = 0;
    for dy in [-0.375, -0.125, 0.125, 0.375] {
        for dx in [-0.375, -0.125, 0.125, 0.375] {
            hits += (d(x + dx, y + dy) <= 1.0) as u8;
        }
    }
    hits as f64 / 16.0
}

/// The caller supplies the decoded background pixels for a scene bound to a media asset.
/// Otherwise fill the destination first. No state or pixel data carry over from prior frames.
pub fn draw(scene: &Scene, frame: u32, rgba: &mut [u8]) -> Result<()> {
    let f = evaluate(scene, frame)?;
    let w = scene.width as usize;
    ensure!(
        rgba.len() == w * scene.height as usize * 4,
        "INVALID_BUFFER_LENGTH"
    );
    if scene.background_asset_id.is_none() {
        rgba[..4].copy_from_slice(&color(&scene.background)?);
        let mut n = 4;
        while n < rgba.len() {
            rgba.copy_within(..n.min(rgba.len() - n), n);
            n *= 2;
        }
    }
    for layer in &scene.overlays {
        motion_raster::draw(
            rgba,
            scene.width,
            scene.height,
            frame,
            scene.fps.num as f64 / scene.fps.den as f64,
            layer,
            (f.x, f.y),
        )?;
    }
    let overlay_active = scene.overlays.iter().any(|l| l.active(frame));
    let radius = if f.glow > 0.0 {
        (2.0 * f.rx.max(f.ry)).max(82.0)
    } else {
        0.0
    };
    let left = (f.x - f.rx.max(radius)).floor().max(0.0) as usize;
    let right = ((f.x + f.rx.max(radius)).ceil() as usize).min(w);
    let top = (f.y - f.ry.max(radius)).floor().max(0.0) as usize;
    let bottom = ((f.y + f.ry.max(radius)).ceil() as usize).min(scene.height as usize);
    let [r, g, b] = f.rgb;
    for y in top..bottom {
        let py = y as f64 + 0.5 - f.y;
        let dy = py / f.ry;
        for x in left..right {
            let px = x as f64 + 0.5 - f.x;
            let p = 4 * (y * w + x);
            if scene.background_asset_id.is_some() || f.glow > 0.0 || overlay_active {
                let solid =
                    coverage(px, py, f.rx, f.ry) - coverage(px, py, f.rx * f.hole, f.ry * f.hole_y);
                let halo = if radius > 0.0 {
                    f.glow * (1.0 - (px * px + py * py).sqrt() / radius).max(0.0)
                } else {
                    0.0
                };
                let alpha = solid + (1.0 - solid) * halo;
                if alpha >= 1.0 {
                    rgba[p..p + 4].copy_from_slice(&[r, g, b, 255]);
                } else if alpha > 0.0 {
                    for (i, v) in f.rgb.iter().enumerate() {
                        let bg = rgba[p + i] as f64;
                        rgba[p + i] = (bg + alpha * (*v as f64 - bg)).round() as u8;
                    }
                    rgba[p + 3] = 255;
                }
                continue;
            }
            let dx = px / f.rx;
            let d = dx * dx + dy * dy;
            if d > 1.0 {
                continue;
            }
            let in_hole = if f.hole_y == f.hole {
                d < f.hole * f.hole
            } else {
                f.hole > 0.0
                    && f.hole_y > 0.0
                    && (dx / f.hole).powi(2) + (dy / f.hole_y).powi(2) < 1.0
            };
            if !in_hole {
                rgba[p..p + 4].copy_from_slice(&[r, g, b, 255]);
            }
        }
    }
    Ok(())
}

// Opaque project storage allows future node types to survive save/load on older builds.
// Parse only the target. Reject unsupported fields rather than erase them on re-serialization.
fn find(table: &Value, id: &str) -> Result<Option<usize>> {
    ensure!(
        table["schemaVersion"].as_u64() == Some(1),
        "UNSUPPORTED_VERSION: scene table"
    );
    let rows = table["scenes"].as_array().context("INVALID_SCENE_TABLE")?;
    let mut ids = HashSet::new();
    let mut found = None;
    for (index, row) in rows.iter().enumerate() {
        let key = row["id"].as_str().context("INVALID_SCENE_ID")?;
        ensure!(
            valid_id(key) && ids.insert(key),
            "INVALID_SCENE_ID: invalid or duplicate"
        );
        if key == id {
            found = Some(index);
        }
    }
    Ok(found)
}

fn decode(row: &Value) -> Result<Scene> {
    let raw: Scene =
        serde_json::from_value(row.clone()).context("UNSUPPORTED_VERSION: scene fields")?;
    validate(&raw)?;
    Ok(raw)
}

pub fn get_scene(project: &Project, id: &str) -> Result<Scene> {
    let table = project
        .motion_scenes
        .as_ref()
        .context("NO_TARGET: scene table")?;
    let index = find(table, id)?.context("NO_TARGET: scene")?;
    decode(&table["scenes"][index])
}

pub fn put_scene(project: &mut Project, scene: &Scene) -> Result<()> {
    validate(scene)?;
    let row = serde_json::to_value(scene)?;
    let table = project
        .motion_scenes
        .get_or_insert_with(|| json!({"schemaVersion":1,"scenes":[]}));
    let index = find(table, &scene.id)?;
    let rows = table["scenes"]
        .as_array_mut()
        .context("INVALID_SCENE_TABLE")?;
    if let Some(i) = index {
        decode(&rows[i])?;
        rows[i] = row;
    } else {
        rows.push(row);
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Edit {
    op: String,
    layer_id: String,
    key_id: String,
    field: String,
    value: f64,
}

/// Apply an atomic batch and return the tight, half-open bounding interval of changed samples.
pub fn apply_ops(scene: &mut Scene, ops: &Value) -> Result<Option<(u32, u32)>> {
    validate(scene)?;
    let batch = ops.as_array().context("INVALID_OPS: expected array")?;
    ensure!(
        (1..=256).contains(&batch.len()),
        "INVALID_OPS: expected 1 to 256 edits"
    );
    let mut next = scene.clone();
    for item in batch {
        if item["op"] != "set_key_value" {
            crate::motion_graphics::edit(&mut next, item)?;
            continue;
        }
        let layer = &mut next.layers[0];
        let op: Edit = serde_json::from_value(item.clone()).context("INVALID_OP")?;
        ensure!(op.op == "set_key_value", "INVALID_OP");
        ensure!(op.layer_id == layer.id, "NO_TARGET: layer");
        let k = layer
            .keys
            .iter_mut()
            .find(|k| k.id == op.key_id)
            .context("NO_TARGET: key")?;
        match op.field.as_str() {
            "x" => k.x = op.value,
            "y" => k.y = op.value,
            "rx" => k.rx = op.value,
            "ry" => k.ry = op.value,
            "hole" => k.hole = op.value,
            "glow" => k.glow = Some(op.value),
            "holeY" => k.hole_y = Some(op.value),
            "frame"
                if k.frame > 0
                    && op.value.fract() == 0.
                    && op.value > 0.
                    && op.value < scene.duration_frames as f64 =>
            {
                k.frame = op.value as u32
            }
            _ => return Err(anyhow!("INVALID_KEY: unsupported field")),
        }
        validate_geometry(k)?;
        if op.field == "frame" {
            layer.keys.sort_by_key(|v| v.frame);
        }
    }
    validate(&next)?;
    if next == *scene {
        return Ok(None);
    }
    let changed = |&f: &u32| {
        sample(scene, f) != sample(&next, f)
            || scene
                .overlays
                .iter()
                .filter(|l| l.active(f))
                .ne(next.overlays.iter().filter(|l| l.active(f)))
    };
    let mut frames = (0..scene.duration_frames).filter(changed);
    // Collinear insertions or hidden layers still change editable project data.
    // The cache keys prevent these no-pixel-change edits from re-encoding blocks.
    let first = frames.next();
    let interval = first
        .map(|f| (f, frames.next_back().unwrap_or(f) + 1))
        .unwrap_or((0, 0));
    *scene = next;
    Ok(Some(interval))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{EditorStore, RuntimeInfo};

    fn move_dot() -> Value {
        json!({"op":"set_key_value", "layer_id":"dot", "key_id":"d", "field":"x", "value":1300})
    }

    #[test]
    fn fixture_random_seeks_and_atomic_move() -> Result<()> {
        let original = template();
        let mut edited = original.clone();
        assert_eq!(
            apply_ops(&mut edited, &json!([move_dot()]))?,
            Some((46, 120))
        );
        assert_eq!(apply_ops(&mut edited, &json!([move_dot()]))?, None);
        assert_eq!(evaluate(&original, 37)?.rx, 89.5);
        assert_eq!(evaluate(&original, 37)?.hole, 0.18);
        assert_eq!(evaluate(&original, 45)?.rgb, [14, 115, 241]);
        assert!(evaluate(&original, 120).is_err());
        for i in 0..120 {
            let frame = i * 37 % 120;
            let a = evaluate(&original, frame)?;
            let b = evaluate(&edited, frame)?;
            let t = ((frame as f64 - 45.0) / 45.0).clamp(0.0, 1.0);
            let u = t * t * (3.0 - 2.0 * t);
            assert_eq!(a.x, 960.0 + 580.0 * u);
            assert_eq!(b.x, 960.0 + 340.0 * u);
            assert_eq!(a == b, frame < 46);
        }
        Ok(())
    }

    #[test]
    fn raster_matches_reference_and_respects_plate() -> Result<()> {
        let mut scene = template();
        let mut pixels = vec![0; 1920 * 1080 * 4];
        let px = |x: usize, y: usize| 4 * (1920 * y + x)..4 * (1920 * y + x + 1);
        draw(&scene, 0, &mut pixels)?;
        assert_eq!(&pixels[px(960, 490)], &[250, 250, 249, 255]);
        assert_eq!(&pixels[px(1060, 490)], &[8, 11, 16, 255]);
        draw(&scene, 45, &mut pixels)?;
        assert_eq!(&pixels[px(960, 530)], &[14, 115, 241, 255]);
        draw(&scene, 119, &mut pixels)?;
        assert_eq!(&pixels[px(1540, 740)], &[14, 115, 241, 255]);
        apply_ops(&mut scene, &json!([move_dot()]))?;
        draw(&scene, 119, &mut pixels)?;
        assert_eq!(&pixels[px(1300, 740)], &[14, 115, 241, 255]);
        assert_eq!(&pixels[px(1540, 740)], &[250, 250, 249, 255]);
        assert!(draw(&scene, 0, &mut pixels[..5]).is_err());

        scene.background_asset_id = Some("plate".into());
        scene.layers[0].keys[0].hole_y = Some(0.60);
        scene.layers[0].keys[3].x = 2000.0;
        pixels.fill(42);
        draw(&scene, 0, &mut pixels)?;
        assert_eq!(&pixels[px(960, 590)], &[42; 4]);
        assert_eq!(&pixels[px(1060, 490)], &[8, 11, 16, 255]);
        pixels.fill(42);
        draw(&scene, 119, &mut pixels)?;
        assert!(pixels.iter().all(|&c| c == 42));
        scene.layers[0].keys[2].glow = Some(72.0 / 255.0);
        pixels.fill(255);
        draw(&scene, 45, &mut pixels)?;
        assert_eq!(&pixels[px(960, 530)], &[14, 115, 241, 255]);
        let halo = &pixels[px(1000, 530)];
        assert!(halo[0] < halo[2] && halo[0] > 14);
        assert_eq!(&pixels[px(1042, 530)], &[255; 4]);
        Ok(())
    }

    #[test]
    fn invalid_edit_never_partially_writes() {
        let mut scene = template();
        for (field, value) in [
            ("field", json!("ease")),
            ("key_id", json!("unknown")),
            ("layer_id", json!("unknown")),
            ("op", json!("delete")),
            ("value", json!("1300")),
            ("value", json!(-1e30)),
        ] {
            let mut bad = move_dot();
            bad[field] = value;
            assert!(apply_ops(&mut scene, &json!([move_dot(), bad])).is_err());
            assert_eq!(scene, template());
        }
        let mut bad = move_dot();
        bad["field"] = json!("rx");
        bad["value"] = json!(0);
        assert!(apply_ops(&mut scene, &json!([move_dot(), bad])).is_err());
        assert_eq!(scene, template());
        scene.layers[0].keys[2].frame = 29;
        assert!(validate(&scene).is_err());
        scene = template();
        scene.fps.den = 0;
        assert!(validate(&scene).is_err());
        scene = template();
        scene.layers[0].keys[0].hole = f64::NAN;
        assert!(validate(&scene).is_err());
    }

    #[test]
    fn legacy_project_and_future_nodes_round_trip() -> Result<()> {
        let mut p = Project::default();
        p.clips.push(serde_json::from_value(json!({
            "id":"clip","trackId":"V1","kind":"video","assetId":"proxy",
            "name":"Demo","start":0,"duration":4
        }))?);
        let legacy = serde_json::to_value(&p)?;
        assert!(legacy.get("motionScenes").is_none());
        assert!(legacy["clips"][0].get("sceneId").is_none());
        let mut p: Project = serde_json::from_value(legacy)?;
        let future = json!({"id":"future","schemaVersion":2,"layers":[{"type":"particle"}]});
        p.motion_scenes = Some(json!({"schemaVersion":1,"scenes":[future]}));
        let scene = template();
        put_scene(&mut p, &scene)?;
        p.clips[0].scene_id = Some(scene.id.clone());
        let mut p: Project = serde_json::from_str(&serde_json::to_string(&p)?)?;
        assert_eq!(get_scene(&p, &scene.id)?, scene);
        assert_eq!(p.clips[0].scene_id.as_ref(), Some(&scene.id));
        assert!(get_scene(&p, "future").is_err());
        let mut replacement = scene.clone();
        replacement.id = "future".into();
        assert!(put_scene(&mut p, &replacement).is_err());
        assert_eq!(p.motion_scenes.as_ref().unwrap()["scenes"][0], future);
        p.motion_scenes.as_mut().unwrap()["schemaVersion"] = json!(99);
        assert!(put_scene(&mut p, &scene).is_err());
        assert_eq!(p.motion_scenes.unwrap()["schemaVersion"], 99);
        Ok(())
    }

    #[test]
    fn history_revision_does_not_rewind() -> Result<()> {
        let runtime: RuntimeInfo = serde_json::from_value(json!({
            "nvencH264":false, "nvencHevc":false, "qsvH264":false,
            "serverPort":0, "mcpEndpoint":"", "mediaBaseUrl":""
        }))?;
        let mut store = EditorStore::new(runtime, vec![], vec![]);
        let mut scene = template();
        put_scene(&mut store.project, &scene)?;
        let rev = store.project_rev;
        assert!(!store.undo());
        store.push_undo();
        apply_ops(&mut scene, &json!([move_dot()]))?;
        put_scene(&mut store.project, &scene)?;
        assert!(store.undo());
        assert_eq!(get_scene(&store.project, &scene.id)?, template());
        assert!(store.redo());
        assert_eq!(get_scene(&store.project, &scene.id)?, scene);
        assert!(!store.redo());
        assert_eq!(store.project_rev, rev + 3);
        Ok(())
    }
}
