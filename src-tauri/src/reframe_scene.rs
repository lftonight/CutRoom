//! Geometry-only motion scene reflow. Work in authored pixels and keep source-space
//! data (PNG growth seeds, fingerprints, time and easing) entirely untouched.
use crate::{
    model::MediaAsset,
    motion_graphics::Overlay,
    motion_scene::{self, Scene},
};
use anyhow::{ensure, Result};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug)]
struct Rect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

impl Rect {
    fn centered(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self {
            x: x - w / 2.,
            y: y - h / 2.,
            w,
            h,
        }
    }
    fn cx(self) -> f64 {
        self.x + self.w / 2.
    }
    fn cy(self) -> f64 {
        self.y + self.h / 2.
    }
    fn right(self) -> f64 {
        self.x + self.w
    }
    fn bottom(self) -> f64 {
        self.y + self.h
    }
    fn union(self, b: Rect) -> Rect {
        let (x, y) = (self.x.min(b.x), self.y.min(b.y));
        Self {
            x,
            y,
            w: self.right().max(b.right()) - x,
            h: self.bottom().max(b.bottom()) - y,
        }
    }
    fn intersect(self, b: Rect) -> Option<Rect> {
        let (x, y) = (self.x.max(b.x), self.y.max(b.y));
        let (w, h) = (
            self.right().min(b.right()) - x,
            self.bottom().min(b.bottom()) - y,
        );
        (w > 0. && h > 0.).then_some(Self { x, y, w, h })
    }
    fn inset(self, x: f64, y: f64) -> Self {
        Self::centered(
            self.cx(),
            self.cy(),
            self.w * (1. - 2. * x),
            self.h * (1. - 2. * y),
        )
    }
    fn segment(self, start: f64, end: f64) -> Self {
        Self {
            y: self.y + start * self.h,
            h: (end - start) * self.h,
            ..self
        }
    }
    fn fit(self, target: Self) -> Map {
        let z = (target.w / self.w.max(1.)).min(target.h / self.h.max(1.));
        Map::new(self.cx(), self.cy(), target.cx(), target.cy(), z)
    }
}

#[derive(Clone, Copy)]
struct Map {
    x: f64,
    y: f64,
    z: f64,
}
impl Map {
    fn new(x: f64, y: f64, nx: f64, ny: f64, z: f64) -> Self {
        Self {
            x: nx - x * z,
            y: ny - y * z,
            z,
        }
    }
    fn x(self, x: f64) -> f64 {
        self.x + self.z * x
    }
    fn y(self, y: f64) -> f64 {
        self.y + self.z * y
    }
    fn apply(self, l: &mut Overlay) {
        let z = self.z;
        // Animated paths are offsets; stroke paths are relative to the stroke origin.
        // A follower already receives the anchor translation at render time.
        let pos = if l.follow.is_empty() {
            self
        } else {
            Self { x: 0., y: 0., z }
        };
        l.x = pos.x(l.x);
        l.y = pos.y(l.y);
        if let Some(x) = &mut l.to_x {
            *x = pos.x(*x)
        }
        if let Some(y) = &mut l.to_y {
            *y = pos.y(*y)
        }
        for p in &mut l.path {
            p.x *= z;
            p.y *= z
        }
        if let Some(m) = &mut l.mask {
            m.x = self.x(m.x);
            m.y = self.y(m.y);
            m.width *= z;
            m.height *= z;
            m.feather *= z;
        }
        match l.kind.as_str() {
            "text" => {
                // Keep font metrics stable. Rasterization fits the glyph run into max_width.
                l.max_width = (l.max_width * z).clamp(1., 16384.);
                let size = (l.size * z).clamp(8., 400.);
                scale(l, l.size * z / size);
                l.size = size;
            }
            "pointer" => scale(l, z),
            "image" if l.width == 0. => scale(l, z),
            "iris" => l.radius *= z,
            _ => {
                l.width *= z;
                l.height *= z;
                l.radius *= z;
            }
        }
    }
}

fn scale(l: &mut Overlay, s: f64) {
    l.scale = (l.scale * s).clamp(0.001, 128.);
    if let Some(z) = &mut l.to_scale {
        *z = (*z * s).clamp(0.001, 128.)
    }
}

fn overlaps(a: &Overlay, b: &Overlay) -> u32 {
    a.end.min(b.end).saturating_sub(a.start.max(b.start))
}
fn simultaneous(a: &Overlay, b: &Overlay) -> bool {
    overlaps(a, b) * 3 >= (a.end - a.start).min(b.end - b.start)
}
fn abs_path(l: &Overlay, last: bool) -> (f64, f64) {
    let p = if last { l.path.last() } else { l.path.first() };
    let z = if l.kind == "stroke" { l.scale } else { 1. };
    let (x, y) = if last {
        (l.to_x.unwrap_or(l.x), l.to_y.unwrap_or(l.y))
    } else {
        (l.x, l.y)
    };
    p.map(|v| (x + v.x * z, y + v.y * z)).unwrap_or((x, y))
}
fn text_width(l: &Overlay) -> f64 {
    // Conservative advances without requiring font installation to plan a layout.
    let em = l
        .text
        .chars()
        .map(|ch| {
            if ch == ' ' {
                0.32
            } else if ch.is_ascii() {
                0.63
            } else {
                1.
            }
        })
        .sum::<f64>();
    (em * l.size * l.scale).min(l.max_width)
}

struct Plan<'a> {
    src: Rect,
    dst: Rect,
    layers: &'a [Overlay],
    bounds: Vec<Rect>,
    maps: Vec<Map>,
    regions: Vec<Option<Rect>>,
    anchors: Vec<(u32, u32, f64, Map)>,
}

impl<'a> Plan<'a> {
    fn new(s: &'a Scene, w: u32, h: u32, assets: &[MediaAsset]) -> Self {
        let src = Rect {
            x: 0.,
            y: 0.,
            w: s.width as f64,
            h: s.height as f64,
        };
        let dst = Rect {
            x: 0.,
            y: 0.,
            w: w as f64,
            h: h as f64,
        };
        let info: HashMap<_, _> = assets.iter().map(|a| (a.id.as_str(), a)).collect();
        let bounds = s
            .overlays
            .iter()
            .map(|l| {
                let (w, h) = match l.kind.as_str() {
                    "image" => {
                        let (iw, ih) = info
                            .get(l.asset_id.as_str())
                            .map(|a| (a.width.max(1) as f64, a.height.max(1) as f64))
                            .unwrap_or((l.width.max(1.), l.height.max(1.)));
                        let w = if l.width > 0. { l.width } else { iw };
                        (w, w * ih / iw)
                    }
                    "text" => (text_width(l) / l.scale, l.size * 1.1),
                    _ => (l.width, l.height),
                };
                let (x, y) = abs_path(l, false);
                let mut area = Rect::centered(x, y, w * l.scale, h * l.scale);
                if let Some(m) = &l.mask {
                    let edges = Rect {
                        x: m.x,
                        y: m.y,
                        w: m.width,
                        h: m.height,
                    };
                    area = area.intersect(edges).unwrap_or(area);
                }
                area
            })
            .collect();
        let n = s.overlays.len();
        Self {
            src,
            dst,
            layers: &s.overlays,
            bounds,
            maps: vec![src.fit(dst); n],
            regions: vec![None; n],
            anchors: Vec::new(),
        }
    }
    fn box_of(&self, set: &[usize]) -> Rect {
        set.iter()
            .map(|i| self.bounds[*i])
            .reduce(Rect::union)
            .unwrap_or(self.src)
    }
    fn is_plate(&self, i: usize) -> bool {
        let l = &self.layers[i];
        let b = self.bounds[i];
        l.kind == "image"
            && l.mask.is_none()
            && b.w >= self.src.w * 0.92
            && b.h >= self.src.h * 0.88
            && (b.cx() - self.src.cx()).abs() < 0.1 * self.src.w
            && (b.cy() - self.src.cy()).abs() < 0.12 * self.src.h
    }
    fn global(&self, i: usize) -> bool {
        let l = &self.layers[i];
        let b = self.bounds[i];
        (l.kind == "meter"
            && b.w >= self.src.w * 0.85
            && (l.y - self.src.cy()).abs() > 0.4 * self.src.h)
            || (l.kind == "panel" && b.w >= self.src.w * 0.97 && b.h >= self.src.h * 0.97)
    }
    fn bind(&mut self, i: usize, m: Map) {
        self.maps[i] = m;
        let l = &self.layers[i];
        if l.kind == "image" {
            self.anchors.push((l.start, l.end, self.bounds[i].cx(), m));
        }
    }
    // Partition successive compositions by temporal overlap. A short crossfade
    // does not make adjacent shots into a two-column split.
    fn compositions(&self) -> Vec<Vec<usize>> {
        let mut groups: Vec<Vec<usize>> = Vec::new();
        let mut rest = Vec::new();
        for (i, l) in self.layers.iter().enumerate() {
            if self.global(i) {
                continue;
            }
            if l.kind != "image" || !l.visible {
                rest.push(i);
                continue;
            }
            let mut connected = vec![i];
            for j in (0..groups.len()).rev() {
                if groups[j].iter().any(|k| {
                    let other = &self.layers[*k];
                    simultaneous(l, other)
                        || (l.mask.is_some()
                            && l.mask == other.mask
                            && self.layers.iter().any(|a| {
                                a.kind == "text" && simultaneous(a, l) && simultaneous(a, other)
                            }))
                }) {
                    connected.extend(groups.remove(j));
                }
            }
            groups.push(connected);
        }
        if groups.is_empty() {
            return vec![rest];
        }
        let images = groups.clone();
        for i in rest {
            let a = &self.layers[i];
            let ix = images
                .iter()
                .enumerate()
                .max_by_key(|(_, g)| {
                    g.iter()
                        .map(|j| {
                            let b = &self.layers[*j];
                            (overlaps(a, b), u32::MAX - a.start.abs_diff(b.start))
                        })
                        .max()
                })
                .unwrap()
                .0;
            groups[ix].push(i)
        }
        groups
    }
    fn is_leader(&self, i: usize, group: &[usize]) -> bool {
        let l = &self.layers[i];
        let b = self.bounds[i];
        if l.kind != "text" {
            return false;
        }
        group.iter().any(|j| {
            let t = &self.layers[*j];
            if t.kind != "stroke" || t.path.len() < 2 || !simultaneous(l, t) {
                return false;
            }
            let (x, y) = abs_path(t, false);
            let dist = (x - l.x).abs() - b.w * 0.5;
            let end = abs_path(t, true);
            (y - l.y).abs() < b.h * 0.35
                && dist >= -0.02 * self.src.w
                && dist < 0.065 * self.src.w
                && (end.0 - x).abs() > 0.045 * self.src.w
        })
    }
    fn composite(&mut self, group: &[usize], scene: &Scene) -> &'static str {
        let (images, others): (Vec<_>, Vec<_>) = group
            .iter()
            .copied()
            .partition(|i| self.layers[*i].kind == "image");
        let (src, dst) = (self.src, self.dst);
        if images.is_empty() {
            let content: Vec<_> = others
                .iter()
                .copied()
                .filter(|i| matches!(self.layers[*i].kind.as_str(), "panel" | "text"))
                .collect();
            // A prompt and a moving target can occupy opposite sides. Fit their
            // complete travel together so two keys never collapse at one edge.
            let mut frame = self.box_of(&content);
            let mut margin = 0.045;
            for key in &scene.layers[0].keys {
                if (0.0..=src.w).contains(&key.x) && (0.0..=src.h).contains(&key.y) {
                    frame = frame.union(Rect::centered(key.x, key.y, 2. * key.rx, 2. * key.ry));
                    margin = 0.08;
                }
            }
            for &i in &others {
                let l = &self.layers[i];
                if !l.visible || !l.follow.is_empty() {
                    continue;
                }
                let z = if l.kind == "stroke" { l.scale } else { 1. };
                for p in &l.path {
                    let (x, y) = (l.x + z * p.x, l.y + z * p.y);
                    if (0.0..=src.w).contains(&x) && (0.0..=src.h).contains(&y) {
                        frame = frame.union(Rect::centered(x, y, 0., 0.));
                    }
                }
            }
            let mut m = frame.fit(dst.inset(margin, 0.09));
            if content.is_empty() {
                m = self.src.fit(dst)
            }
            for i in others {
                self.maps[i] = m
            }
            self.anchors.push((0, u32::MAX, self.src.cx(), m));
            return "controls";
        }
        if let Some(&plate) = images.iter().find(|i| self.is_plate(**i)) {
            let m = Map::new(
                self.src.cx(),
                self.src.cy(),
                dst.cx(),
                dst.cy(),
                (dst.w / self.src.w).max(dst.h / self.src.h),
            );
            self.maps[plate] = m;
            if images.len() > 1 && others.iter().any(|i| self.layers[*i].kind == "panel") {
                // Keep the tool rail visible when a wide screenshot carries editable panels.
                // Crop the opposite side of the screenshot, not its middle.
                let tools_left = others
                    .iter()
                    .filter(|i| self.layers[**i].kind == "panel" && self.layers[**i].x < src.cx())
                    .count()
                    > others.len() / 5;
                let z = (dst.w / src.w).max(dst.h / src.h);
                self.maps[plate] = Map::new(
                    if tools_left { 0. } else { src.w },
                    0.,
                    if tools_left { 0. } else { dst.w },
                    0.,
                    z * 1.08,
                );
                let active: Vec<_> = group
                    .iter()
                    .copied()
                    .filter(|i| {
                        *i != plate && matches!(self.layers[*i].kind.as_str(), "panel" | "image")
                    })
                    .collect();
                let r = self.box_of(&active);
                let content = r.fit(dst.inset(0.015, 0.015));
                for i in group.iter().copied().filter(|i| *i != plate) {
                    self.bind(i, content)
                }
                return "workspace";
            }
            for i in group {
                if self.layers[*i].kind == "text" {
                    self.maps[*i] = self.src.fit(dst);
                    self.maps[*i].y = self.layers[*i].y * (dst.h / self.src.h - self.maps[*i].z);
                } else {
                    self.bind(*i, m)
                }
            }
            return "cover";
        }
        let mut labels = Vec::new();
        let mut head = Vec::new();
        for &i in &others {
            let l = &self.layers[i];
            if self.is_leader(i, group) {
                labels.push(i)
            } else if (matches!(l.kind.as_str(), "panel" | "meter")
                && l.width > 0.01 * self.src.w
                && self.bounds[i].w < 0.90 * self.src.w)
                || l.kind == "text"
            {
                head.push(i)
            }
        }
        let divider = others.iter().find(|&&i| {
            let l = &self.layers[i];
            l.kind == "panel" && l.width < src.w * 0.009 && l.height > 0.6 * src.h
        });
        let mut subheading = Vec::new();
        if let Some(&line) = divider {
            let cut = self.bounds[line].cx();
            let right = self.box_of(&images).cx() > cut;
            head.retain(|&i| {
                if (self.bounds[i].cx() > cut) == right {
                    subheading.push(i);
                    false
                } else {
                    true
                }
            });
        }
        let title = self.box_of(&head);
        let mut split = if head.is_empty() {
            0.
        } else {
            (title.h / title.w.max(1.) * dst.w / dst.h + 0.065).clamp(0.20, 0.40)
        };
        let header = title.fit(dst.segment(0., split).inset(0.06, 0.08));
        if !head.is_empty() {
            for &i in &head {
                self.maps[i] = header
            }
            split = (header.y(title.bottom()) / dst.h + 0.032).min(0.43);
        }
        if let Some(&line) = divider {
            let r = self.bounds[line];
            self.maps[line] = Map::new(r.cx(), r.cy(), dst.cx(), split * dst.h, 0.91 * dst.w / r.h);
            head.push(line);
            for i in subheading {
                let b = self.bounds[i];
                self.maps[i] = b.fit(Rect::centered(
                    0.19 * dst.w,
                    (split + 0.052) * dst.h,
                    0.23 * dst.w,
                    0.04 * dst.h,
                ));
                head.push(i)
            }
        }
        let area = dst.segment(split, 1.);
        let mut panels = Vec::<Vec<usize>>::new();
        for &i in &images {
            let a = self.bounds[i].intersect(self.src).unwrap_or(self.bounds[i]);
            if let Some(p) = panels.iter_mut().find(|p| {
                let b = self.bounds[p[0]]
                    .intersect(self.src)
                    .unwrap_or(self.bounds[p[0]]);
                (a.cx() - b.cx()).abs() < 0.23 * self.src.w
                    || a.intersect(b).is_some_and(|r| r.w > 0.25 * a.w.min(b.w))
            }) {
                p.push(i)
            } else {
                panels.push(vec![i])
            }
        }
        panels.sort_by(|p, q| self.bounds[p[0]].cx().total_cmp(&self.bounds[q[0]].cx()));
        let cols = panels.len();
        let mut center_maps = Vec::new();
        for (j, panel) in panels.iter().enumerate() {
            let width = area.w / cols as f64;
            let slot = Rect {
                x: area.x + j as f64 * width,
                w: width,
                ..area
            };
            let mut source = panel
                .iter()
                .map(|i| {
                    let b = self.bounds[*i];
                    if self.layers[*i].mask.is_some() || b.h > self.src.h * 1.7 {
                        b.intersect(self.src).unwrap_or(b)
                    } else {
                        b
                    }
                })
                .reduce(Rect::union)
                .unwrap();
            let left_labels = labels
                .iter()
                .all(|i| self.layers[*i].x < source.cx() - source.w * 0.18);
            let relabel = cols == 1 && left_labels && !labels.is_empty();
            if cols == 1 && !relabel {
                for l in &labels {
                    source = source.union(self.bounds[*l])
                }
            }
            let target = if relabel {
                Rect {
                    x: slot.x + slot.w * 0.31,
                    w: slot.w * 0.69,
                    ..slot
                }
            } else {
                slot
            };
            let m = source.fit(target.inset(0.03, 0.018));
            for &i in panel {
                self.bind(i, m);
                self.regions[i] = Some(slot)
            }
            if cols == 1 {
                for i in &labels {
                    let b = self.bounds[*i];
                    self.maps[*i] = if relabel {
                        b.fit(Rect::centered(
                            slot.w * 0.165,
                            m.y(b.cy()),
                            slot.w * 0.26,
                            (slot.w * 0.070).min(b.h * m.z * 1.75),
                        ))
                    } else {
                        m
                    }
                }
            }
            center_maps.push((source.cx(), m));
        }
        for &i in &others {
            if head.contains(&i) || (cols == 1 && labels.contains(&i)) {
                continue;
            }
            let l = &self.layers[i];
            let (x, _) = abs_path(l, true);
            let closest = center_maps
                .iter()
                .min_by(|a, b| (a.0 - x).abs().total_cmp(&(b.0 - x).abs()))
                .unwrap()
                .1;
            self.maps[i] = if matches!(l.kind.as_str(), "cursor" | "pointer" | "panel" | "meter")
                && !head.is_empty()
            {
                header
            } else {
                closest
            };
        }
        if cols > 1 {
            "compare"
        } else if !labels.is_empty() {
            "annotated"
        } else {
            "stack"
        }
    }
    // Detect a gallery by distinct settled image centres. Registered plates that
    // share a centre (e.g. image, shadow and mask) never count as separate cells.
    fn gallery(&mut self, result: &mut Scene) -> bool {
        let (src, dst) = (self.src, self.dst);
        let mut cells = Vec::new();
        let mut scatter = Vec::new();
        for (i, l) in self.layers.iter().enumerate() {
            if l.kind != "image" || !l.visible {
                continue;
            }
            let b = self.bounds[i];
            if b.w > src.w * 0.4 || b.h > src.h * 0.7 {
                continue;
            }
            if l.style == "card" && !l.path.is_empty() {
                scatter.push(i)
            } else if l.path.is_empty() && l.to_x.is_none() && l.to_y.is_none() {
                cells.push(i)
            }
        }
        let mut groups = Vec::new();
        for group in [cells, scatter] {
            if group.len() < 4 {
                continue;
            }
            let peak = group
                .iter()
                .map(|&i| {
                    group
                        .iter()
                        .filter(|&&j| self.layers[j].active(self.layers[i].start))
                        .count()
                })
                .max()
                .unwrap();
            if peak < 4 {
                continue;
            }
            if group.iter().enumerate().any(|(j, &i)| {
                group[..j].iter().any(|&k| {
                    let (x, y) = abs_path(&self.layers[i], true);
                    let (a, b) = abs_path(&self.layers[k], true);
                    (x - a).abs() < 0.025 * src.w && (y - b).abs() < 0.025 * src.h
                })
            }) {
                continue;
            }
            groups.push(group);
        }
        if groups.is_empty() {
            return false;
        }
        let mut used = vec![false; self.layers.len()];
        let mut top = src.h;
        let mut bottom = 0_f64;
        let mut first = u32::MAX;
        let cards = groups.iter().any(|g| self.layers[g[0]].style == "card");
        let board = if cards {
            dst.segment(0.15, 0.85)
        } else {
            dst.segment(0.175, 0.75)
        };
        for group in groups {
            let n = group.len();
            let flow = !self.layers[group[0]].path.is_empty();
            let sizes = group
                .iter()
                .map(|i| self.bounds[*i].h / self.bounds[*i].w.max(1.))
                .sum::<f64>()
                / n as f64;
            let ideal =
                ((n as f64 * sizes * board.w / board.h).sqrt().round() as usize).clamp(1, n);
            let columns = ideal.max(2);
            // Keep adjacent equally sized cells together if a short first row avoids splitting them.
            let short = n % columns;
            let gap = |k: usize| {
                let a = self.bounds[group[k - 1]];
                let b = self.bounds[group[k]];
                (a.w - b.w).abs() / a.w.max(1.) + (a.h - b.h).abs() / a.h.max(1.)
            };
            let first_short =
                short > 1 && n - columns == short && gap(short) > gap(columns) + 0.025;
            let rows = n.div_ceil(columns);
            let pitch = board.w / columns as f64;
            let band = board.h / rows as f64;
            let mut matches = Vec::new();
            for (j, &i) in group.iter().enumerate() {
                let l = &self.layers[i];
                let b = self.bounds[i];
                let end = abs_path(l, true);
                let (r, c, count) = if first_short {
                    if j < short {
                        (0, j, short)
                    } else {
                        (1, j - short, columns)
                    }
                } else {
                    (
                        j / columns,
                        j % columns,
                        (n - j / columns * columns).min(columns),
                    )
                };
                let x = board.cx() + (c as f64 - (count as f64 - 1.) / 2.) * pitch;
                let y = board.y + (r as f64 + 0.5) * band;
                first = first.min(l.start);
                top = top.min(end.1 - b.h / 2.);
                bottom = bottom.max(end.1 + b.h / 2.);
                let cell = Rect::centered(
                    x,
                    if flow { y } else { y - band * 0.065 },
                    pitch * 0.80,
                    if flow { band * 0.86 } else { band * 0.75 },
                );
                let z = b.fit(cell).z / l.to_scale.unwrap_or(l.scale) * l.scale;
                let m = Map::new(end.0, end.1, cell.cx(), cell.cy(), z);
                self.maps[i] = m;
                used[i] = true;
                if flow {
                    let layer = &mut result.overlays[i];
                    // Interpolate from the common explosion origin to the new
                    // grid cell, while preserving any curved path residual.
                    let origin = abs_path(l, false);
                    let target = (origin.0 / src.w * dst.w, board.cy());
                    let delta = (target.0 - m.x(origin.0), target.1 - m.y(origin.1));
                    let length = l.path.last().unwrap().frame.max(1) as f64;
                    for p in &mut layer.path {
                        let f = (1. - p.frame as f64 / length) / z;
                        p.x += delta.0 * f;
                        p.y += delta.1 * f;
                    }
                } else {
                    matches.push((i, cell, x, y));
                }
            }
            for (j, a) in self.layers.iter().enumerate() {
                if used[j] {
                    continue;
                }
                for &(i, cell, x, y) in &matches {
                    let b = self.bounds[i];
                    if a.kind == "text"
                        && (a.x - b.cx()).abs() < 0.03 * src.w
                        && a.y >= b.bottom() - 0.035 * src.h
                        && a.y <= b.bottom() + 0.17 * src.h
                        && self.bounds[j].w < src.w * 0.29
                        && simultaneous(a, &self.layers[i])
                    {
                        let rect = Rect::centered(
                            x,
                            y + band * 0.38,
                            pitch * 0.92,
                            (pitch * 0.17).min(band * 0.15),
                        );
                        self.maps[j] = self.bounds[j].fit(rect);
                        bottom = bottom.max(self.bounds[j].bottom());
                        used[j] = true;
                        break;
                    }
                    if a.kind == "image"
                        && a.to_x.is_some()
                        && (abs_path(a, true).0 - b.cx()).abs() < 0.02 * src.w
                    {
                        let from = self.bounds[j];
                        let tx = dst.cx() + (from.cx() - src.cx()) * dst.w / src.w;
                        let m = Map::new(
                            from.cx(),
                            from.cy(),
                            tx,
                            dst.cy(),
                            0.31 * dst.w / from.w.max(1.),
                        );
                        self.maps[j] = m;
                        let layer = &mut result.overlays[j];
                        layer.to_x = Some((cell.cx() - m.x) / m.z);
                        layer.to_y = Some((cell.cy() - m.y) / m.z);
                        layer.to_scale =
                            Some(self.maps[i].z * b.w / (m.z * from.w.max(1.)) * a.scale);
                        used[j] = true;
                        break;
                    }
                }
            }
        }
        let mut head = Vec::new();
        let mut foot = Vec::new();
        let mut lead = Vec::new();
        for (i, l) in self.layers.iter().enumerate() {
            if used[i] || self.global(i) {
                continue;
            }
            let b = self.bounds[i];
            if l.kind == "panel" && b.w > src.w * 0.78 && b.h > src.h * 0.7 {
                let bg = &mut result.overlays[i];
                bg.x = dst.cx();
                bg.y = dst.cy();
                bg.width = dst.w * 0.96;
                bg.height = dst.h * 0.96;
                self.maps[i] = Map {
                    x: 0.,
                    y: 0.,
                    z: 1.,
                };
            } else if l.start < first && (l.kind == "image" || l.end <= first + 12) {
                lead.push(i)
            } else if cards && l.x > src.cx() || l.y >= bottom - 0.025 * src.h {
                foot.push(i)
            } else if l.kind == "stroke" {
                let (_, y) = abs_path(l, false);
                if y < top {
                    head.push(i)
                } else {
                    foot.push(i)
                }
            } else {
                head.push(i)
            }
        }
        for (set, slot) in [
            (lead, dst.segment(0.07, 0.93)),
            (head, dst.segment(0.035, board.y / dst.h - 0.01)),
            (foot, dst.segment(board.bottom() / dst.h + 0.01, 0.965)),
        ] {
            let bounds = set
                .iter()
                .filter(|i| self.layers[**i].kind != "stroke")
                .map(|i| self.bounds[*i])
                .reduce(Rect::union)
                .unwrap_or(src);
            let map = bounds.fit(slot.inset(0.055, 0.06));
            for i in set {
                self.maps[i] = map;
            }
        }
        true
    }

    fn finish(&self, scene: &mut Scene, waves: Option<u32>) {
        let (src, dst) = (self.src, self.dst);
        let (sx, sy) = (dst.w / src.w, dst.h / src.h);
        let fallback = src.fit(dst);
        for (i, l) in scene.overlays.iter_mut().enumerate() {
            if self.global(i) {
                l.x *= sx;
                l.y *= sy;
                l.width *= sx;
                l.height *= if l.kind == "meter" { sx.min(sy) } else { sy };
                continue;
            }
            let original = self.bounds[i];
            if l.kind == "panel"
                && original.w >= 0.90 * src.w
                && original.h >= 0.70 * src.h
                && self
                    .layers
                    .iter()
                    .any(|p| p.kind == "image" && simultaneous(p, l))
            {
                l.x = dst.cx();
                l.y = dst.cy();
                l.width = dst.w * 0.96 / l.scale;
                l.height = dst.h * 0.975 / l.scale;
                continue;
            }
            let m = self.maps[i];
            m.apply(l);
            if l.kind == "panel" && original.w < src.w * 0.009 && original.h > src.h * 0.6 {
                std::mem::swap(&mut l.width, &mut l.height);
            }
            if l.kind == "stroke" && self.layers[i].path.len() >= 2 && l.follow.is_empty() {
                let a = &self.layers[i];
                let (x, y) = abs_path(a, false);
                let (x2, _) = abs_path(a, true);
                // Reattach the labelled end of a leader without moving the image end.
                if x2 - x > src.w * 0.045 {
                    for (j, label) in self.layers.iter().enumerate() {
                        if label.kind != "text" || !simultaneous(label, a) {
                            continue;
                        }
                        let b = self.bounds[j];
                        if (b.cy() - y).abs() < 0.35 * b.h
                            && (b.right() - x).abs() < 0.065 * src.w
                            && (self.maps[j].y(b.cy()) - m.y(y)).abs() < 0.025 * dst.h
                        {
                            let nx = self.maps[j].x(b.right()) + dst.w * 0.018;
                            let tx = (nx - l.x) / l.scale;
                            if l.path.len() > 2
                                && (l.path[1].y - l.path[0].y).abs() < 1.
                                && l.path[1].x <= tx
                            {
                                l.path[1].x = tx + (l.path.last().unwrap().x - tx) * 0.22;
                            }
                            l.path[0].x = tx;
                            break;
                        }
                    }
                }
            }
            if let Some(rect) = self.regions[i] {
                let b = self.bounds[i];
                let clipped = l.mask.is_some()
                    || m.y(b.y) < rect.y - 0.5
                    || m.x(b.x) < rect.x - 0.5
                    || m.x(b.right()) > rect.right() + 0.5;
                if clipped && !l.mask.as_ref().is_some_and(|mask| mask.ellipse) {
                    let edges = Rect {
                        x: rect.x - 4.,
                        y: rect.y,
                        w: rect.w + 8.,
                        h: rect.h + dst.h * 0.2,
                    };
                    if let Some(mask) = &mut l.mask {
                        let orig = Rect {
                            x: mask.x,
                            y: mask.y,
                            w: mask.width,
                            h: mask.height,
                        };
                        if let Some(trim) = orig.intersect(edges) {
                            mask.x = trim.x;
                            mask.y = trim.y;
                            mask.width = trim.w;
                            mask.height = trim.h;
                            mask.feather = mask.feather.min(0.07 * dst.w);
                        }
                    } else {
                        l.mask = Some(motion_raster::Mask {
                            x: edges.x,
                            y: edges.y,
                            width: edges.w,
                            height: edges.h,
                            feather: dst.w * 0.035,
                            ellipse: false,
                        });
                    }
                }
            }
            if l.kind == "iris" {
                let fraction = self.layers[i].radius / src.w.hypot(src.h);
                l.radius = fraction * dst.w.hypot(dst.h);
            }
        }
        for k in &mut scene.layers[0].keys {
            let mut m = self
                .anchors
                .iter()
                .filter(|(start, end, _, _)| *start <= k.frame && k.frame < *end)
                .min_by(|a, b| (a.2 - k.x).abs().total_cmp(&(b.2 - k.x).abs()))
                .map_or(fallback, |a| a.3);
            if waves.is_some_and(|start| k.frame >= start)
                || self.layers.is_empty()
                || scene.background_asset_id.is_some()
            {
                m = Map::new(k.x, k.y, k.x * sx, k.y * sy, sx.min(sy));
            }
            if k.x < 0. && k.y < 0. {
                continue;
            }
            let in_shot = k.x >= 0. && k.x <= src.w && k.y >= 0. && k.y <= src.h;
            k.x = m.x(k.x);
            k.y = m.y(k.y);
            if in_shot && waves.is_none() && k.rx < src.w * 0.05 {
                k.x = k.x.clamp(0.08 * dst.w, 0.92 * dst.w);
                k.y = k.y.clamp(0.04 * dst.h, 0.96 * dst.h);
            }
            k.rx *= m.z;
            k.ry *= m.z;
        }
    }
}

/// Return a short strategy label for the project preflight. An invalid result
/// leaves the original scene intact, even for extreme off-canvas keyframes.
pub fn layout(scene: &mut Scene, w: u32, h: u32, assets: &[MediaAsset]) -> Result<String> {
    motion_scene::validate(scene)?;
    ensure!(
        (1..=8192).contains(&w) && (1..=8192).contains(&h) && w * h <= 4096 * 2304,
        "INVALID_DIMENSIONS"
    );
    if scene.width == w && scene.height == h {
        return Ok("native".into());
    }
    let mut result = scene.clone();
    let mut plan = Plan::new(scene, w, h, assets);
    let (src, dst) = (plan.src, plan.dst);
    let waves = scene
        .overlays
        .iter()
        .find(|l| l.kind == "waves")
        .map(|l| l.start);
    let strategy = if let Some(start) = waves {
        let (sx, sy) = (dst.w / src.w, dst.h / src.h);
        let cover = Map::new(src.cx(), src.cy(), dst.cx(), dst.cy(), sx.max(sy));
        let mut cover_end = 0;
        for (i, l) in plan.layers.iter().enumerate() {
            if plan.is_plate(i) {
                cover_end = l.end;
                plan.maps[i] = cover;
            } else if l.start >= start.saturating_sub(8) || (l.kind == "text" && cover_end > 0) {
                let z = if l.kind == "text" && l.size < src.h * 0.10 {
                    (dst.w * 0.84 / text_width(l).max(1.)).min(2.8 * sx)
                } else {
                    sx
                };
                plan.maps[i] = Map::new(src.cx(), l.y, dst.cx(), l.y * sy, z);
            } else {
                plan.maps[i] = Map::new(src.cx(), src.cy(), dst.cx(), dst.cy(), sx.max(sy * 0.72));
            }
        }
        plan.anchors.push((
            0,
            start,
            src.cx(),
            if cover_end > 0 {
                cover
            } else {
                Map::new(src.cx(), src.cy(), dst.cx(), dst.cy(), sx.max(sy * 0.72))
            },
        ));
        "ribbons"
    } else if plan.gallery(&mut result) {
        "gallery"
    } else {
        let mut mode = "anchor";
        for group in plan.compositions() {
            if !group.is_empty() {
                mode = plan.composite(&group, scene)
            }
        }
        mode
    };
    plan.finish(&mut result, waves);
    result.width = w;
    result.height = h;
    motion_scene::validate(&result)?;
    *scene = result;
    Ok(strategy.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn example(layer: serde_json::Value) -> Overlay {
        let mut spec = json!({"id":"t","type":"text","start":0,"end":30,"text":"Title"});
        for (k, v) in layer.as_object().unwrap() {
            spec[k] = v.clone();
        }
        serde_json::from_value(spec).unwrap()
    }

    #[test]
    fn title_and_image_stack_preserving_annotation_registration() {
        for h in [1440, 1920] {
            let mut scene = motion_scene::template();
            scene.width = 1920;
            scene.height = 1080;
            scene.overlays = vec![
                example(json!({"x":400,"y":410,"size":105})),
                example(
                    json!({"type":"image","assetId":"a","hash":"a".repeat(64),"id":"art","width":480,"height":860,"x":1400,"y":550,"mask":{"x":1160,"y":120,"width":480,"height":860}}),
                ),
                example(
                    json!({"type":"stroke","id":"callout","width":5,"path":[{"frame":0,"x":1380,"y":420},{"frame":10,"x":1400,"y":550}]}),
                ),
            ];
            let original = scene.clone();
            layout(&mut scene, 1080, h, &[]).unwrap();
            let title = &scene.overlays[0];
            let art = &scene.overlays[1];
            assert!(title.y < art.y);
            assert!((art.x - 540.).abs() < 0.1);
            let stroke = &scene.overlays[2];
            let end = abs_path(stroke, true);
            assert!((art.x - end.0).abs() < 0.01 && (art.y - end.1).abs() < 0.01);
            assert_eq!(stroke.path[1].frame, 10);
            assert_eq!(scene.duration_frames, original.duration_frames);
            assert_eq!(scene.overlays[0].text, original.overlays[0].text);
            assert_eq!(layout(&mut scene, 1080, h, &[]).unwrap(), "native");
        }
    }

    #[test]
    fn moving_target_keeps_its_travel_beyond_a_text_panel() {
        let mut scene = motion_scene::template();
        scene.width = 1920;
        scene.height = 1080;
        scene.overlays = vec![example(json!({"x":360,"y":540,"size":72}))];
        for (i, k) in scene.layers[0].keys.iter_mut().enumerate() {
            k.x = if i == 0 { 1200. } else { 1550. };
            k.y = 540.;
            k.rx = 25.;
            k.ry = 25.;
        }
        assert_eq!(layout(&mut scene, 1080, 1920, &[]).unwrap(), "controls");
        let keys = &scene.layers[0].keys;
        assert!(keys[1].x - keys[0].x > 160.);
        assert!(keys[1].x + keys[1].rx < 1080.);
    }

    #[test]
    fn gallery_wraps_and_keeps_caption_pairs() {
        let mut scene = motion_scene::template();
        scene.width = 1920;
        scene.height = 1080;
        scene.overlays.clear();
        for i in 0..6 {
            let x = 210 + i * 300;
            scene.overlays.push(example(json!({"type":"image","assetId":"a","hash":"b".repeat(64),"id":format!("i{i}"),"x":x,"y":450,"width":180,"height":300})));
            scene.overlays.push(example(
                json!({"id":format!("caption{i}"),"x":x,"y":640,"size":36}),
            ));
        }
        assert_eq!(layout(&mut scene, 1080, 1920, &[]).unwrap(), "gallery");
        for pair in scene.overlays.chunks_exact(2) {
            assert!((pair[0].x - pair[1].x).abs() < 0.01);
            assert!(pair[0].y < pair[1].y);
        }
        assert!(scene.overlays[0].y < scene.overlays[10].y);
    }

    #[test]
    fn failure_is_atomic() {
        let mut scene = motion_scene::template();
        let original = scene.clone();
        assert!(layout(&mut scene, 0, 1440, &[]).is_err());
        assert_eq!(scene, original);
    }
}
