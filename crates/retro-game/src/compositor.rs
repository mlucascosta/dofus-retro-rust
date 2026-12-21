//! Software compositor: turns a [`Scene`] into an RGBA image. It is the model of the drawing contract; another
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
    /// The color multiplies the point (the old decryption preview).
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

/// Inverse of the piece matrix (scene offset → sheet offset), none when the piece is flat (drawn as nothing).
fn inverse(p: &Piece) -> Option<[f32; 4]> {
    let m = matrix(p);
    let det = m[0] * m[3] - m[1] * m[2];
    if det.abs() < 1e-9 {
        return None;
    }
    Some([m[3] / det, -m[1] / det, -m[2] / det, m[0] / det])
}

/// The sheet point under scene pixel (px, py) of a piece, none outside its crop.
fn sheet_point(p: &Piece, inv: &[f32; 4], px: i64, py: i64) -> Option<(u32, u32)> {
    let (rx, ry, rl, ra) = p.crop;
    // scene point center → sheet point
    let (dx, dy) = (px as f32 + 0.5 - p.x, py as f32 + 0.5 - p.y);
    let u = inv[0] * dx + inv[1] * dy + p.anchor.0;
    let v = inv[2] * dx + inv[3] * dy + p.anchor.1;
    if u < 0.0 || v < 0.0 || u >= rl as f32 || v >= ra as f32 {
        return None;
    }
    Some((rx + u as u32, ry + v as u32))
}

/// Opacity (0 to 255) of a silhouette at each scene pixel of the box (x0, y0, x1, y1), row by row.
fn silhouette(s: &Piece, font: &mut dyn PageSource, (x0, y0, x1, y1): (i64, i64, i64, i64)) -> Vec<u8> {
    let w = (x1 - x0).max(0);
    let mut out = vec![0; (w * (y1 - y0).max(0)) as usize];
    let (Some(inv), Some((base, _))) = (inverse(s), font.page(s.sheet, s.page)) else { return out };
    for py in y0..y1 {
        for px in x0..x1 {
            if let Some((sx, sy)) = sheet_point(s, &inv, px, py) {
                if let Some(c) = base.point(sx, sy) {
                    out[((py - y0) * w + (px - x0)) as usize] = c[3];
                }
            }
        }
    }
    out
}

impl CpuCompositor {
    fn piece(&mut self, p: &Piece, font: &mut dyn PageSource, rule: PaintRule) {
        let keys = font.keys(p.sheet);
        let Some(inv) = inverse(p) else { return };
        let (x0, y0, x1, y1) = piece_box(p);
        let (lw, lh) = (self.image.width as i64, self.image.height as i64);
        let (cx0, cy0, cx1, cy1) = p.clip.unwrap_or((0.0, 0.0, lw as f32, lh as f32));
        let xi0 = (x0.floor() as i64).max(0).max(cx0.round() as i64);
        let yi0 = (y0.floor() as i64).max(0).max(cy0.round() as i64);
        let xi1 = (x1.ceil() as i64).min(lw).min(cx1.round() as i64);
        let yi1 = (y1.ceil() as i64).min(lh).min(cy1.round() as i64);
        // a masked piece shows only where its silhouette art is opaque
        let shape = p.shape.as_deref().map(|s| silhouette(s, font, (xi0, yi0, xi1, yi1)));
        let w = (xi1 - xi0).max(0);
        let Some((base, mask)) = font.page(p.sheet, p.page) else { return };
        for py in yi0..yi1 {
            for px in xi0..xi1 {
                let Some((sx, sy)) = sheet_point(p, &inv, px, py) else { continue };
                let Some(mut color) = base.point(sx, sy) else { continue };
                if color[3] == 0 {
                    continue;
                }
                if let Some(s) = &shape {
                    let a = s[((py - yi0) * w + (px - xi0)) as usize];
                    if a == 0 {
                        continue;
                    }
                    color[3] = (u32::from(color[3]) * u32::from(a) / 255) as u8;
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
                // the plain texts (names over the map, tooltips, the map name) in the game font when the pack has it;
                // the 8 x 8 bitmap font only without it
                Drawing::Text { x, y, text, color, scale: 1 } if pages.font(TEXT_FACE.0, TEXT_FACE.1).is_some() => {
                    self.label((*x - 2.0, *y, 0.0, 8.0), text, *color, 0, TEXT_FACE.0, TEXT_FACE.1, pages);
                }
                Drawing::Text { x, y, text, color, scale } => self.text(*x, *y, text, *color, *scale),
                Drawing::Label { rect, text, color, align, face, size } => {
                    self.label(*rect, text, *color, *align, face, *size, pages);
                }
            }
        }
        &self.image
    }
}

/// Font of the plain texts of the scene: the game font of the template texts.
const TEXT_FACE: (&str, u16) = crate::template::DEFAULT_FACE;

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resources::{Pages, SheetId};

    /// A sheet of one page, given to the compositor as it is.
    struct OnePage(Pages);

    impl PageSource for OnePage {
        fn page(&mut self, _: SheetId, _: usize) -> Option<&Pages> {
            Some(&self.0)
        }
        fn keys(&self, _: SheetId) -> Vec<(u8, [u8; 3])> {
            Vec::new()
        }
    }

    /// A piece of the page at `crop`, placed over the origin of the scene.
    fn sprite(crop: (u32, u32, u32, u32)) -> Piece {
        Piece {
            sheet: SheetId(0),
            page: 0,
            crop,
            anchor: (0.0, 0.0),
            zoom: 1.0,
            x: 0.0,
            y: 0.0,
            scale: (1.0, 1.0),
            rotation: 0,
            colors: None,
            alpha: 1.0,
            tint: None,
            key: None,
            tone: None,
            clip: None,
            shape: None,
        }
    }

    #[test]
    fn a_silhouette_hides_the_piece_where_its_art_is_transparent() {
        // a 4 × 2 page: a red fill on the left, a silhouette on the right with its bottom-left point transparent
        let mut rgba = vec![0u8; 4 * 2 * 4];
        for y in 0..2usize {
            for x in 0..4usize {
                let c = match (x, y) {
                    (0..=1, _) => [255, 0, 0, 255],
                    (2, 1) => [0, 0, 0, 0],
                    _ => [0, 0, 0, 255],
                };
                rgba[(y * 4 + x) * 4..(y * 4 + x) * 4 + 4].copy_from_slice(&c);
            }
        }
        let page = Image { width: 4, height: 2, rgba };
        let at = |c: &CpuCompositor, x: usize, y: usize| c.image.rgba[(y * 2 + x) * 4..(y * 2 + x) * 4 + 4].to_vec();

        let mut masked = sprite((0, 0, 2, 2));
        masked.shape = Some(Box::new(sprite((2, 0, 2, 2))));
        let mut font = OnePage((page.clone(), None));
        let mut c = CpuCompositor { image: Image { width: 2, height: 2, rgba: vec![0; 16] }, rule: PAINT_RULE };
        c.piece(&masked, &mut font, PAINT_RULE);
        assert_eq!(at(&c, 0, 0), vec![255, 0, 0, 255]);
        assert_eq!(at(&c, 1, 0), vec![255, 0, 0, 255]);
        assert_eq!(at(&c, 1, 1), vec![255, 0, 0, 255]);
        assert_eq!(at(&c, 0, 1)[3], 0, "the transparent point of the silhouette shows nothing");

        // the same piece without the silhouette fills its whole box
        let mut font = OnePage((page, None));
        let mut c = CpuCompositor { image: Image { width: 2, height: 2, rgba: vec![0; 16] }, rule: PAINT_RULE };
        c.piece(&sprite((0, 0, 2, 2)), &mut font, PAINT_RULE);
        assert_eq!(at(&c, 0, 1), vec![255, 0, 0, 255]);
    }
}
