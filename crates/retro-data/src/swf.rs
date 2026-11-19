//! Flash container: header, decompression and tags.
//!
//! 8-byte header: signature (`FWS` uncompressed, `CWS` with zlib), version, total size (u32 LE).
//! Then (decompressed): stage rectangle (variable size: 5 bits say how many bits each of the 4 numbers has), frame
//! rate (u16) and frame count (u16), and then the tags. Each tag starts with a u16 LE: the high 10 bits are the kind
//! and the low 6 the length; length 63 means the real length follows in a u32 LE.

use crate::error::DataError;
use flate2::read::ZlibDecoder;
use std::io::Read;

/// Tag kind with frame code (DoAction).
pub const TAG_DO_ACTION: u16 = 12;
/// Tag kind with init code (DoInitAction).
pub const TAG_DO_INIT_ACTION: u16 = 59;
/// End of tags.
pub const TAG_END: u16 = 0;

#[derive(Debug, Clone)]
pub struct SwfFile {
    pub version: u8,
    pub compressed: bool,
    /// Everything after the 8-byte header, already decompressed.
    body: Vec<u8>,
    tags_start: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tag<'a> {
    pub kind: u16,
    pub data: &'a [u8],
}

impl SwfFile {
    pub fn read(bytes: &[u8]) -> Result<Self, DataError> {
        if bytes.len() < 8 {
            return Err(DataError::NotSwf);
        }
        let compressed = match &bytes[..3] {
            b"FWS" => false,
            b"CWS" => true,
            b"ZWS" => return Err(DataError::UnsupportedCompression),
            _ => return Err(DataError::NotSwf),
        };
        let version = bytes[3];
        let body = if compressed {
            let mut v = Vec::new();
            ZlibDecoder::new(&bytes[8..]).read_to_end(&mut v).map_err(|e| DataError::Decompression(e.to_string()))?;
            v
        } else {
            bytes[8..].to_vec()
        };
        let first = *body.first().ok_or(DataError::Truncated("stage rectangle"))?;
        let bits = usize::from(first >> 3);
        let tags_start = (5 + 4 * bits).div_ceil(8) + 4;
        if tags_start > body.len() {
            return Err(DataError::Truncated("header"));
        }
        Ok(SwfFile { version, compressed, body, tags_start })
    }

    pub fn open(path: impl AsRef<std::path::Path>) -> Result<Self, DataError> {
        Self::read(&std::fs::read(path)?)
    }

    /// Top-level tags, in file order, up to the end tag.
    pub fn tags(&self) -> Tags<'_> {
        Tags { data: &self.body, pos: self.tags_start, finished: false }
    }
}

/// Walks tags in a byte slice (also works for the content of a sprite).
pub struct Tags<'a> {
    data: &'a [u8],
    pos: usize,
    finished: bool,
}

impl<'a> Tags<'a> {
    pub fn at(data: &'a [u8]) -> Self {
        Tags { data, pos: 0, finished: false }
    }
}

impl<'a> Iterator for Tags<'a> {
    type Item = Result<Tag<'a>, DataError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.finished || self.pos + 2 > self.data.len() {
            return None;
        }
        let h = u16::from_le_bytes([self.data[self.pos], self.data[self.pos + 1]]);
        self.pos += 2;
        let kind = h >> 6;
        let mut size = usize::from(h & 63);
        if size == 63 {
            let Some(b) = self.data.get(self.pos..self.pos + 4) else {
                self.finished = true;
                return Some(Err(DataError::Truncated("long tag length")));
            };
            size = u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize;
            self.pos += 4;
        }
        let Some(data) = self.data.get(self.pos..self.pos + size) else {
            self.finished = true;
            return Some(Err(DataError::Truncated("tag data")));
        };
        self.pos += size;
        if kind == TAG_END {
            self.finished = true;
        }
        Some(Ok(Tag { kind, data }))
    }
}

/// Building of Flash files and simple code. Used to generate synthetic files in the tests and, in the future, to
/// write our own data files.
pub mod writer {
    use flate2::write::ZlibEncoder;
    use flate2::Compression;
    use std::io::Write;

    /// Builds a file with the given tags (the end tag is appended).
    pub fn build_swf(version: u8, compress: bool, tags: &[(u16, Vec<u8>)]) -> Vec<u8> {
        // empty rectangle with 0 bits per number: 1 byte; rate 24.0 (8.8), 1 frame
        let mut body = vec![0u8, 0, 24, 1, 0];
        for (kind, data) in tags {
            tag(&mut body, *kind, data);
        }
        tag(&mut body, 0, &[]);
        let total = (body.len() + 8) as u32;
        let mut out = Vec::new();
        out.extend_from_slice(if compress { b"CWS" } else { b"FWS" });
        out.push(version);
        out.extend_from_slice(&total.to_le_bytes());
        if compress {
            let mut z = ZlibEncoder::new(Vec::new(), Compression::default());
            z.write_all(&body).expect("in-memory write does not fail");
            out.extend(z.finish().expect("in-memory write does not fail"));
        } else {
            out.extend(body);
        }
        out
    }

    fn tag(out: &mut Vec<u8>, kind: u16, data: &[u8]) {
        if data.len() < 63 {
            out.extend_from_slice(&((kind << 6) | data.len() as u16).to_le_bytes());
        } else {
            out.extend_from_slice(&((kind << 6) | 63).to_le_bytes());
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        }
        out.extend_from_slice(data);
    }

    /// Values the code builder knows how to push.
    #[derive(Debug, Clone)]
    pub enum Literal {
        Text(String),
        Int(i32),
        Number(f64),
        Bool(bool),
        Null,
        Undefined,
        /// Index in the constant table.
        Constant(u16),
    }

    /// Code builder: each method appends one instruction.
    #[derive(Debug, Default, Clone)]
    pub struct Code(pub Vec<u8>);

    impl Code {
        pub fn new() -> Self {
            Self::default()
        }
        fn instruction(&mut self, op: u8, data: &[u8]) -> &mut Self {
            self.0.push(op);
            if op >= 0x80 {
                self.0.extend_from_slice(&(data.len() as u16).to_le_bytes());
                self.0.extend_from_slice(data);
            }
            self
        }
        pub fn constants(&mut self, texts: &[&str]) -> &mut Self {
            let mut d = (texts.len() as u16).to_le_bytes().to_vec();
            for t in texts {
                d.extend_from_slice(t.as_bytes());
                d.push(0);
            }
            self.instruction(0x88, &d)
        }
        pub fn push_value(&mut self, values_list: &[Literal]) -> &mut Self {
            let mut d = Vec::new();
            for v in values_list {
                match v {
                    Literal::Text(t) => {
                        d.push(0);
                        d.extend_from_slice(t.as_bytes());
                        d.push(0);
                    }
                    Literal::Number(n) => {
                        // 8-byte number with both halves swapped, as in the format
                        let b = n.to_le_bytes();
                        d.push(6);
                        d.extend_from_slice(&b[4..]);
                        d.extend_from_slice(&b[..4]);
                    }
                    Literal::Null => d.push(2),
                    Literal::Undefined => d.push(3),
                    Literal::Bool(b) => d.extend_from_slice(&[5, u8::from(*b)]),
                    Literal::Int(i) => {
                        d.push(7);
                        d.extend_from_slice(&i.to_le_bytes());
                    }
                    Literal::Constant(i) if *i < 256 => d.extend_from_slice(&[8, *i as u8]),
                    Literal::Constant(i) => {
                        d.push(9);
                        d.extend_from_slice(&i.to_le_bytes());
                    }
                }
            }
            self.instruction(0x96, &d)
        }
        pub fn text(&mut self, t: &str) -> &mut Self {
            self.push_value(&[Literal::Text(t.to_owned())])
        }
        pub fn int(&mut self, i: i32) -> &mut Self {
            self.push_value(&[Literal::Int(i)])
        }
        /// name = (top of stack); push the name first and then the value.
        pub fn write_variable(&mut self) -> &mut Self {
            self.instruction(0x1D, &[])
        }
        pub fn read_variable(&mut self) -> &mut Self {
            self.instruction(0x1C, &[])
        }
        pub fn write_member(&mut self) -> &mut Self {
            self.instruction(0x4F, &[])
        }
        pub fn read_member(&mut self) -> &mut Self {
            self.instruction(0x4E, &[])
        }
        pub fn build_list(&mut self) -> &mut Self {
            self.instruction(0x42, &[])
        }
        pub fn build_object(&mut self) -> &mut Self {
            self.instruction(0x43, &[])
        }
        pub fn new_object(&mut self) -> &mut Self {
            self.instruction(0x40, &[])
        }
        pub fn add(&mut self) -> &mut Self {
            self.instruction(0x47, &[])
        }
        pub fn discard(&mut self) -> &mut Self {
            self.instruction(0x17, &[])
        }
        pub fn end(&mut self) -> Vec<u8> {
            self.instruction(0x00, &[]);
            std::mem::take(&mut self.0)
        }
    }

    /// Shortcut: code that sets each (name, text) as a variable.
    pub fn variables_code(pairs: &[(&str, Literal)]) -> Vec<u8> {
        let mut c = Code::new();
        for (name, v) in pairs {
            c.push_value(&[Literal::Text((*name).to_owned()), v.clone()]).write_variable();
        }
        c.end()
    }
}
