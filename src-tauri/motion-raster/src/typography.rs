//! Windows grayscale glyph coverage. Cache the rendered mask, not a path to a font.
use super::*;
struct Glyphs {
    w: usize,
    h: usize,
    alpha: Vec<u8>,
    digest: String,
}
type Entry = ((String, i32, u8), Arc<Glyphs>);
static FONTS: Mutex<VecDeque<Entry>> = Mutex::new(VecDeque::new());

#[cfg(not(windows))]
fn raster(_: &str, _: i32, _: u8) -> Result<Glyphs> {
    anyhow::bail!("Windows text rendering is required")
}

#[cfg(windows)]
fn raster(text: &str, px: i32, style: u8) -> Result<Glyphs> {
    use std::ptr::null_mut;
    use windows_sys::Win32::{Foundation::SIZE, Graphics::Gdi::*};
    // A memory DC is thread-local for the entire call. Destroy it before deleting
    // its selected font and bitmap, including every early-return path.
    struct Handles(HDC, HFONT, HBITMAP);
    impl Drop for Handles {
        fn drop(&mut self) {
            unsafe {
                if !self.0.is_null() {
                    DeleteDC(self.0);
                }
                if !self.1.is_null() {
                    DeleteObject(self.1);
                }
                if !self.2.is_null() {
                    DeleteObject(self.2);
                }
            }
        }
    }
    let (name, weight, italic) = match style {
        1 => ("Segoe UI Black", 900, 0),
        2 => ("Georgia", 400, 1),
        3 => ("Microsoft YaHei", 700, 0),
        _ => ("Source Han Sans SC Medium", 400, 0),
    };
    let face: Vec<u16> = name.encode_utf16().chain([0]).collect();
    let string: Vec<u16> = text.encode_utf16().collect();
    ensure!(
        !string.is_empty() && string.len() <= 240 && (8..=420).contains(&px),
        "Invalid text run"
    );
    // SAFETY: GDI receives live UTF-16 buffers and a checked top-down DIB. GdiFlush
    // completes pending drawing before the bitmap is read. No handles escape.
    unsafe {
        let mut owner = Handles(CreateCompatibleDC(null_mut()), null_mut(), null_mut());
        let dc = owner.0;
        ensure!(!dc.is_null(), "CreateCompatibleDC failed");
        owner.1 = CreateFontW(
            -px,
            0,
            0,
            0,
            weight,
            italic,
            0,
            0,
            DEFAULT_CHARSET as _,
            0,
            0,
            ANTIALIASED_QUALITY as _,
            0,
            face.as_ptr(),
        );
        ensure!(
            !owner.1.is_null() && !SelectObject(dc, owner.1).is_null(),
            "Font selection failed"
        );
        let mut size = SIZE::default();
        ensure!(
            GetTextExtentPoint32W(dc, string.as_ptr(), string.len() as i32, &mut size) != 0,
            "Could not measure text"
        );
        let (w, h) = ((size.cx + 2 * px) as usize, (size.cy + px) as usize);
        ensure!(
            w <= 65536 && h <= 2048 && w * h <= 16_000_000,
            "Text run too large, reduce size"
        );
        let mut info = BITMAPINFO::default();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w as i32,
            biHeight: -(h as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..Default::default()
        };
        let mut ptr = null_mut();
        owner.2 = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut ptr, null_mut(), 0);
        ensure!(
            !owner.2.is_null() && !ptr.is_null() && !SelectObject(dc, owner.2).is_null(),
            "Glyph allocation failed"
        );
        std::ptr::write_bytes(ptr.cast::<u8>(), 0, w * h * 4);
        SetTextColor(dc, 0x00ffffff);
        SetBkMode(dc, TRANSPARENT as _);
        ensure!(
            TextOutW(dc, px, px / 2, string.as_ptr(), string.len() as i32) != 0 && GdiFlush() != 0,
            "Glyph rendering failed"
        );
        let bmp = std::slice::from_raw_parts(ptr.cast::<u8>(), w * h * 4);
        let (mut l, mut r, mut top, mut bottom) = (w, 0, h, 0);
        for (q, a) in bmp.chunks_exact(4).enumerate() {
            if a[1] != 0 {
                l = l.min(q % w);
                r = r.max(q % w + 1);
                top = top.min(q / w);
                bottom = bottom.max(q / w + 1)
            }
        }
        ensure!(r > l && bottom > top, "Empty glyph mask");
        let mut alpha = Vec::with_capacity((r - l) * (bottom - top));
        for j in top..bottom {
            for i in l..r {
                alpha.push(bmp[4 * (j * w + i) + 1]);
            }
        }
        let digest = format!("{}x{}-{}", r - l, bottom - top, super::digest(&alpha));
        Ok(Glyphs {
            w: r - l,
            h: bottom - top,
            alpha,
            digest,
        })
    }
}
fn mask(text: &str, size: f64, style: u8) -> Result<Arc<Glyphs>> {
    let key = (text.into(), size.round() as i32, style);
    let mut cache = FONTS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(i) = cache.iter().position(|v| v.0 == key) {
        let entry = cache.remove(i).unwrap();
        let g = entry.1.clone();
        cache.push_front(entry);
        return Ok(g);
    }
    let g = Arc::new(raster(text, key.1, style)?);
    cache.push_front((key, g.clone()));
    while cache.len() > 120
        || cache.iter().map(|v| v.1.alpha.len()).sum::<usize>() > 48 * 1024 * 1024
    {
        cache.pop_back();
    }
    Ok(g)
}
fn runs(l: &Overlay, text: &str) -> Result<Vec<Arc<Glyphs>>> {
    if l.style == "wordmark" {
        let mut words = text.trim().splitn(2, char::is_whitespace);
        let first = words.next().unwrap_or_default();
        let mut result = vec![mask(first, l.size, if first.is_ascii() { 1 } else { 3 })?];
        if let Some(second) = words.next().map(str::trim).filter(|v| !v.is_empty()) {
            result.push(mask(
                second,
                l.size * 1.04,
                if second.is_ascii() { 2 } else { 3 },
            )?);
        }
        return Ok(result);
    }
    Ok(vec![mask(
        text,
        l.size,
        if matches!(l.style.as_str(), "metal" | "gradient" | "bold") {
            3
        } else {
            0
        },
    )?])
}
pub(super) fn digest(l: &Overlay) -> Result<String> {
    Ok(runs(l, &l.text)?
        .iter()
        .map(|m| m.digest.as_str())
        .collect::<Vec<_>>()
        .join("/"))
}
fn interpolate(a: [u8; 3], b: [u8; 3], p: f64) -> [u8; 3] {
    std::array::from_fn(|i| mix(a[i] as f64, b[i] as f64, p.clamp(0., 1.)) as u8)
}
fn silver(q: f64, warm: bool) -> [u8; 3] {
    let tone = if warm {
        [255, 188, 166]
    } else {
        [132, 187, 252]
    };
    let tint = if warm {
        [255, 236, 226]
    } else {
        [227, 240, 255]
    };
    let v = q.clamp(0., 1.);
    let a = 0.70 * (-((v - 0.31) * 12.).powi(2)).exp()
        + 0.92 * (-((v - 0.477) * 33.).powi(2)).exp()
        + 0.8 * (-((v - 0.94) * 14.).powi(2)).exp();
    let shine =
        0.96 * (-((v - 0.512) * 44.).powi(2)).exp() + 0.82 * (-((v - 0.16) * 12.).powi(2)).exp();
    interpolate(interpolate(tint, tone, a), [255; 3], shine)
}
pub(super) fn draw(c: &mut Canvas, l: &Overlay, x: f64, y: f64, scale: f64, t: u32) -> Result<()> {
    let txt = if l.type_frames > 0 {
        l.text
            .chars()
            .take((l.text.chars().count() * (t as usize + 1) / l.type_frames as usize).min(120))
            .collect::<String>()
    } else {
        l.text.clone()
    };
    if txt.trim().is_empty() {
        return Ok(());
    }
    let word = l.style == "wordmark";
    let runs = runs(l, &txt)?;
    let gap = if runs.len() > 1 { l.size * 0.187 } else { 0. };
    let full = runs.iter().map(|m| m.w).sum::<usize>() as f64 + gap;
    let zoom = scale.min(l.max_width / full);
    let mut x0 = x - 0.5 * full * zoom;
    let base = c.opacity;
    for (idx, m) in runs.into_iter().enumerate() {
        let w = m.w as f64 * zoom;
        let h = m.h as f64 * zoom;
        let pr = t as f64 / 30. * 1.46;
        let a = if !word {
            1.
        } else if idx == 0 {
            out(pr * 1.9)
        } else {
            out((pr - 0.125) * 1.49)
        };
        c.opacity = base * a;
        let cy = y + if word {
            74. * (1. - a) + if idx == 1 { 18. } else { 0. }
        } else {
            0.
        };
        let y0 = cy - h * 0.5;
        let (xs, ys) = c.bounds(x0 + w * 0.5, cy, w * 0.5, h * 0.5);
        let cold = hex(&l.color)?;
        let warm = hex(&l.color2)?;
        let sheen = if word {
            (pr * 1.09 - if idx == 1 { 0.72 } else { 0.05 }) * 0.60 - 0.04
        } else {
            pr * 0.48
        };
        let shimmer = word || l.style == "metal";
        let halo = if idx == 1 {
            [255, 140, 109]
        } else {
            [79, 158, 255]
        };
        if shimmer {
            c.bloom(x0 + w * 0.5, cy, w * 0.71, h * 1.05, halo, 0.075 * l.glow);
        }
        for j in ys {
            let v = ((j as f64 + 0.5 - y0) / zoom - 0.5).clamp(0., (m.h - 1) as f64);
            let r = (v as usize) * m.w;
            let b = (r + m.w).min((m.h - 1) * m.w);
            for i in xs.clone() {
                let u = ((i as f64 + 0.5 - x0) / zoom - 0.5).clamp(0., (m.w - 1) as f64);
                let p = u as usize;
                let k = (p + 1).min(m.w - 1);
                let sample = |row| mix(m.alpha[row + p] as f64, m.alpha[row + k] as f64, u.fract());
                let coverage = mix(sample(r), sample(b), v.fract()) / 255.;
                if coverage <= 0. {
                    continue;
                }
                let ratio = u / m.w as f64;
                let ny = v / m.h as f64;
                let rgb = if shimmer {
                    let col = silver(
                        0.5 + 0.575 * (ratio - sheen.clamp(0., 1.)) + 0.041 * (ny - 0.5),
                        idx == 1,
                    );
                    std::array::from_fn(|n| ((col[n] as u16 * cold[n] as u16) / 255) as u8)
                } else if l.style == "gradient" {
                    interpolate(cold, warm, ratio * 0.89 + ny * 0.11)
                } else {
                    cold
                };
                if shimmer && j + 2 < c.h {
                    c.paint(
                        i,
                        j + 2,
                        if word { halo } else { [12, 24, 41] },
                        0.55 * coverage,
                        false,
                    )
                }
                c.paint(i, j, rgb, coverage, false);
            }
        }
        if word {
            c.bloom(
                x0 + w * sheen.clamp(0., 1.),
                cy - 12.,
                l.size,
                l.size * 0.8,
                halo,
                0.08 * l.glow,
            )
        }
        x0 += w + gap * zoom;
    }
    Ok(())
}
