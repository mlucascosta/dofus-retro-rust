//! Lang files: one Flash file per data kind and language (`<kind>_<language>_<version>.swf`), whose code only sets
//! variables; and the versions file (`versions_<language>.txt`), which says which version of each kind is current.

use crate::avm1::file_variables;
use crate::error::DataError;
use crate::swf::SwfFile;
use crate::value::AvmValue;
use std::collections::BTreeMap;

/// Control variables that every lang file carries and that are not data.
pub const CONTROL: &[&str] = &["FILE_BEGIN", "FILE_END", "VERSION"];

#[derive(Debug, Clone, PartialEq)]
pub struct LangFile {
    pub variables: BTreeMap<String, AvmValue>,
}

impl LangFile {
    pub fn read(bytes: &[u8]) -> Result<Self, DataError> {
        let swf = SwfFile::read(bytes)?;
        Ok(LangFile { variables: file_variables(&swf)? })
    }

    pub fn open(path: impl AsRef<std::path::Path>) -> Result<Self, DataError> {
        Self::read(&std::fs::read(path)?)
    }

    /// Version number written in the file itself, if any.
    pub fn version(&self) -> Option<i64> {
        self.variables.get("VERSION").and_then(AvmValue::as_int)
    }

    /// Data variables (without the control ones).
    pub fn data(&self) -> impl Iterator<Item = (&String, &AvmValue)> {
        self.variables.iter().filter(|(k, _)| !CONTROL.contains(&k.as_str()))
    }

    pub fn get(&self, name: &str) -> Option<&AvmValue> {
        self.variables.get(name)
    }
}

/// One line of the versions file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LangVersion {
    pub kind: String,
    pub language: String,
    pub version: u32,
}

impl LangVersion {
    /// Name of the matching file in the `swf/` folder.
    pub fn file_name(&self) -> String {
        format!("{}_{}_{}.swf", self.kind, self.language, self.version)
    }
}

/// Reads `&f=kind,language,version|kind,language,version|...`. Malformed items are ignored.
pub fn read_versions(text: &str) -> Vec<LangVersion> {
    let body = text.trim();
    let body = body.strip_prefix("&f=").unwrap_or(body);
    body.split('|')
        .filter_map(|item| {
            let mut c = item.trim().split(',');
            let (kind, language, version) = (c.next()?, c.next()?, c.next()?);
            Some(LangVersion {
                kind: kind.to_owned(),
                language: language.to_owned(),
                version: version.trim().parse().ok()?,
            })
        })
        .collect()
}
