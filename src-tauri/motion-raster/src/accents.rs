//! Declarative strokes and progress bars. The path's frame values are local reveal times.
use super::*;
type Pair = (f64, f64);
fn segment(c: &mut Canvas, a: Pair, b: Pair, r: f64, rgb: [u8; 3]) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let steps = dx.abs().max(dy.abs()).ceil().max(1.) as usize;
    // Clip long offscreen strokes before sampling.
    let mut low: f64 = 0.;
    let mut high: f64 = 1.;
    for (u, d, limit) in [(a.0, dx, c.w), (a.1, dy, c.h)] {
        if d.abs() < 1e-8 {
            if u < -r || u > limit as f64 + r {
                return;
            }
        } else {
            let p = (-r - u) / d;
            let q = (limit as f64 + r - u) / d;
            low = low.max(p.min(q));
            high = high.min(p.max(q));
        }
    }
    if high < low {
        return;
    }
    let scale = (dx * dx + dy * dy).max(1e-12);
    let horizontal = dx.abs() >= dy.abs();
    let radius = (r * 1.5 + 1.).ceil() as i32;
    for v in ((low * steps as f64).floor() as i32 - radius)
        ..=((high * steps as f64).ceil() as i32 + radius)
    {
        let t = v as f64 / steps as f64;
        let main = if horizontal {
            a.0.floor() as i32 + v * (if dx < 0. { -1 } else { 1 })
        } else {
            a.1.floor() as i32 + v * (if dy < 0. { -1 } else { 1 })
        };
        let cross = if horizontal {
            a.1 + dy * t
        } else {
            a.0 + dx * t
        };
        for n in (cross as i32 - radius)..=(cross as i32 + radius) {
            let (i, j) = if horizontal { (main, n) } else { (n, main) };
            if i < 0 || j < 0 || i >= c.w as i32 || j >= c.h as i32 {
                continue;
            }
            let (ux, uy) = (i as f64 + 0.5 - a.0, j as f64 + 0.5 - a.1);
            let k = ((ux * dx + uy * dy) / scale).clamp(0., 1.);
            let d = ((ux - k * dx).powi(2) + (uy - k * dy).powi(2)).sqrt();
            if d < r + 0.5 {
                c.paint(i as usize, j as usize, rgb, (r + 0.5 - d).min(1.), false)
            }
        }
    }
}
pub(super) fn draw(
    c: &mut Canvas,
    l: &Overlay,
    x: f64,
    y: f64,
    s: f64,
    t: u32,
    col: [u8; 3],
) -> Result<()> {
    if l.kind == "meter" {
        let u = (t as f64 / (l.type_frames.max(1) as f64)).clamp(0., 1.);
        let u = if l.style == "smooth" { smooth(u) } else { u };
        let w = (s * l.width).max(1.);
        let h = s * l.height * 0.5;
        let (xs, ys) = c.bounds(x + w * u * 0.5, y, w * u * 0.5, h);
        let second = hex(&l.color2)?;
        for i in xs {
            let k = ((i as f64 - x) / w).clamp(0., 1.);
            let rgb = std::array::from_fn(|j| mix(col[j] as f64, second[j] as f64, k) as u8);
            for j in ys.clone() {
                c.paint(i, j, rgb, 1., false)
            }
        }
        return Ok(());
    }
    let r = (l.width * s * 0.5).clamp(0.5, 16.);
    for pair in l.path.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        if t < a.frame {
            break;
        }
        let u = ((t - a.frame) as f64 / (b.frame - a.frame) as f64).min(1.);
        let end = (x + s * mix(a.x, b.x, u), y + s * mix(a.y, b.y, u));
        segment(c, (x + a.x * s, y + a.y * s), end, r, col);
        if t < b.frame {
            break;
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stroke_is_seekable() {
        let l:Overlay=serde_json::from_str(r##"{"id":"p","type":"stroke","start":0,"end":31,"width":3,"path":[{"frame":0,"x":2,"y":2},{"frame":30,"x":32,"y":2}]}"##).unwrap();
        for (frame, expected) in [(30, 255), (3, 0), (30, 255)] {
            let mut b = vec![0; 40 * 6 * 4];
            super::super::draw(&mut b, 40, 6, frame, 30., &l, (0., 0.)).unwrap();
            assert_eq!(b[(2 * 40 + 24) * 4], expected);
        }
    }
}
