//! Minimal PNG: reads 8-bit-per-channel images (gray, gray+alpha, RGB, RGBA and palette), non-interlaced, which is
//! what the converter writes; and writes RGBA (used by the tests to build synthetic sheets).
//!
//! The result is always 8-bit RGBA, row by row, top to bottom.

use crate::error::DataError;
use std::io::{Read, Write};

const SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";

/// RGBA image in memory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    /// 4 bytes per point (red, green, blue, alpha).
    pub rgba: Vec<u8>,
}

impl Image {
    pub fn new(width: u32, height: u32) -> Self {
        Image { width, height, rgba: vec![0; width as usize * height as usize * 4] }
    }

    pub fn point(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let i = (y as usize * self.width as usize + x as usize) * 4;
        Some([self.rgba[i], self.rgba[i + 1], self.rgba[i + 2], self.rgba[i + 3]])
    }

    pub fn paint(&mut self, x: u32, y: u32, color: [u8; 4]) {
        if x < self.width && y < self.height {
            let i = (y as usize * self.width as usize + x as usize) * 4;
            self.rgba[i..i + 4].copy_from_slice(&color);
        }
    }

    /// Crop (to take a frame out of a sheet page).
    pub fn crop(&self, x: u32, y: u32, width: u32, height: u32) -> Option<Image> {
        if x.checked_add(width)? > self.width || y.checked_add(height)? > self.height {
            return None;
        }
        let mut out = Image::new(width, height);
        for line in 0..height as usize {
            let from = ((y as usize + line) * self.width as usize + x as usize) * 4;
            let to = line * width as usize * 4;
            out.rgba[to..to + width as usize * 4].copy_from_slice(&self.rgba[from..from + width as usize * 4]);
        }
        Some(out)
    }

    /// Box of the points with non-zero alpha: (x0, y0, x1, y1), exclusive end. None if fully transparent.
    pub fn visible_box(&self) -> Option<(u32, u32, u32, u32)> {
        let mut c: Option<(u32, u32, u32, u32)> = None;
        for y in 0..self.height {
            for x in 0..self.width {
                if self.rgba[(y as usize * self.width as usize + x as usize) * 4 + 3] != 0 {
                    c = Some(match c {
                        None => (x, y, x + 1, y + 1),
                        Some((a, b, cc, d)) => (a.min(x), b.min(y), cc.max(x + 1), d.max(y + 1)),
                    });
                }
            }
        }
        c
    }
}

fn error(m: &str) -> DataError {
    DataError::Format(format!("PNG: {m}"))
}

/// Width and height, read from the header (without decoding).
pub fn size(bytes: &[u8]) -> Result<(u32, u32), DataError> {
    if bytes.len() < 24 || &bytes[..8] != SIGNATURE || &bytes[12..16] != b"IHDR" {
        return Err(error("missing signature or header"));
    }
    let n = |i: usize| u32::from_be_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]);
    Ok((n(16), n(20)))
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let (ia, ib, ic) = (i16::from(a), i16::from(b), i16::from(c));
    let p = ia + ib - ic;
    let (pa, pb, pc) = ((p - ia).abs(), (p - ib).abs(), (p - ic).abs());
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

/// Decodes a PNG.
pub fn read(bytes: &[u8]) -> Result<Image, DataError> {
    let (width, height) = size(bytes)?;
    if width == 0 || height == 0 || u64::from(width) * u64::from(height) > 1 << 28 {
        return Err(error("size out of bounds"));
    }
    let (depth, kind, interlaced) = (bytes[24], bytes[25], bytes[28]);
    if depth != 8 {
        return Err(error("only 8 bits per channel"));
    }
    if interlaced != 0 {
        return Err(error("interlacing not supported"));
    }
    let channels = match kind {
        0 => 1,
        2 => 3,
        3 => 1,
        4 => 2,
        6 => 4,
        _ => return Err(error("unknown color type")),
    };
    let mut p = 8;
    let mut data = Vec::new();
    let mut palette: Vec<[u8; 4]> = Vec::new();
    while p + 8 <= bytes.len() {
        let n = u32::from_be_bytes([bytes[p], bytes[p + 1], bytes[p + 2], bytes[p + 3]]) as usize;
        let name = &bytes[p + 4..p + 8];
        let body = bytes.get(p + 8..p + 8 + n).ok_or_else(|| error("truncated chunk"))?;
        match name {
            b"PLTE" => palette = body.chunks_exact(3).map(|c| [c[0], c[1], c[2], 255]).collect(),
            b"tRNS" if kind == 3 => {
                for (i, a) in body.iter().enumerate() {
                    if let Some(c) = palette.get_mut(i) {
                        c[3] = *a;
                    }
                }
            }
            b"IDAT" => data.extend_from_slice(body),
            b"IEND" => break,
            _ => {}
        }
        p += 12 + n;
    }
    let mut raw = Vec::new();
    flate2::read::ZlibDecoder::new(&data[..]).read_to_end(&mut raw).map_err(|e| error(&e.to_string()))?;
    let step = width as usize * channels;
    if raw.len() < (step + 1) * height as usize {
        return Err(error("incomplete image data"));
    }
    let mut lines = vec![0u8; step * height as usize];
    for y in 0..height as usize {
        let filter_kind = raw[y * (step + 1)];
        let input = &raw[y * (step + 1) + 1..(y + 1) * (step + 1)];
        let (before, rest) = lines.split_at_mut(y * step);
        let up: &[u8] = if y == 0 { &[] } else { &before[(y - 1) * step..] };
        let line = &mut rest[..step];
        for i in 0..step {
            let a = if i >= channels { line[i - channels] } else { 0 };
            let b = up.get(i).copied().unwrap_or(0);
            let c = if i >= channels { up.get(i - channels).copied().unwrap_or(0) } else { 0 };
            let x = input[i];
            line[i] = match filter_kind {
                0 => x,
                1 => x.wrapping_add(a),
                2 => x.wrapping_add(b),
                3 => x.wrapping_add(((u16::from(a) + u16::from(b)) / 2) as u8),
                4 => x.wrapping_add(paeth(a, b, c)),
                _ => return Err(error("unknown row filter")),
            };
        }
    }
    let mut img = Image::new(width, height);
    for (i, px) in img.rgba.chunks_exact_mut(4).enumerate() {
        let s = &lines[i * channels..i * channels + channels];
        px.copy_from_slice(&match kind {
            0 => [s[0], s[0], s[0], 255],
            2 => [s[0], s[1], s[2], 255],
            3 => *palette.get(usize::from(s[0])).ok_or_else(|| error("index outside the palette"))?,
            4 => [s[0], s[0], s[0], s[1]],
            _ => [s[0], s[1], s[2], s[3]],
        });
    }
    Ok(img)
}

fn crc(data: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &b in data {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

fn tag(out: &mut Vec<u8>, name: &[u8; 4], body: &[u8]) {
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    let ini = out.len();
    out.extend_from_slice(name);
    out.extend_from_slice(body);
    let c = crc(&out[ini..]);
    out.extend_from_slice(&c.to_be_bytes());
}

/// Encodes 8-bit RGBA (no row filter; compressed).
pub fn write(img: &Image) -> Vec<u8> {
    let mut out = SIGNATURE.to_vec();
    let mut header = Vec::with_capacity(13);
    header.extend_from_slice(&img.width.to_be_bytes());
    header.extend_from_slice(&img.height.to_be_bytes());
    header.extend_from_slice(&[8, 6, 0, 0, 0]);
    tag(&mut out, b"IHDR", &header);
    let step = img.width as usize * 4;
    let mut raw = Vec::with_capacity((step + 1) * img.height as usize);
    for line in img.rgba.chunks_exact(step.max(1)) {
        raw.push(0);
        raw.extend_from_slice(line);
    }
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    z.write_all(&raw).expect("in-memory compression does not fail");
    tag(&mut out, b"IDAT", &z.finish().expect("in-memory compression does not fail"));
    tag(&mut out, b"IEND", &[]);
    out
}
