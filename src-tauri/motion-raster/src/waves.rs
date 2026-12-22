//! The tip is the evaluated follow target, never another keyframe track.
use super::*;
use std::f64::consts::PI;

// Normalise the original ribbon geometry while keeping its tip at the live
// driver position. Cropping a 1920-wide path cuts the second crossing off.
struct RibbonSpace {
    left: f64,
    span: f64,
    baseline: f64,
}
impl RibbonSpace {
    fn new(w: usize, h: usize) -> Self {
        let sx = w as f64 / 1920.;
        Self {
            left: 75. * sx,
            span: 2075. * sx,
            baseline: h as f64 * 843. / 1080.,
        }
    }
    fn u(&self, x: f64) -> f64 {
        (x + self.left) / self.span
    }
    fn pixel(&self, u: f64) -> f64 {
        u * self.span - self.left
    }
    fn center(&self, branch: usize, u: f64, tail: f64, y: f64, phase: f64, amp: f64) -> (f64, f64) {
        let b = branch as f64;
        let angle = 3.52 * PI * u + phase;
        let envelope = smooth((tail - u) * 8.);
        let swing = (angle + b * 0.36).sin()
            * (amp * (1. + 0.36765 * (8.2 * u + phase * 1.2).cos()))
            * (1. - 1.99 * b);
        let base = self.baseline
            + 17. * (7.6 * u + phase * 1.27).sin()
            + swing
            + 9. * (1.5 * angle + b * 2.4).sin();
        (
            mix(y, base, envelope),
            envelope * (17. + 9. * (angle * 1.88 + b + phase).sin()),
        )
    }
}

pub(super) fn draw(c: &mut Canvas, l: &Overlay, x: f64, y: f64, t: f64) -> Result<()> {
    if x < 0. {
        return Ok(());
    }
    let space = RibbonSpace::new(c.w, c.h);
    let tail = space.u(x);
    let phase = (t + l.start as f64 / 30. - 2.15) * 1.91;
    let n = ((x + 0.5) as usize).min(c.w);
    for (branch, color) in [hex(&l.color)?, hex(&l.color2)?].into_iter().enumerate() {
        for i in 0..n {
            let u = space.u(i as f64 + 0.5);
            let (cy, spread) = space.center(branch, u, tail, y, phase, l.amplitude);
            let slope = space
                .center(branch, u - 1. / space.span, tail, y, phase, l.amplitude)
                .0
                - cy;
            let thick = (1. + slope * slope).sqrt().min(9.);
            let core = if branch == 0 {
                [182, 255, 255]
            } else {
                [255, 236, 182]
            };
            let pulse = (u * 8.2 + phase * 1.4).sin() * 0.5 + 0.5;
            let edge = if branch == 0 {
                [16, (100. + 78. * pulse) as u8, 255]
            } else {
                [255, (49. + 59. * pulse) as u8, 38]
            };
            let half = 98. * thick;
            let fade = smooth((x - i as f64 - 0.5) / 44.);
            let end = ((cy + half).ceil() as usize).min(c.h);
            for j in (cy - half).floor() as usize..end {
                let d = (j as f64 + 0.5 - cy).abs() / thick;
                let halo = (0.42 * (-d / 9.).exp() + 0.14 * (-d / 40.).exp())
                    * (1. - smooth((d - 66.) / 32.));
                c.paint(i, j, color, halo * l.glow * fade, true);
                if d < 3.6 {
                    c.paint(i, j, edge, 3.5 - d, true)
                }
                if d < 2.0 {
                    c.paint(i, j, core, 1.96 - d, true)
                }
            }
            // Filaments converge to a single point independent of tip position.
            let position = u / tail;
            let strip = spread * (0.48 + 0.52 * (8. * position + phase * 0.75).cos());
            for k in 0..22 {
                let z = (k as f64 / 21. - 0.5) * 2.2;
                let thread_y = cy + z * strip;
                let weight = (0.95 + 0.28 * (k as f64 * 1.2).sin()) * thick;
                for j in
                    (thread_y - weight - 1.) as usize..((thread_y + weight + 1.) as usize).min(c.h)
                {
                    let cover = (weight + 0.5 - (j as f64 + 0.5 - thread_y).abs()).clamp(0., 1.);
                    c.paint(i, j, edge, cover * (0.33 - 0.19 * z.abs()), true);
                }
            }
            for z in [-1.13, -0.66, 0.81, 1.04] {
                let sy = cy + z * spread * (1. + 0.45 * (9. * position + phase * 1.35).sin());
                for j in (sy - 1.5) as usize..((sy + 2.) as usize).min(c.h) {
                    c.paint(
                        i,
                        j,
                        edge,
                        0.28 * (1.36 - (j as f64 + 0.5 - sy).abs()).max(0.),
                        true,
                    )
                }
            }
        }
        for i in 0..155 {
            let k = i as f64;
            let u = (k * 0.38872 + t * (0.118 + 0.037 * branch as f64)).fract();
            if u > tail {
                continue;
            }
            let (cy, spread) = space.center(branch, u, tail, y, phase, l.amplitude);
            let rad = 0.87 + (i % 9) as f64 * 0.22;
            c.bloom(
                space.pixel(u),
                cy + spread * 4.3 * (k * 65.38).cos() * (k * 14.133).sin(),
                rad,
                rad,
                if branch == 0 {
                    [138, 207, 255]
                } else {
                    [255, 147, 98]
                },
                0.38 + 0.2 * (k + t * 7.).sin(),
            );
        }
        for j in 0..3 {
            let u = (t * (0.371 - branch as f64 * 0.081) + j as f64 * 0.36432).fract();
            if u > tail - 0.04 {
                continue;
            }
            let (cy, _) = space.center(branch, u, tail, y, phase, l.amplitude);
            let px = space.pixel(u);
            c.bloom(px, cy, 123., 42., color, 0.39 * l.glow);
            c.bloom(px, cy, 63., 2.9, [255, 245, 220], 0.65 * l.glow)
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_tips_are_bound() {
        for (w, h) in [(1920, 1080), (1080, 1440), (810, 1080)] {
            let space = RibbonSpace::new(w, h);
            assert!((space.u(w as f64) - 1995. / 2075.).abs() < 1e-10);
            assert!((space.baseline - h as f64 * 843. / 1080.).abs() < 1e-10);
            for (x, y) in [(1300., 895.366), (1712., 706.), (523., 329.)] {
                let tail = space.u(x);
                assert!((space.pixel(tail) - x).abs() < 1e-8);
                for b in 0..=1 {
                    assert_eq!(space.center(b, tail, tail, y, 1.18, 68.), (y, 0.));
                }
            }
        }
    }
}
