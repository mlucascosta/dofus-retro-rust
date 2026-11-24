//! Data pack resources, opened on demand: sheets (with decoded pages cached), map graphics, plain maps, sound index
//! and lang. Anything missing from the pack becomes "none", never a panic.

use crate::scene::Piece;
use retro_data::destination::PlainMap;
use retro_data::error::DataError;
use retro_data::map_graphics::{MapGraphics, MapPiece};
use retro_data::png::Image;
use retro_data::sheet::FrameSheet;
use retro_data::sound::SoundIndex;
use retro_data::typed_lang::GameLang;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Number of a sheet in the resource registry (it is what the scene keeps).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SheetId(pub u32);

/// Decoded pages of a sheet: base and mask.
pub type Pages = (Image, Option<Image>);

/// Whoever draws needs this and only this: the pages and the mask key colors.
pub trait PageSource {
    fn page(&mut self, sheet: SheetId, page: usize) -> Option<&Pages>;
    fn keys(&self, sheet: SheetId) -> Vec<(u8, [u8; 3])>;
    /// Glyph atlas of a pack font at a size (none in sources without fonts).
    fn font(&mut self, _face: &str, _size: u16) -> Option<&retro_data::font_atlas::FontAtlas> {
        None
    }
}

pub struct Resources {
    pub root: PathBuf,
    sheets: Vec<FrameSheet>,
    by_folder: HashMap<PathBuf, Option<SheetId>>,
    pages: HashMap<(SheetId, usize), Option<Pages>>,
    gfx: Option<(MapGraphics, u32)>,
    pub lang: GameLang,
    pub sounds: SoundIndex,
    templates: HashMap<String, Option<std::rc::Rc<retro_data::layout::Layout>>>,
    styles: Option<retro_data::layout::Styles>,
    ui_art: Option<(SheetId, HashMap<String, usize>)>,
    fonts: HashMap<(String, u16), Option<retro_data::font_atlas::FontAtlas>>,
    /// Visible rows of a frame (see `visible_rows`), per (sheet, animation, frame); scanned once.
    visible_rows: HashMap<(SheetId, usize, usize), (u32, u32)>,
}

/// Alpha above which a pixel counts as art when measuring the top of a frame.
const VISIBLE_ALPHA: u8 = 16;

/// Folder of the program art and templates in the pack.
pub const PROGRAM_FOLDER: &str = "interface/programa/loader";

impl Resources {
    /// Opens the pack at `root` (lang and sounds now; sheets and maps when requested).
    pub fn open(root: &Path, language: &str) -> Result<Self, DataError> {
        let lang = GameLang::open(root, language)?;
        let sounds = match std::fs::read_to_string(root.join("sons/sons.json")) {
            Ok(t) => SoundIndex::read(&t)?,
            Err(_) => SoundIndex::default(),
        };
        Ok(Resources {
            root: root.to_owned(),
            sheets: Vec::new(),
            by_folder: HashMap::new(),
            pages: HashMap::new(),
            gfx: None,
            lang,
            sounds,
            templates: HashMap::new(),
            styles: None,
            ui_art: None,
            fonts: HashMap::new(),
            visible_rows: HashMap::new(),
        })
    }

    pub fn sheet(&self, id: SheetId) -> &FrameSheet {
        &self.sheets[id.0 as usize]
    }

    /// The sheet of the folder (relative to the pack), opened once.
    pub fn sheet_at(&mut self, relative: &str) -> Option<SheetId> {
        let folder = self.root.join(relative);
        if let Some(x) = self.by_folder.get(&folder) {
            return *x;
        }
        let id = FrameSheet::open(&folder).ok().map(|f| {
            self.sheets.push(f);
            SheetId(self.sheets.len() as u32 - 1)
        });
        self.by_folder.insert(folder, id);
        id
    }

    /// Sprite (`figuras/<n>`), rider (`figuras/chevauchor/<n>`) and accessory (`figuras/accessories/<n>`).
    pub fn sprite(&mut self, n: u32) -> Option<SheetId> {
        self.sheet_at(&format!("figuras/{n}"))
    }
    pub fn rider(&mut self, n: u32) -> Option<SheetId> {
        self.sheet_at(&format!("figuras/chevauchor/{n}"))
    }
    pub fn accessory(&mut self, gfx: u32) -> Option<SheetId> {
        self.sheet_at(&format!("figuras/accessories/{gfx}"))
    }

    /// Sheet and animation of the graphic of a map piece (the graphics sheets enter the registry the first time).
    pub fn map_graphics(&mut self, p: &MapPiece) -> Option<(SheetId, usize)> {
        if self.gfx.is_none() {
            let g = MapGraphics::open(&self.root).unwrap_or_default();
            let base = self.sheets.len() as u32;
            self.sheets.extend(g.sheets.iter().cloned());
            self.gfx = Some((g, base));
        }
        let (g, base) = self.gfx.as_ref()?;
        let (sheet, anim) = g.locate(p)?;
        let i = g.sheets.iter().position(|f| std::ptr::eq(f, sheet))?;
        let a = sheet.animations.iter().position(|x| std::ptr::eq(x, anim))?;
        Some((SheetId(base + i as u32), a))
    }

    /// The piece of one frame of an animation, with origin at (0, 0), no scale or rotation.
    pub fn piece(&self, sheet: SheetId, animation: usize, frame: usize) -> Option<Piece> {
        let f = self.sheets.get(sheet.0 as usize)?;
        let a = f.animations.get(animation)?;
        let l = a.frames.get(frame.min(a.frames.len().saturating_sub(1)))?;
        Some(Piece {
            sheet,
            page: l.page,
            crop: (l.x, l.y, a.width, a.height),
            anchor: (a.anchor.0 as f32, a.anchor.1 as f32),
            zoom: f.zoom.max(1) as f32,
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
        })
    }

    /// Plain map (`mapas/<id>_<date>.txt`; without the date, the first file of the map).
    pub fn map(&self, id: u32, data: Option<&str>) -> Option<PlainMap> {
        let folder = self.root.join("mapas");
        let path = match data {
            Some(d) if folder.join(format!("{id}_{d}.txt")).exists() => folder.join(format!("{id}_{d}.txt")),
            _ => {
                let prefix = format!("{id}_");
                let mut v: Vec<PathBuf> = std::fs::read_dir(&folder)
                    .ok()?
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(&prefix)))
                    .collect();
                v.sort();
                v.pop()?
            }
        };
        PlainMap::read(&std::fs::read_to_string(path).ok()?).ok()
    }

    /// Path of a sound from the index, if the file exists.
    pub fn sound_file(&self, id: &str) -> Option<PathBuf> {
        let s = self.sounds.sound(id)?;
        let p = self.root.join(s.file.as_ref()?);
        p.exists().then_some(p)
    }

    /// Layout of a screen (`interface/programa/loader/moldes/UI_<screen>.json`).
    pub fn layout(&self, screen: &str) -> Option<retro_data::layout::Layout> {
        let p = self.root.join(format!("{PROGRAM_FOLDER}/moldes/UI_{screen}.json"));
        retro_data::layout::Layout::read(&std::fs::read_to_string(p).ok()?).ok()
    }

    /// Template by file name (`UI_<screen>` for screens, the exported name for composite components), opened once.
    pub fn template(&mut self, name: &str) -> Option<std::rc::Rc<retro_data::layout::Layout>> {
        if let Some(t) = self.templates.get(name) {
            return t.clone();
        }
        let p = self.root.join(format!("{PROGRAM_FOLDER}/moldes/{name}.json"));
        let t = std::fs::read_to_string(p)
            .ok()
            .and_then(|x| retro_data::layout::Layout::read(&x).ok())
            .map(std::rc::Rc::new);
        self.templates.insert(name.to_owned(), t.clone());
        t
    }

    /// Style table of the program (`estilos.json`); empty when the pack has none.
    pub fn styles(&mut self) -> &retro_data::layout::Styles {
        if self.styles.is_none() {
            let p = self.root.join(format!("{PROGRAM_FOLDER}/estilos.json"));
            let s = std::fs::read_to_string(p).ok().and_then(|t| retro_data::layout::Styles::read(&t).ok());
            self.styles = Some(s.unwrap_or_default());
        }
        self.styles.get_or_insert_with(Default::default)
    }

    /// Animation of the program art sheet with this name (skins, icons, static template pieces).
    pub fn ui_art(&mut self, name: &str) -> Option<(SheetId, usize)> {
        if self.ui_art.is_none() {
            let id = self.sheet_at(PROGRAM_FOLDER)?;
            let names = self.sheet(id).animations.iter().enumerate().map(|(i, a)| (a.name.clone(), i)).collect();
            self.ui_art = Some((id, names));
        }
        let (id, names) = self.ui_art.as_ref()?;
        names.get(name).map(|i| (*id, *i))
    }

    /// Visible rows of a frame's crop, as `(top, end)`: `top` is the number of transparent rows above the first
    /// pixel of art, `end` is the row after the last one (both from the top of the crop; `(0, height)` when the frame
    /// has no art). The page is scanned once per frame and the answer kept, so drawing does not rescan the image.
    pub fn visible_rows(&mut self, sheet: SheetId, animation: usize, frame: usize) -> (u32, u32) {
        if let Some(t) = self.visible_rows.get(&(sheet, animation, frame)) {
            return *t;
        }
        let rows = self.scan_visible_rows(sheet, animation, frame).unwrap_or((0, 0));
        self.visible_rows.insert((sheet, animation, frame), rows);
        rows
    }

    fn scan_visible_rows(&mut self, sheet: SheetId, animation: usize, frame: usize) -> Option<(u32, u32)> {
        let p = self.piece(sheet, animation, frame)?;
        let (x0, y0, w, h) = p.crop;
        let (base, _) = PageSource::page(self, sheet, p.page)?;
        let mut rows: Option<(u32, u32)> = None;
        for r in 0..h {
            let py = y0 + r;
            if py >= base.height {
                break;
            }
            let art = (0..w).any(|c| {
                let px = x0 + c;
                px < base.width
                    && base.rgba.get(((py * base.width + px) * 4 + 3) as usize).is_some_and(|a| *a > VISIBLE_ALPHA)
            });
            if art {
                rows = Some(match rows {
                    None => (r, r + 1),
                    Some((top, _)) => (top, r + 1),
                });
            }
        }
        Some(rows.unwrap_or((0, h)))
    }

    /// Size (width, height) in scene pixels and anchor of an animation's frames.
    pub fn art_size(&self, sheet: SheetId, animation: usize) -> Option<(f32, f32)> {
        let f = self.sheets.get(sheet.0 as usize)?;
        let a = f.animations.get(animation)?;
        let z = f.zoom.max(1) as f32;
        Some((a.width as f32 / z, a.height as f32 / z))
    }
}

impl PageSource for Resources {
    fn font(&mut self, face: &str, size: u16) -> Option<&retro_data::font_atlas::FontAtlas> {
        let folder = self.root.join(PROGRAM_FOLDER).join("fontes");
        self.fonts
            .entry((face.to_owned(), size))
            .or_insert_with(|| retro_data::font_atlas::FontAtlas::open(&folder, face, size).ok())
            .as_ref()
    }

    fn page(&mut self, sheet: SheetId, page: usize) -> Option<&Pages> {
        let key = (sheet, page);
        let sheets = &self.sheets;
        self.pages.entry(key).or_insert_with(|| sheets.get(sheet.0 as usize).and_then(|f| f.page(page).ok())).as_ref()
    }

    fn keys(&self, sheet: SheetId) -> Vec<(u8, [u8; 3])> {
        self.sheets
            .get(sheet.0 as usize)
            .map(|f| f.mask_keys.iter().map(|(k, c)| (*k, *c)).collect())
            .unwrap_or_default()
    }
}
