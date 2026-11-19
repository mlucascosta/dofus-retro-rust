//! Sounds: the `sons/sons.json` index (`sons-1` format), MP3 frame header parsing (to check and measure duration)
//! and the rule of which music and ambience play on a map. Specification: `ESPECIFICACOES/07-sons.md`.

use crate::destination::PlainMap;
use crate::error::DataError;
use serde_json::Value;
use std::collections::BTreeMap;

pub const FORMAT: &str = "sons-1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundKind {
    Music,
    Effect,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Sound {
    /// `musica/32`, `efeito_sonoro/12`, or `efeito_sonoro/nome/<name>` for the ones that only have a name.
    pub id: String,
    pub kind: SoundKind,
    /// Number in the `audio` lang, when there is one.
    pub number: Option<u32>,
    pub name: String,
    /// Relative path in the pack; none if the lang mentions a sound the sound file does not have.
    pub file: Option<String>,
    pub looped: bool,
    pub volume: u8,
    pub offset: f64,
    pub duration_ms: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Ambience {
    pub number: u32,
    /// Background sounds, looping.
    pub background: Vec<String>,
    /// Sporadic sounds, rolled every interval.
    pub sporadic: Vec<String>,
    pub interval_s: (f64, f64),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct SoundIndex {
    pub sounds: Vec<Sound>,
    /// Readable name or file name (lowercase) → sound id.
    pub names: BTreeMap<String, String>,
    pub ambiences: Vec<Ambience>,
}

fn error(m: String) -> DataError {
    DataError::Format(format!("sounds: {m}"))
}

impl SoundIndex {
    pub fn read(text: &str) -> Result<Self, DataError> {
        let v: Value = serde_json::from_str(text).map_err(|e| error(e.to_string()))?;
        if v.get("formato").and_then(Value::as_str) != Some(FORMAT) {
            return Err(error(format!("missing format {FORMAT}")));
        }
        let txt = |o: &Value, c: &str| o.get(c).and_then(Value::as_str).unwrap_or_default().to_owned();
        let mut sounds = Vec::new();
        for s in v.get("sons").and_then(Value::as_array).ok_or(DataError::MissingField("sons"))? {
            let kind = match s.get("tipo").and_then(Value::as_str) {
                Some("musica") => SoundKind::Music,
                Some("efeito_sonoro") => SoundKind::Effect,
                t => return Err(error(format!("kind {t:?}"))),
            };
            let file = s.get("arquivo").and_then(Value::as_str).map(str::to_owned);
            if file.as_deref().is_some_and(|a| a.split('/').any(|p| p == ".." || p.is_empty())) {
                return Err(error(format!("invalid path {file:?}")));
            }
            sounds.push(Sound {
                id: txt(s, "id"),
                kind,
                number: s.get("numero").and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()),
                name: txt(s, "nome"),
                file,
                looped: s.get("laco").and_then(Value::as_bool).unwrap_or(false),
                volume: s.get("volume").and_then(Value::as_u64).map_or(100, |n| n.min(100) as u8),
                offset: s.get("deslocamento").and_then(Value::as_f64).unwrap_or(0.0),
                duration_ms: s.get("duracao_ms").and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()),
            });
        }
        let names = v
            .get("nomes")
            .and_then(Value::as_object)
            .map(|o| o.iter().filter_map(|(k, x)| Some((k.to_lowercase(), x.as_str()?.to_owned()))).collect())
            .unwrap_or_default();
        let list = |a: &Value, c: &str| -> Vec<String> {
            a.get(c)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        };
        let ambiences = v
            .get("ambientes")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|a| {
                Some(Ambience {
                    number: u32::try_from(a.get("numero")?.as_u64()?).ok()?,
                    background: list(a, "fundo"),
                    sporadic: list(a, "esporadicos"),
                    interval_s: (
                        a.get("intervalo_min_s").and_then(Value::as_f64).unwrap_or(0.0),
                        a.get("intervalo_max_s").and_then(Value::as_f64).unwrap_or(0.0),
                    ),
                })
            })
            .collect();
        Ok(SoundIndex { sounds, names, ambiences })
    }

    pub fn sound(&self, id: &str) -> Option<&Sound> {
        self.sounds.iter().find(|s| s.id == id)
    }

    pub fn music(&self, number: u32) -> Option<&Sound> {
        self.sounds.iter().find(|s| s.kind == SoundKind::Music && s.number == Some(number))
    }

    pub fn effect(&self, number: u32) -> Option<&Sound> {
        self.sounds.iter().find(|s| s.kind == SoundKind::Effect && s.number == Some(number))
    }

    /// Sound requested by name (readable lang name, file name or exported name; case-insensitive).
    pub fn by_name(&self, name: &str) -> Option<&Sound> {
        self.names.get(&name.to_lowercase()).and_then(|id| self.sound(id))
    }

    pub fn ambience(&self, number: u32) -> Option<&Ambience> {
        self.ambiences.iter().find(|a| a.number == number)
    }
}

/// What plays when entering a map: the map music (looping) and the ambience, when the number is greater than zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MapTrack {
    pub music: Option<u32>,
    pub ambience: Option<u32>,
}

/// Rule read from the original program: when the map finishes loading, if `ambianceId` > 0 that ambience starts; if
/// `musicId` > 0 that music starts looping. A map with 0 does not change what is playing. At the end of a fight, the
/// map music comes back. (Fight music comes from another table; see the specification.)
pub fn map_track(map: &PlainMap) -> MapTrack {
    let n = |k: &str| map.fields.get(k).and_then(|v| v.trim().parse::<i64>().ok()).filter(|v| *v > 0);
    MapTrack {
        music: n("musicId").and_then(|v| u32::try_from(v).ok()),
        ambience: n("ambianceId").and_then(|v| u32::try_from(v).ok()),
    }
}

// ---------------------------------------------------------------- MP3

/// Header of an MP3 frame (MPEG 1, 2 or 2.5, layer III).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mp3Frame {
    pub rate: u32,
    pub kbps: u32,
    pub channels: u8,
    pub samples: u32,
    pub size: usize,
}

/// Reads the frame header in `b[0..4]`.
pub fn mp3_frame(b: &[u8]) -> Option<Mp3Frame> {
    if b.len() < 4 || b[0] != 0xFF || b[1] & 0xE0 != 0xE0 {
        return None;
    }
    let version = (b[1] >> 3) & 3; // 3 = MPEG1, 2 = MPEG2, 0 = MPEG2.5
    let layer = (b[1] >> 1) & 3; // 1 = layer III
    if version == 1 || layer != 1 {
        return None;
    }
    let ib = usize::from(b[2] >> 4);
    let it = usize::from((b[2] >> 2) & 3);
    if ib == 0 || ib == 15 || it == 3 {
        return None;
    }
    const KBPS1: [u32; 15] = [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320];
    const KBPS2: [u32; 15] = [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160];
    let (kbps, rate) = match version {
        3 => (KBPS1[ib], [44100, 48000, 32000][it]),
        2 => (KBPS2[ib], [22050, 24000, 16000][it]),
        _ => (KBPS2[ib], [11025, 12000, 8000][it]),
    };
    let samples = if version == 3 { 1152 } else { 576 };
    let padding = usize::from((b[2] >> 1) & 1);
    let size = (samples as usize / 8) * kbps as usize * 1000 / rate as usize + padding;
    Some(Mp3Frame { rate, kbps, channels: if b[3] >> 6 == 3 { 1 } else { 2 }, samples, size })
}

/// Walks an MP3 file frame by frame (skipping an ID3 tag at the start) and returns (frames, duration in ms).
/// Error if no frame is found or if a frame points outside the file.
pub fn mp3_duration(bytes: &[u8]) -> Result<(usize, u64), DataError> {
    let mut p = 0;
    if bytes.len() > 10 && &bytes[..3] == b"ID3" {
        let n = bytes[6..10].iter().fold(0usize, |a, b| (a << 7) | usize::from(b & 0x7F));
        p = 10 + n;
    }
    let (mut frames, mut samples, mut rate) = (0usize, 0u64, 0u32);
    while p + 4 <= bytes.len() {
        let Some(q) = mp3_frame(&bytes[p..]) else {
            if frames == 0 {
                p += 1;
                continue;
            }
            break;
        };
        if q.size < 4 || p + q.size > bytes.len() + 1 {
            break;
        }
        frames += 1;
        samples += u64::from(q.samples);
        rate = q.rate;
        p += q.size;
    }
    if frames == 0 {
        return Err(error("no MP3 frame".into()));
    }
    Ok((frames, samples * 1000 / u64::from(rate)))
}
