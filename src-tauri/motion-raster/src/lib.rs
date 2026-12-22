//! Standalone CPU compositor. Inputs are declarative, RGBA8, sRGB. All times are frames.
//! Blend against the accumulated opaque scene with straight coverage, rounding once.
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::VecDeque,
    path::Path,
    sync::{Arc, Mutex},
};
mod growth;
pub use growth::Growth;
mod typography;
mod accents;
mod waves;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Mask {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    #[serde(default)]
    pub feather: f64,
    #[serde(default)]
    pub ellipse: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Point {
    pub frame: u32,
    pub x: f64,
    pub y: f64,
}
fn yes() -> bool {
    true
}
fn one() -> f64 {
    1.
}
fn default_size() -> f64 {
    64.
}
fn vermilion() -> String {
    "#ff2f1c".into()
}
fn digest(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|v| format!("{v:02x}"))
        .collect()
}
fn white() -> String {
    "#ffffff".into()
}
fn amp() -> f64 {
    68.
}
fn limit() -> f64 {
    1800.
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Overlay {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub start: u32,
    pub end: u32,
    #[serde(default = "yes")]
    pub visible: bool,
    #[serde(default)]
    pub style: String,
    #[serde(default)]
    pub text: String,
    #[serde(default = "white")]
    pub color: String,
    #[serde(default = "vermilion")]
    pub color2: String,
    #[serde(default = "default_size")]
    pub size: f64,
    #[serde(default = "limit")]
    pub max_width: f64,
    #[serde(default = "amp")]
    pub amplitude: f64,
    #[serde(default = "one")]
    pub glow: f64,
    #[serde(default)]
    pub follow: String,
    #[serde(default = "one")]
    pub opacity: f64,
    #[serde(default)]
    pub fade_in: u32,
    #[serde(default)]
    pub fade_out: u32,
    #[serde(default)]
    pub x: f64,
    #[serde(default)]
    pub y: f64,
    #[serde(default = "one")]
    pub scale: f64,
    pub to_scale: Option<f64>,
    pub to_x: Option<f64>,
    pub to_y: Option<f64>,
    #[serde(default)]
    pub width: f64,
    #[serde(default)]
    pub height: f64,
    #[serde(default)]
    pub radius: f64,
    #[serde(default)]
    pub asset_id: String,
    #[serde(default)]
    pub hash: String,
    #[serde(default)]
    pub path: Vec<Point>,
    pub mask: Option<Mask>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub growth: Option<Growth>,
    #[serde(default)]
    pub type_frames: u32,
    #[serde(default)]
    pub clock_offset: u32,
}
pub fn hex(s: &str) -> Result<[u8; 3]> {
    ensure!(
        s.len() == 7 && s.starts_with('#') && s.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit),
        "Invalid color"
    );
    let [_, r, g, b] = u32::from_str_radix(&s[1..], 16)?.to_be_bytes();
    Ok([r, g, b])
}
pub fn smooth(t: f64) -> f64 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn mix(a: f64, b: f64, p: f64) -> f64 {
    a + (b - a) * p
}
fn out(t: f64) -> f64 {
    1. - (1. - t.clamp(0., 1.)).powi(4)
}
impl Overlay {
    pub fn active(&self, f: u32) -> bool {
        self.visible && f >= self.start && f < self.end
    }
    pub fn validate(&self, duration: u32, dot: &str) -> Result<()> {
        ensure!(
            !self.id.trim().is_empty()
                && self.id.len() <= 128
                && !self.id.chars().any(char::is_control)
                && self.start < self.end
                && self.end <= duration,
            "Invalid layer or timing"
        );
        ensure!(
            matches!(
                self.kind.as_str(),
                "text" | "cursor" | "waves" | "panel" | "iris" | "gradient" | "pointer" | "image" | "stroke" | "meter"
            ),
            "Unknown layer type"
        );
        ensure!(
            self.style.len() <= 40
                && self.text.chars().count() <= 120
                && !self.text.chars().any(char::is_control),
            "Invalid text"
        );
        ensure!(
            self.kind != "text" || !self.text.trim().is_empty(),
            "Empty text"
        );
        ensure!(
            (8.0..=400.).contains(&self.size)
                && (1.0..=16384.).contains(&self.max_width)
                && (0.0..=240.).contains(&self.amplitude)
                && (0.0..=3.).contains(&self.glow),
            "Invalid size, width or wave"
        );
        ensure!(
            self.opacity >= 0.
                && self.opacity <= 1.
                && self.fade_in <= 18000
                && self.fade_out <= 18000
                && self.clock_offset <= 1_000_000
                && self.type_frames <= 18000,
            "Invalid timing or opacity"
        );
        ensure!(
            self.follow.is_empty() || self.follow == dot,
            "Unknown follow target"
        );
        ensure!(
            self.kind != "waves" || self.follow == dot,
            "Bind ribbons to the dot"
        );
        ensure!(
            self.asset_id.len() <= 256 && self.hash.len() <= 64,
            "Invalid media reference"
        );
        if self.kind == "image" {
            ensure!(
                !self.asset_id.is_empty()
                    && self.hash.len() == 64
                    && self.hash.as_bytes().iter().all(u8::is_ascii_hexdigit),
                "PNG asset requires a SHA-256 fingerprint"
            );
        }
        if let Some(g) = &self.growth {
            ensure!(self.kind == "image", "Only image layers can grow");
            g.validate()?;
        }
        hex(&self.color)?;
        hex(&self.color2)?;
        let good = |x: f64| x.abs() <= 65536.;
        ensure!(
            [
                self.x,
                self.y,
                self.to_x.unwrap_or_default(),
                self.to_y.unwrap_or_default()
            ]
            .iter()
            .all(|x| good(*x))
                && [self.width, self.height, self.radius]
                    .iter()
                    .all(|x| *x >= 0. && good(*x)),
            "Invalid bounds"
        );
        ensure!(
            [self.scale, self.to_scale.unwrap_or(1.)]
                .iter()
                .all(|s| (0.001..=128.).contains(s)),
            "Invalid layer scale"
        );
        ensure!(
            self.path.len() <= 4096
                && self
                    .path
                    .iter()
                    .all(|p| p.frame <= 1_018_000 && good(p.x) && good(p.y))
                && self.path.windows(2).all(|q| q[0].frame < q[1].frame),
            "Invalid path"
        );
        if let Some(m) = &self.mask {
            ensure!(
                good(m.x)
                    && good(m.y)
                    && m.width > 0.
                    && good(m.width)
                    && m.height > 0.
                    && good(m.height)
                    && good(m.feather)
                    && m.feather >= 0.,
                "Invalid mask"
            )
        }
        Ok(())
    }
    fn state(&self, f: u32, dot: (f64, f64)) -> (f64, f64, f64, f64) {
        let t = f - self.start;
        let u = smooth(t as f64 / (self.end - self.start - 1).max(1) as f64);
        let (mut x, mut y) = (
            mix(self.x, self.to_x.unwrap_or(self.x), u),
            mix(self.y, self.to_y.unwrap_or(self.y), u),
        );
        if self.kind != "stroke" && !self.path.is_empty() {
            let time = t + self.clock_offset;
            let i = self.path.partition_point(|p| p.frame <= time);
            let a = &self.path[i.saturating_sub(1)];
            let b = self.path.get(i).unwrap_or(a);
            let q = smooth(time.saturating_sub(a.frame) as f64 / (b.frame - a.frame).max(1) as f64);
            x += mix(a.x, b.x, q);
            y += mix(a.y, b.y, q);
        }
        if !self.follow.is_empty() {
            x += dot.0;
            y += dot.1;
        }
        let mut a = self.opacity;
        if self.fade_in > 0 {
            a *= out(t as f64 / self.fade_in as f64);
        }
        if self.fade_out > 0 {
            a *= smooth((self.end - f) as f64 / self.fade_out as f64);
        }
        (
            x,
            y,
            mix(self.scale, self.to_scale.unwrap_or(self.scale), u),
            a,
        )
    }
    pub fn font_digest(&self) -> Result<Option<String>> {
        if self.kind == "text" {
            typography::digest(self).map(Some)
        } else {
            Ok(None)
        }
    }
}
struct Canvas<'a> {
    buf: &'a mut [u8],
    w: usize,
    h: usize,
    mask: Option<&'a Mask>,
    opacity: f64,
}
impl Canvas<'_> {
    #[inline]
    fn alpha(&self, x: usize, y: usize, a: f64) -> f64 {
        let Some(m) = self.mask else {
            return self.opacity * a;
        };
        let (rx, ry) = (m.width * 0.5, m.height * 0.5);
        let (dx, dy) = (
            (x as f64 + 0.5 - m.x - rx).abs(),
            (y as f64 + 0.5 - m.y - ry).abs(),
        );
        let d = if m.ellipse {
            (1. - ((dx / rx).powi(2) + (dy / ry).powi(2)).sqrt()) * rx.min(ry)
        } else {
            (rx - dx).min(ry - dy)
        };
        self.opacity * a * smooth((d + 0.5) / m.feather.max(1.))
    }
    #[inline]
    fn paint(&mut self, x: usize, y: usize, c: [u8; 3], a: f64, add: bool) {
        let q = self.alpha(x, y, a).clamp(0., 1.);
        if q <= 0. {
            return;
        }
        let p = 4 * (y * self.w + x);
        let dst = &mut self.buf[p..p + 4];
        for i in 0..3 {
            dst[i] = (dst[i] as f64 * if add { 1. } else { 1. - q } + c[i] as f64 * q + 0.5) as u8
        }
        dst[3] = 255;
    }
    fn bounds(
        &self,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
    ) -> (std::ops::Range<usize>, std::ops::Range<usize>) {
        (
            (x - w).floor() as usize..((x + w).ceil() as usize).min(self.w),
            (y - h).floor() as usize..((y + h).ceil() as usize).min(self.h),
        )
    }
    fn bloom(&mut self, x: f64, y: f64, w: f64, h: f64, c: [u8; 3], a: f64) {
        let (xs, ys) = self.bounds(x, y, w, h);
        for j in ys {
            let dy = ((j as f64 + 0.5 - y) / h).powi(2);
            for i in xs.clone() {
                let d = dy + ((i as f64 + 0.5 - x) / w).powi(2);
                if d < 1. {
                    self.paint(i, j, c, a * (1. - d.sqrt()), true)
                }
            }
        }
    }
    fn rounded(&mut self, x: f64, y: f64, w: f64, h: f64, r: f64, c: [u8; 3]) {
        let (xs, ys) = self.bounds(x, y, w + 1., h + 1.);
        let r = r.min(w).min(h);
        for j in ys {
            let dy = (j as f64 + 0.5 - y).abs() - h + r;
            for i in xs.clone() {
                let dx = (i as f64 + 0.5 - x).abs() - w + r;
                let d = if dx <= 0. || dy <= 0. {
                    dx.max(dy)
                } else {
                    (dx * dx + dy * dy).sqrt()
                };
                // Coverage must be limited before multiplying by the layer's
                // opacity and mask. Interior signed distances can be very large.
                self.paint(i, j, c, (0.5 + r - d).clamp(0., 1.), false);
            }
        }
    }
}
struct Sprite {
    w: usize,
    h: usize,
    rgba: Vec<u8>,
}
static SPRITES: Mutex<VecDeque<(String, Arc<Sprite>)>> = Mutex::new(VecDeque::new());
fn sprite(key: &str) -> Option<Arc<Sprite>> {
    let mut list = SPRITES.lock().ok()?;
    let i = list.iter().position(|v| v.0 == key)?;
    let entry = list.remove(i)?;
    let img = entry.1.clone();
    list.push_front(entry);
    Some(img)
}
/// Only locally imported PNGs with an exact content match can become image layers.
pub fn prepare_png(key: &str, path: &Path) -> Result<()> {
    ensure!(
        path.is_file() && path.metadata()?.len() <= 64 * 1024 * 1024,
        "MISSING_ASSET: local PNG"
    );
    let file = std::fs::read(path)?;
    ensure!(digest(&file) == key, "MISSING_ASSET: content changed");
    if sprite(key).is_some() {
        return Ok(());
    }
    let mut decoder = png::Decoder::new(std::io::Cursor::new(file));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut d = decoder.read_info()?;
    let (w, h) = (d.info().width as usize, d.info().height as usize);
    ensure!(
        w <= 8192 && h <= 8192 && w * h <= 16_777_216,
        "PNG dimensions too large"
    );
    let mut bytes = vec![0; d.output_buffer_size().context("PNG size")?];
    let output = d.next_frame(&mut bytes)?;
    ensure!(
        output.width as usize == w && output.height as usize == h,
        "Unexpected PNG frame"
    );
    let rgba = match output.color_type {
        png::ColorType::Rgba => bytes,
        png::ColorType::Rgb => bytes
            .chunks_exact(3)
            .flat_map(|c| [c[0], c[1], c[2], 255])
            .collect(),
        _ => anyhow::bail!("An RGB or RGBA PNG is required"),
    };
    ensure!(rgba.len() == w * h * 4, "Invalid PNG data");
    let mut list = SPRITES.lock().unwrap_or_else(|e| e.into_inner());
    list.push_front((key.into(), Arc::new(Sprite { w, h, rgba })));
    while list.iter().map(|e| e.1.rgba.len()).sum::<usize>() > 256 * 1024 * 1024 {
        list.pop_back();
    }
    Ok(())
}
/// Validate explicit seeds even when the first visible frame is a hold frame.
pub fn prepare_growth(layer: &Overlay) -> Result<()> {
    if let Some(g) = &layer.growth {
        let img = sprite(&layer.hash).context("MISSING_ASSET: preload PNG")?;
        g.map(&layer.hash, &img)?;
    }
    Ok(())
}
fn picture(c: &mut Canvas, l: &Overlay, x: f64, y: f64, s: f64, t: u32) -> Result<()> {
    let img = sprite(&l.hash).context("MISSING_ASSET: preload PNG")?;
    let reveal = match &l.growth {
        Some(_) if t == 0 => return Ok(()),
        Some(g) if t < g.frames - 1 => Some(g.reveal(&l.hash, &img, t)?),
        _ => None,
    };
    let (w, h) = (img.w, img.h);
    let zoom = s * (if l.width > 0. { l.width / w as f64 } else { 1. });
    let (xs, ys) = c.bounds(x, y, w as f64 * zoom / 2., h as f64 * zoom / 2.);
    if l.style == "card" {
        let (hw,hh)=(w as f64 * zoom * 0.57,h as f64 * zoom * 0.54);
        c.rounded(x+2.,y+3.,hw+1.,hh+1.,7.,[210,220,229]);
        c.rounded(x,y,hw,hh,7.,hex(&l.color)?);
    }
    for j in ys {
        let v = ((j as f64 + 0.5 - y) / zoom + h as f64 * 0.5 - 0.5).clamp(0., (h - 1) as f64);
        let top = v as usize;
        let fv = v.fract();
        for i in xs.clone() {
            let u = ((i as f64 + 0.5 - x) / zoom + w as f64 * 0.5 - 0.5).clamp(0., (w - 1) as f64);
            let left = u as usize;
            let fu = u.fract();
            let p = (top * w + left) * 4;
            let r = if left + 1 == w { 0 } else { 4 };
            let b = if top + 1 == h { 0 } else { 4 * w };
            let mut rgba = [0.; 4];
            for (o, q) in [
                (0, (1. - fu) * (1. - fv)),
                (r, fu * (1. - fv)),
                (b, (1. - fu) * fv),
                (r + b, fu * fv),
            ] {
                let px = &img.rgba[p + o..p + o + 4];
                if px[3] == 0 || q == 0. {
                    continue;
                }
                let mut a = q * px[3] as f64;
                // Multiply the *source* alpha before bilinear filtering. No color
                // should bleed from an unrevealed pixel into a revealed neighbor.
                if let Some(mask) = &reveal {
                    a *= mask.coverage((p + o) / 4);
                }
                for k in 0..3 {
                    rgba[k] += px[k] as f64 * a;
                }
                rgba[3] += a;
            }
            if rgba[3] > 0. {
                let tint = |k: usize| {
                    let color = rgba[k] / rgba[3];
                    if l.style == "shade" {
                        color * c.buf[(j * c.w + i) * 4 + k] as f64 / 255.
                    } else { color }
                };
                let rgb = std::array::from_fn(|k| (tint(k) + 0.5) as u8);
                c.paint(
                    i,
                    j,
                    rgb,
                    rgba[3] / 255.,
                    false,
                )
            }
        }
    }
    Ok(())
}
pub fn draw(
    buf: &mut [u8],
    width: u32,
    height: u32,
    frame: u32,
    fps: f64,
    layer: &Overlay,
    dot: (f64, f64),
) -> Result<()> {
    let l = layer;
    if !l.active(frame) {
        return Ok(());
    }
    ensure!(
        buf.len() == width as usize * height as usize * 4,
        "Bad canvas"
    );
    let (x, y, s, a) = l.state(frame, dot);
    let t = frame - l.start + l.clock_offset;
    let mut c = Canvas {
        buf,
        w: width as usize,
        h: height as usize,
        mask: l.mask.as_ref(),
        opacity: a,
    };
    let col = hex(&l.color)?;
    match l.kind.as_str() {
        "stroke" | "meter" => accents::draw(&mut c, l, x, y, s, t, col)?,
        "text" => typography::draw(&mut c, l, x, y, s, t)?,
        "waves" => waves::draw(&mut c, l, x, y, t as f64 / fps)?,
        "image" => picture(&mut c, l, x, y, s, t)?,
        "cursor" => {
            if t % 30 < 18 {
                c.rounded(x, y, l.width * 0.5, l.height * 0.5, l.radius, col)
            }
        }
        "pointer" => {
            let (xs, ys) = c.bounds(x, y, 48. * s, 64. * s);
            for j in ys {
                for i in xs.clone() {
                    let (u, v) = ((i as f64 - x) / s, (j as f64 - y) / s);
                    let triangle = |u: f64, v: f64| u >= 0. && v >= u * 0.88 && v <= 43. - u * 0.42;
                    let stem =
                        |u: f64, v: f64| (26.0..50.).contains(&v) && (u - 0.46 * v).abs() <= 4.;
                    if triangle(u, v) || stem(u, v) {
                        c.paint(i, j, col, 1., false)
                    } else if triangle(u + 2., v + 5.)
                        || triangle(u - 2., v - 3.)
                        || triangle(u + 2., v - 4.)
                        || stem(u - 2., v)
                        || stem(u + 2., v)
                    {
                        c.paint(i, j, [255; 3], 1., false)
                    }
                }
            }
        }
        "gradient" => {
            let second = hex(&l.color2)?;
            let w = l.width.max(1.);
            let h = l.height.max(1.);
            let (xs, ys) = c.bounds(x, y, w, h);
            for j in ys {
                for i in xs.clone() {
                    let u = ((i as f64 - x) / w).powi(2) + ((j as f64 - y) / h).powi(2);
                    if u < 1. {
                        let rgb =
                            std::array::from_fn(|k| mix(col[k] as f64, second[k] as f64, u) as u8);
                        c.paint(i, j, rgb, 1. - u.sqrt(), true)
                    }
                }
            }
        }
        "iris" => {
            let q = smooth(t as f64 / l.width.max(1.));
            let r = l.radius * if l.style == "accelerate" { q * q } else { q };
            if r > 0. {
                c.rounded(x, y, r, r, r, col)
            }
        }
        "panel" => c.rounded(
            x,
            y,
            l.width * 0.5 * s,
            l.height * 0.5 * s,
            l.radius * s,
            col,
        ),
        _ => anyhow::bail!("Unknown graphic layer"),
    }
    Ok(())
}
