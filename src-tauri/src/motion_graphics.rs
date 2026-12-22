//! Declarative layers; both render paths use the same evaluated anchor and compositor.
use crate::{
    model::{MediaKind, Project},
    motion_scene::{self as m, Ease, Key, Scene},
};
use anyhow::{bail, ensure, Context, Result};
pub use motion_raster::Overlay;
use serde_json::{json, Value};
use std::{collections::HashSet, path::Path};

pub fn prepare(p: &Project, s: &Scene) -> Result<()> {
    let mut seen = HashSet::new();
    for l in s.overlays.iter().filter(|l| l.visible && l.kind == "image") {
        if seen.insert((&l.asset_id, &l.hash)) {
            let a = p.asset(&l.asset_id).context("MISSING_ASSET: image layer")?;
            ensure!(a.kind == MediaKind::Image, "Expected imported PNG");
            motion_raster::prepare_png(&l.hash, Path::new(&a.path))?;
        }
        motion_raster::prepare_growth(l)?;
    }
    Ok(())
}

pub fn edit(s: &mut Scene, op: &Value) -> Result<()> {
    let id = op["layer_id"].as_str().unwrap_or_default();
    let index = s.overlays.iter().position(|v| v.id == id);
    match op["op"].as_str().context("INVALID_OP")? {
        "add_layer" => s
            .overlays
            .push(serde_json::from_value(op["layer"].clone())?),
        "delete_layer" => {
            s.overlays.remove(index.context("NO_TARGET: overlay")?);
        }
        "move_layer" => {
            let target = op["index"]
                .as_u64()
                .filter(|i| *i < s.overlays.len() as u64)
                .context("Bad layer index")?;
            let item = s.overlays.remove(index.context("NO_TARGET: overlay")?);
            s.overlays.insert(target as usize, item);
        }
        "set_layer" => {
            let l = &mut s.overlays[index.context("NO_TARGET: overlay")?];
            let field = op["field"].as_str().context("No field")?;
            let mut raw = serde_json::to_value(&*l)?;
            ensure!(
                !matches!(field, "id" | "type") && (raw.get(field).is_some()
                    || (field == "growth" && l.kind == "image")),
                "Unknown or immutable layer field"
            );
            raw[field] = op.get("value").context("No value")?.clone();
            *l = serde_json::from_value(raw)?;
        }
        "add_key" => {
            ensure!(id == s.layers[0].id, "NO_TARGET: path");
            let raw = op["key"].as_object().context("Invalid key")?;
            let f = op["key"]["frame"]
                .as_u64()
                .filter(|v| *v > 0 && *v < s.duration_frames as u64)
                .context("Invalid key frame")? as u32;
            let v = m::evaluate(s, f)?;
            let keys = &mut s.layers[0].keys;
            let pos = keys.partition_point(|k| k.frame < f);
            let mut key = serde_json::to_value(Key {
                id: String::new(),
                frame: f,
                x: v.x,
                y: v.y,
                rx: v.rx,
                ry: v.ry,
                hole: v.hole,
                hole_y: Some(v.hole_y),
                glow: Some(v.glow),
                rgb: v.rgb,
                ease: keys[pos - 1].ease,
            })?;
            for (k, v) in raw {
                key[k] = v.clone()
            }
            keys.insert(pos, serde_json::from_value(key)?);
        }
        "delete_key" => {
            ensure!(id == s.layers[0].id, "NO_TARGET: path");
            let keys = &mut s.layers[0].keys;
            let k = keys
                .iter()
                .position(|k| k.id == op["key_id"])
                .context("NO_TARGET: key")?;
            ensure!(k > 0, "First key is required");
            keys.remove(k);
        }
        _ => bail!("INVALID_OP"),
    }
    Ok(())
}

pub fn template() -> Scene {
    let mut s = m::template();
    s.background = "#FAFAF9".into();
    let e = |t: f64, delay: f64, duration: f64| motion_raster::smooth((t - delay) / duration);
    s.layers[0].keys = (0..=104)
        .map(|frame| {
            let t = frame as f64 / 30.;
            let (x, y, rx, ry, hole, hy, rgb, glow) = if t < 1.57 {
                let k = e(t, 0.98, 0.61);
                let cut = e(t, 1.01, 0.39);
                let tint = e(t, 1.37, 0.21);
                let size = 1. + 0.135 * (1. - (t / 0.35).clamp(0., 1.)).powi(4);
                let (rx, ry) = (size * (165. - 144. * k), size * (221. - 200. * k));
                (
                    960.,
                    475. + 47. * k,
                    rx,
                    ry,
                    size * 51. * (1. - cut) / rx,
                    size * 131. * (1. - cut) / ry,
                    [
                        (6. + 4. * tint).round() as u8,
                        (6. + 106. * tint).round() as u8,
                        (7. + 240. * tint).round() as u8,
                    ],
                    0.114 * tint * (1. - k),
                )
            } else {
                let b = e(t, 1.57, 0.46);
                let u = e(t, 1.98, 1.47);
                let bx = 960. - 1035. * b;
                let y = 522. + 248. * b - 90. * (b * std::f64::consts::PI).sin();
                let r = 21. - 7. * u;
                (
                    bx + (2000. - bx) * u,
                    y,
                    r,
                    r,
                    0.,
                    0.,
                    [10, 112, 247],
                    72. / 255.,
                )
            };
            Key {
                id: format!("k{frame:03}"),
                frame,
                x,
                y,
                rx,
                ry,
                hole,
                hole_y: Some(hy),
                glow: Some(glow),
                rgb,
                ease: Ease::Linear,
            }
        })
        .collect();
    s.overlays=serde_json::from_value(json!([
        {"id":"zero-caption","type":"text","text":"这一次，我没拿画笔。","start":0,"end":39,"x":960,"y":809,"size":74,"fadeOut":12,"color":"#060607"},
        {"id":"reveal","type":"iris","follow":"dot","start":47,"end":120,"radius":2350,"width":11,"color":"#060607"},
        {"id":"blue-halo","type":"gradient","start":54,"end":120,"x":380,"toX":1330,"y":700,"width":705,"height":420,"color":"#094c96","color2":"#094c96","opacity":0.157,"fadeIn":7},
        {"id":"red-halo","type":"gradient","start":57,"end":120,"x":1201,"y":693,"width":472,"height":392,"color":"#db4929","color2":"#db4929","opacity":0.075,"fadeIn":6},
        {"id":"ribbons","type":"waves","follow":"dot","start":60,"end":120,"color":"#1068ff","color2":"#ff2f1c","amplitude":68,"glow":1},
        {"id":"title","type":"text","style":"wordmark","text":"Vibe Drawing","start":58,"end":120,"x":960,"y":418,"size":239,"maxWidth":1640,"scale":0.983,"toScale":1},
        {"id":"subtitle","type":"text","text":"用对话画一张血液透析通路手术示意图","start":69,"end":120,"x":960,"y":645,"size":64,"fadeIn":17,"color":"#e4e8f0"},
        {"id":"caret","type":"cursor","start":64,"end":120,"x":1810,"y":432,"height":187,"width":6,"radius":3,"visible":false},
        {"id":"next","type":"panel","x":960,"y":540,"width":1500,"height":326,"radius":63,"scale":0.011,"toScale":1,"start":111,"end":120,"color":"#fdfdfd"}
    ])).expect("built-in graphics template");
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pixels(s: &Scene, f: u32) -> Result<Vec<u8>> {
        let mut buf = vec![0; (s.width * s.height * 4) as usize];
        m::draw(s, f, &mut buf)?;
        Ok(buf)
    }
    #[test]
    fn layers_are_transactional_and_anchors_are_exclusive() -> Result<()> {
        let mut s = template();
        let orig = s.clone();
        let reject = json!([
            {"op":"set_layer","layer_id":"title","field":"text","value":"Edited"},
            {"op":"set_layer","layer_id":"ribbons","field":"follow","value":"lost"}
        ]);
        assert!(m::apply_ops(&mut s, &reject).is_err());
        assert_eq!(s, orig);
        m::apply_ops(
            &mut s,
            &json!([{"op":"add_key","layer_id":"dot","key":{"id":"extra","frame":109}}]),
        )?;
        assert_eq!(s.layers[0].keys.last().unwrap().x, 2000.);
        m::apply_ops(
            &mut s,
            &json!([{"op":"set_key_value","layer_id":"dot","key_id":"extra","field":"frame","value":113}]),
        )?;
        assert_eq!(s.layers[0].keys.last().unwrap().frame, 113);
        m::apply_ops(
            &mut s,
            &json!([{"op":"delete_key","layer_id":"dot","key_id":"extra"}]),
        )?;
        assert_eq!(s, orig);
        for v in [json!(12), json!(0), json!(120)] {
            assert!(m::apply_ops(&mut s,&json!([{"op":"set_key_value","layer_id":"dot","key_id":"k015","field":"frame","value":v}])).is_err());
        }
        assert_eq!(s, orig);
        Ok(())
    }

    #[test]
    fn masks_alpha_and_shared_pointer_clock() -> Result<()> {
        let mut s = m::template();
        s.width = 320;
        s.height = 240;
        s.background = "#000000".into();
        s.overlays = serde_json::from_value(json!([
            {"id":"left","type":"panel","start":0,"end":120,"x":160,"y":120,"width":320,"height":240,"opacity":0.5,
             "mask":{"x":0,"y":0,"width":160,"height":240,"feather":10}},
            {"id":"right","type":"panel","start":0,"end":120,"x":240,"y":120,"width":160,"height":240,"color":"#0044ff"},
            {"id":"arrow","type":"pointer","start":0,"end":120,"path":[{"x":10,"y":20,"frame":0},{"x":210,"y":100,"frame":90}]}
        ]))?;
        let frame = pixels(&s, 65)?;
        let pix = |x: usize| &frame[4 * (200 * 320 + x)..4 * (200 * 320 + x + 1)];
        assert_eq!(pix(28), [128, 128, 128, 255]);
        assert!(pix(157)[0] < 64 && pix(157)[0] > 0);
        assert_eq!(pix(260), [0, 68, 255, 255]);
        s.overlays[2].clock_offset = 60;
        assert_eq!(frame, pixels(&s, 5)?);
        assert_ne!(frame, pixels(&s, 29)?);
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn native_type_and_ribbons_follow_without_plate() -> Result<()> {
        let mut s = template();
        assert!(s.background_asset_id.is_none());
        let original = pixels(&s, 90)?;
        assert_eq!(original, pixels(&s, 90)?);
        let title = |img: &Vec<u8>| img[1920 * 4 * 260..1920 * 4 * 600].to_vec();
        let waves = |img: &Vec<u8>| img[1920 * 4 * 716..].to_vec();
        let mut moved = s.clone();
        m::apply_ops(
            &mut moved,
            &json!([
                {"op":"set_key_value","layer_id":"dot","key_id":"k090","field":"x","value":1300},
                {"op":"set_key_value","layer_id":"dot","key_id":"k090","field":"y","value":893}
            ]),
        )?;
        let new = pixels(&moved, 90)?;
        assert_eq!(title(&new), title(&original));
        assert_ne!(waves(&new), waves(&original));
        let p = (893 * 1920 + 1300) * 4;
        assert_eq!(new[p..p + 4], [10, 112, 247, 255]);
        for b in 0..=1 {
            let x = if b == 0 { 1300. } else { 1535.7 };
            let y = if b == 0 { 893. } else { 770. };
            let src = if b == 0 { &new } else { &original };
            let i = 4 * ((y as usize) * 1920 + x as usize - 21);
            assert!(src[i..i + 3].iter().any(|&v| v > 100));
        }
        m::apply_ops(
            &mut s,
            &json!([{"op":"set_layer","layer_id":"title","field":"text","value":"编辑标题"}]),
        )?;
        let edited = pixels(&s, 90)?;
        assert_ne!(title(&edited), title(&original));
        assert_eq!(waves(&edited), waves(&original));
        let off = pixels(&s, 96)?;
        m::apply_ops(
            &mut s,
            &json!([{"op":"set_layer","layer_id":"caret","field":"visible","value":true}]),
        )?;
        assert_ne!(off, pixels(&s, 96)?);
        Ok(())
    }
}
