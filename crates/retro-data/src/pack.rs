//! Data pack: the folder, outside the repository, with everything the Rust game loads instead of the SWF files
//! (lang, maps, sprites, artworks, items, spells, map graphics, UI, music and sound effects).
//! Generated on the author's computer from the files he owns. Specification: `ESPECIFICACOES/06-pacote-de-dados.md`.
//!
//! The `pacote.json` index lists each resource, with the relative path inside the pack, the source file and the
//! conversion state. Every visual and sound resource of the original game has an entry, converted or pending.

use crate::error::DataError;
use serde_json::Value;
use std::path::{Component, Path, PathBuf};

pub const FORMAT: &str = "pacote-1";
pub const INDEX_NAME: &str = "pacote.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResourceKind {
    Lang,
    Map,
    Sprite,
    Artwork,
    Item,
    Spell,
    MapGraphic,
    Ui,
    Music,
    SoundEffect,
    Ambience,
    Document,
    Tutorial,
    Other,
}

impl ResourceKind {
    pub fn from_text(s: &str) -> Self {
        use ResourceKind as T;
        match s {
            "idioma" => T::Lang,
            "mapa" => T::Map,
            "figura" => T::Sprite,
            "ilustracao" => T::Artwork,
            "item" => T::Item,
            "feitico" => T::Spell,
            "grafico_de_mapa" => T::MapGraphic,
            "interface" => T::Ui,
            "musica" => T::Music,
            "efeito_sonoro" => T::SoundEffect,
            "ambiente" => T::Ambience,
            "documento" => T::Document,
            "tutorial" => T::Tutorial,
            _ => T::Other,
        }
    }

    pub fn is_sound(self) -> bool {
        matches!(self, ResourceKind::Music | ResourceKind::SoundEffect | ResourceKind::Ambience)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    Converted,
    /// Has an index entry, but was not converted yet.
    Pending,
    /// The converter ran and failed; the reason comes from the conversion record.
    Failed(String),
}

/// The 17 client file families (rows of the "Destino de cada SWF" table in `PORTE.md`).
pub const FAMILIES: [&str; 17] = [
    "mapas",
    "idioma",
    "musicas",
    "efeitos_sonoros",
    "figuras",
    "itens",
    "feiticos",
    "ilustracoes_big",
    "ilustracoes_outras",
    "graficos_de_mapa",
    "clips_soltos",
    "emblemas",
    "icones",
    "cinematicas",
    "documentos",
    "tutoriais",
    "programa",
];

#[derive(Debug, Clone, PartialEq)]
pub struct Resource {
    /// Stable identifier, like `figura/80`, `musica/32`, `mapa/10354`.
    pub id: String,
    pub kind: ResourceKind,
    /// Relative path inside the pack (file or folder).
    pub path: String,
    /// Original game file it came from (relative to the client folder).
    pub origin: String,
    /// Family (one of [`FAMILIES`]; empty in old indexes).
    pub family: String,
    pub state: State,
    /// Sounds only: plays in a loop.
    pub looped: bool,
    /// Sounds only: volume from 0 to 100.
    pub volume: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DataPack {
    pub root: PathBuf,
    pub game_version: String,
    pub generated_at: String,
    pub resources: Vec<Resource>,
}

fn safe_path(c: &str) -> bool {
    !c.is_empty() && Path::new(c).components().all(|p| matches!(p, Component::Normal(_)))
}

impl DataPack {
    /// Reads the index (`text`) of a pack whose folder is `root`.
    pub fn read_index(root: &Path, text: &str) -> Result<Self, DataError> {
        let v: Value = serde_json::from_str(text).map_err(|e| DataError::Format(format!("data pack: {e}")))?;
        if v.get("formato").and_then(Value::as_str) != Some(FORMAT) {
            return Err(DataError::Format(format!("data pack: missing format {FORMAT}")));
        }
        let txt = |o: &Value, c: &str| o.get(c).and_then(Value::as_str).unwrap_or_default().to_owned();
        let mut resources = Vec::new();
        for r in v.get("recursos").and_then(Value::as_array).ok_or(DataError::MissingField("recursos"))? {
            let path = txt(r, "caminho");
            if !safe_path(&path) {
                return Err(DataError::Format(format!("path outside the data pack: {path:?}")));
            }
            let id = txt(r, "id");
            if id.is_empty() {
                return Err(DataError::MissingField("id"));
            }
            resources.push(Resource {
                id,
                kind: ResourceKind::from_text(&txt(r, "tipo")),
                path,
                origin: txt(r, "origem"),
                family: txt(r, "familia"),
                state: match txt(r, "estado").as_str() {
                    "convertido" => State::Converted,
                    "falhou" => State::Failed(txt(r, "motivo")),
                    _ => State::Pending,
                },
                looped: r.get("laco").and_then(Value::as_bool).unwrap_or(false),
                volume: r.get("volume").and_then(Value::as_u64).map_or(100, |n| n.min(100) as u8),
            });
        }
        let mut ids: Vec<&str> = resources.iter().map(|r| r.id.as_str()).collect();
        ids.sort_unstable();
        if let Some(w) = ids.windows(2).find(|w| w[0] == w[1]) {
            return Err(DataError::Format(format!("repeated id: {}", w[0])));
        }
        Ok(DataPack {
            root: root.to_owned(),
            game_version: txt(&v, "versao_do_jogo"),
            generated_at: txt(&v, "gerado_em"),
            resources,
        })
    }

    /// Opens the pack folder (reads `pacote.json`).
    pub fn open(root: &Path) -> Result<Self, DataError> {
        Self::read_index(root, &std::fs::read_to_string(root.join(INDEX_NAME))?)
    }

    /// Opens the pack given by the `DOFUS_RETRO_DADOS` environment variable.
    pub fn open_from_env() -> Result<Self, DataError> {
        let root = crate::destination::data_dir().ok_or(DataError::MissingField(crate::destination::DIR_VARIABLE))?;
        Self::open(&root)
    }

    pub fn resource(&self, id: &str) -> Option<&Resource> {
        self.resources.iter().find(|r| r.id == id)
    }

    /// Full path of a converted resource.
    pub fn path_of(&self, id: &str) -> Option<PathBuf> {
        self.resource(id).filter(|r| r.state == State::Converted).map(|r| self.root.join(&r.path))
    }

    /// Resources not converted yet (pending or failed).
    pub fn pending(&self) -> impl Iterator<Item = &Resource> {
        self.resources.iter().filter(|r| r.state != State::Converted)
    }

    /// Completeness per family: (family, total, converted, failures), in the order of [`FAMILIES`] (and any others).
    pub fn completeness(&self) -> Vec<(String, usize, usize, usize)> {
        let mut order: Vec<String> = FAMILIES.iter().map(|s| (*s).to_owned()).collect();
        for r in &self.resources {
            if !order.contains(&r.family) {
                order.push(r.family.clone());
            }
        }
        order
            .into_iter()
            .map(|f| {
                let rs: Vec<&Resource> = self.resources.iter().filter(|r| r.family == f).collect();
                let ok = rs.iter().filter(|r| r.state == State::Converted).count();
                let failures = rs.iter().filter(|r| matches!(r.state, State::Failed(_))).count();
                (f, rs.len(), ok, failures)
            })
            .collect()
    }

    /// Resources marked as converted whose file or folder does not exist.
    pub fn check(&self) -> Vec<&Resource> {
        self.resources.iter().filter(|r| r.state == State::Converted && !self.root.join(&r.path).exists()).collect()
    }
}
