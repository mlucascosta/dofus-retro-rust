//! Software compositor: turns a [`Scene`] into an RGBA image. It is the reference of the drawing contract; another
//! shell (graphics card, Bevy...) implements [`Painter`] with the same result.

use crate::resources::PageSource;
use crate::scene::{Drawing, Piece, Scene};
use retro_data::png::Image;

/// Whoever turns the scene into pixels.
pub trait Painter {
    fn draw(&mut self, scene: &Scene, pages: &mut dyn PageSource) -> &Image;
}

/// How the player color goes into the paintable points (marked in the mask). **To be checked against the
/// original**: this is the only place of this rule (`05-figura.md`, "Pintura").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaintRule {
    /// The color replaces the point, keeping the transparency (like changing the color of a whole clip in the original
    /// program).
    Replace,
    /// The color multiplies the point (the old external tools preview).
    Multiply,
}

/// Rule in use.
pub const PAINT_RULE: PaintRule = PaintRule::Replace;

/// Applies color `color` (0xRRGGBB) to point `base` by the rule.
pub fn paint(base: [u8; 4], color: u32, rule: PaintRule) -> [u8; 4] {
    let c = [(color >> 16) as u8, (color >> 8) as u8, color as u8];
    match rule {
        PaintRule::Replace => [c[0], c[1], c[2], base[3]],
        PaintRule::Multiply => [
            (u16::from(base[0]) * u16::from(c[0]) / 255) as u8,
            (u16::from(base[1]) * u16::from(c[1]) / 255) as u8,
            (u16::from(base[2]) * u16::from(c[2]) / 255) as u8,
            base[3],
        ],
    }
}

/// Blends `up` over `low` (normal transparency), with extra opacity `alpha`.
pub fn blend(low: [u8; 4], up: [u8; 4], alpha: f32) -> [u8; 4] {
    let a = f32::from(up[3]) / 255.0 * alpha.clamp(0.0, 1.0);
    if a <= 0.0 {
        return low;
    }
    let b = f32::from(low[3]) / 255.0;
    let outside = a + b * (1.0 - a);
    let channel = |i: usize| {
        let v = (f32::from(up[i]) * a + f32::from(low[i]) * b * (1.0 - a)) / outside.max(1e-6);
        v.round().clamp(0.0, 255.0) as u8
    };
    [channel(0), channel(1), channel(2), (outside * 255.0).round() as u8]
}

/// Software compositor, with the image reused across frames.
pub struct CpuCompositor {
    pub image: Image,
    pub rule: PaintRule,
}

impl Default for CpuCompositor {
    fn default() -> Self {
        CpuCompositor { image: Image::new(1, 1), rule: PAINT_RULE }
    }
}

/// 2 × 2 matrix of the piece: scale, then rotation in quarter turns (clockwise, with y pointing down).
fn matrix(p: &Piece) -> [f32; 4] {
    let (sx, sy) = (p.scale.0 / p.zoom, p.scale.1 / p.zoom);
    // 90° clockwise rotation with y pointing down: (x, y) → (−y, x)
    match p.rotation % 4 {
        0 => [sx, 0.0, 0.0, sy],
        1 => [0.0, -sy, sx, 0.0],
        2 => [-sx, 0.0, 0.0, -sy],
        _ => [0.0, sy, -sx, 0.0],
    }
}

/// Box the piece takes in the scene (x0, y0, x1, y1).
pub fn piece_box(p: &Piece) -> (f32, f32, f32, f32) {
    let m = matrix(p);
    let (l, a) = (p.crop.2 as f32, p.crop.3 as f32);
    let corners = [(0.0, 0.0), (l, 0.0), (0.0, a), (l, a)];
    let mut c = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for (u, v) in corners {
        let (lx, ly) = (u - p.anchor.0, v - p.anchor.1);
        let x = p.x + m[0] * lx + m[1] * ly;
        let y = p.y + m[2] * lx + m[3] * ly;
        c = (c.0.min(x), c.1.min(y), c.2.max(x), c.3.max(y));
    }
    c
}

impl CpuCompositor {
    fn piece(&mut self, p: &Piece, font: &mut dyn PageSource, rule: PaintRule) {
        let keys = font.keys(p.sheet);
        let Some((base, mask)) = font.page(p.sheet, p.page) else { return };
        let m = matrix(p);
        let det = m[0] * m[3] - m[1] * m[2];
        if det.abs() < 1e-9 {
            return;
        }
        let inv = [m[3] / det, -m[1] / det, -m[2] / det, m[0] / det];
        let (x0, y0, x1, y1) = piece_box(p);
        let (lw, lh) = (self.image.width as i64, self.image.height as i64);
        let (cx0, cy0, cx1, cy1) = p.clip.unwrap_or((0.0, 0.0, lw as f32, lh as f32));
        let xi0 = (x0.floor() as i64).max(0).max(cx0.round() as i64);
        let yi0 = (y0.floor() as i64).max(0).max(cy0.round() as i64);
        let xi1 = (x1.ceil() as i64).min(lw).min(cx1.round() as i64);
        let yi1 = (y1.ceil() as i64).min(lh).min(cy1.round() as i64);
        let (rx, ry, rl, ra) = p.crop;
        for py in yi0..yi1 {
            for px in xi0..xi1 {
                // scene point center → sheet point
                let (dx, dy) = (px as f32 + 0.5 - p.x, py as f32 + 0.5 - p.y);
                let u = inv[0] * dx + inv[1] * dy + p.anchor.0;
                let v = inv[2] * dx + inv[3] * dy + p.anchor.1;
                if u < 0.0 || v < 0.0 || u >= rl as f32 || v >= ra as f32 {
                    continue;
                }
                let (sx, sy) = (rx + u as u32, ry + v as u32);
                let Some(mut color) = base.point(sx, sy) else { continue };
                if color[3] == 0 {
                    continue;
                }
                if let (Some(colors), Some(mask)) = (&p.colors, mask) {
                    if let Some(k) = mask.point(sx, sy) {
                        if k[3] >= 128 {
                            let slot = keys
                                .iter()
                                .map(|(c, ch)| {
                                    ((0..3).map(|i| (i32::from(ch[i]) - i32::from(k[i])).pow(2)).sum::<i32>(), *c)
                                })
                                .filter(|(d, _)| *d < 96 * 96)
                                .min()
                                .map(|(_, c)| c);
                            if let Some(Some(c)) = slot.and_then(|c| colors.get(usize::from(c).wrapping_sub(1))) {
                                color = paint(color, *c, rule);
                            }
                        }
                    }
                }
                if let Some(k) = p.key {
                    if crate::scene::is_key(color) {
                        color = crate::scene::paint_key(color, k);
                    }
                }
                if let Some(t) = p.tone {
                    color = crate::scene::paint_tone(color, t);
                }
                if let Some(t) = &p.tint {
                    color = t.apply(color);
                }
                let i = ((py * lw + px) * 4) as usize;
                let low = [self.image.rgba[i], self.image.rgba[i + 1], self.image.rgba[i + 2], self.image.rgba[i + 3]];
                self.image.rgba[i..i + 4].copy_from_slice(&blend(low, color, p.alpha));
            }
        }
    }

    fn rect(&mut self, x: f32, y: f32, l: f32, a: f32, color: [u8; 4]) {
        let (lw, lh) = (self.image.width as i64, self.image.height as i64);
        for py in (y.round() as i64).max(0)..((y + a).round() as i64).min(lh) {
            for px in (x.round() as i64).max(0)..((x + l).round() as i64).min(lw) {
                let i = ((py * lw + px) * 4) as usize;
                let low = [self.image.rgba[i], self.image.rgba[i + 1], self.image.rgba[i + 2], self.image.rgba[i + 3]];
                self.image.rgba[i..i + 4].copy_from_slice(&blend(low, color, 1.0));
            }
        }
    }

    /// Text of a pack font inside a box; the bitmap font when the source has no such font.
    #[allow(clippy::too_many_arguments)]
    fn label(
        &mut self,
        (x, y, w, h): (f32, f32, f32, f32),
        t: &str,
        color: [u8; 4],
        align: u8,
        face: &str,
        size: u16,
        pages: &mut dyn PageSource,
    ) {
        let start = |tw: f32| match align {
            1 => x + (w - tw) / 2.0,
            2 => x + w - tw - 2.0,
            _ => x + 2.0,
        };
        // a text wider than its box (life with four digits in a small counter) takes the largest size that fits,
        // down to 60%; when none does, the box size stays
        let size = fit_size(size, w, |s| pages.font(face, s).map(|a| a.width(t)));
        let Some(atlas) = pages.font(face, size) else {
            let tw = crate::font::width(t);
            self.text(start(tw), y + ((h - 8.0) / 2.0).max(0.0), t, color, 1);
            return;
        };
        let mut pen = start(atlas.width(t)).round();
        let top = (y + ((h - atlas.line) / 2.0).max(0.0)).round();
        let (lw, lh) = (self.image.width as i64, self.image.height as i64);
        for c in t.chars() {
            let Some(g) = atlas.glyph(c) else { continue };
            for v in 0..g.height {
                for u in 0..g.width {
                    let Some(k) = atlas.page.point(g.x + u, g.y + v) else { continue };
                    if k[3] == 0 {
                        continue;
                    }
                    let (px, py) = ((pen + g.dx) as i64 + i64::from(u), (top + g.dy) as i64 + i64::from(v));
                    if px < 0 || py < 0 || px >= lw || py >= lh {
                        continue;
                    }
                    let i = ((py * lw + px) * 4) as usize;
                    let low =
                        [self.image.rgba[i], self.image.rgba[i + 1], self.image.rgba[i + 2], self.image.rgba[i + 3]];
                    let up = [color[0], color[1], color[2], (u16::from(color[3]) * u16::from(k[3]) / 255) as u8];
                    self.image.rgba[i..i + 4].copy_from_slice(&blend(low, up, 1.0));
                }
            }
            pen += g.advance;
        }
    }

    fn text(&mut self, x: f32, y: f32, t: &str, color: [u8; 4], scale: u32) {
        let e = scale.max(1) as i64;
        let mut cx = x.round() as i64;
        for c in t.chars() {
            if let Some(g) = crate::font::glyph(c) {
                for (line, bits) in g.iter().enumerate() {
                    for column in 0..8 {
                        if bits & (1 << column) != 0 {
                            for k in 0..e * e {
                                let px = cx + column * e + k % e;
                                let py = y.round() as i64 + line as i64 * e + k / e;
                                if px >= 0 && py >= 0 && px < self.image.width as i64 && py < self.image.height as i64 {
                                    self.image.paint(px as u32, py as u32, color);
                                }
                            }
                        }
                    }
                }
            }
            cx += 8 * e;
        }
    }
}

impl Painter for CpuCompositor {
    fn draw(&mut self, scene: &Scene, pages: &mut dyn PageSource) -> &Image {
        if self.image.width != scene.width || self.image.height != scene.height {
            self.image = Image::new(scene.width.max(1), scene.height.max(1));
        }
        for p in self.image.rgba.chunks_exact_mut(4) {
            p.copy_from_slice(&scene.background);
        }
        let rule = self.rule;
        for (_, d) in scene.items() {
            match d {
                Drawing::Piece(p) => self.piece(p, pages, rule),
                Drawing::Rect { x, y, width, height, color } => self.rect(*x, *y, *width, *height, *color),
                Drawing::Text { x, y, text, color, scale } => self.text(*x, *y, text, *color, *scale),
                Drawing::Label { rect, text, color, align, face, size } => {
                    self.label(*rect, text, *color, *align, face, *size, pages);
                }
            }
        }
        &self.image
    }
}

/// The font size a label uses: `size` when the text fits in `width` (or the width is unknown), else the largest
/// smaller size, down to 60% of it, whose text fits; `size` again when none does.
pub fn fit_size(size: u16, width: f32, text_width: impl FnMut(u16) -> Option<f32>) -> u16 {
    let mut text_width = text_width;
    let fits = |w: Option<f32>| w.is_some_and(|w| w <= width);
    match text_width(size) {
        Some(w) if w > width && width > 0.0 => {
            let floor = (u32::from(size) * 6).div_ceil(10) as u16;
            (floor..size).rev().find(|s| fits(text_width(*s))).unwrap_or(size)
        }
        _ => size,
    }
}
