//! Map messages: actors (`GM`), interactive object states (`GDF`), objects on the ground (`GDO`), character stats
//! (`As`), pods (`Ow`), spells (`SL`), info (`Im`) and chat (`cMK`). Specification:
//! `ESPECIFICACOES/11-mensagens-de-mapa.md`.
//!
//! General rule of tolerant parsing: each item keeps the fields as they came, and the typed fields are read from
//! them. So `write(read(x)) == x` even when the server sends fields this reader does not understand, and a field
//! that cannot be read becomes none, without breaking the message.

use crate::ids::{CellId, Color, SpriteId};

fn field<T: std::str::FromStr>(c: &[String], i: usize) -> Option<T> {
    c.get(i).and_then(|s| s.trim().parse().ok())
}

// ---------------------------------------------------------------- actors (GM)

/// What kind of actor it is, from the sixth field of the item (positive `breed` for a character; negative numbers
/// for the other kinds).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActorKind {
    /// Player character, with the breed.
    Character { breed: u16 },
    /// NPC (-4).
    Npc,
    /// Monster group on the map (-3).
    MonsterGroup,
    /// Merchant (character in shop mode, -5).
    Merchant,
    /// Monster in a fight (-2) or summoned creature (-1).
    Fighter(i32),
    /// Other negative numbers (tax collector, prism, mount in a paddock...).
    Other(i32),
}

impl ActorKind {
    pub fn from_number(n: i32) -> Self {
        match n {
            n if n > 0 => ActorKind::Character { breed: u16::try_from(n).unwrap_or(0) },
            -4 => ActorKind::Npc,
            -3 => ActorKind::MonsterGroup,
            -5 => ActorKind::Merchant,
            -1 | -2 => ActorKind::Fighter(n),
            n => ActorKind::Other(n),
        }
    }
}

/// A sprite with scale, in the `sprite^scale` format (scale in percent; `width x height` when they differ).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScaledSprite {
    pub sprite: SpriteId,
    /// Horizontal and vertical scale in percent.
    pub scale: (u32, u32),
}

impl ScaledSprite {
    pub fn read(s: &str) -> Option<Self> {
        let (f, e) = s.split_once('^').unwrap_or((s, "100"));
        let sprite = SpriteId(f.trim().parse().ok()?);
        let scale = match e.split_once('x') {
            Some((x, y)) => (x.parse().ok()?, y.parse().ok()?),
            None => {
                let v = e.parse().ok()?;
                (v, v)
            }
        };
        Some(ScaledSprite { sprite, scale })
    }

    pub fn write(&self) -> String {
        if self.scale.0 == self.scale.1 {
            format!("{}^{}", self.sprite, self.scale.0)
        } else {
            format!("{}^{}x{}", self.sprite, self.scale.0, self.scale.1)
        }
    }
}

/// An actor on the map, as the server describes it in a `GM` item (`cell;direction;bonus;id;name;kind;sprite;...`).
///
/// The fields stay as they came (`fields`); the methods read the ones this client uses. The fields after the sprite
/// change meaning according to the kind (see specification 11).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Actor {
    pub fields: Vec<String>,
}

impl Actor {
    pub fn cell(&self) -> Option<CellId> {
        field(&self.fields, 0)
    }
    pub fn direction(&self) -> Option<u8> {
        field::<u8>(&self.fields, 1).filter(|d| *d < 8)
    }
    pub fn id(&self) -> Option<i64> {
        field(&self.fields, 3)
    }
    /// Name (character), model number (NPC) or numbers of the group's monsters, comma separated.
    pub fn name(&self) -> &str {
        self.fields.get(4).map_or("", String::as_str)
    }
    pub fn kind(&self) -> Option<ActorKind> {
        let t = self.fields.get(5)?;
        let number = t.split(',').next()?.trim().parse().ok()?;
        Some(ActorKind::from_number(number))
    }
    /// The extra clip drawn over an NPC (quest marks), if any: the field after the accessories.
    pub fn extra_clip(&self) -> Option<u32> {
        if self.kind() != Some(ActorKind::Npc) {
            return None;
        }
        field::<i64>(&self.fields, 12).and_then(|c| u32::try_from(c).ok())
    }
    /// Actor sprites. Character and NPC have one (the character may carry a pet after the comma); a monster group has
    /// one per monster.
    pub fn sprites(&self) -> Vec<ScaledSprite> {
        self.fields.get(6).map(|s| s.split(',').filter_map(ScaledSprite::read).collect()).unwrap_or_default()
    }
    pub fn sprite(&self) -> Option<ScaledSprite> {
        self.sprites().into_iter().next()
    }
    /// Gender (0 or 1), for character and NPC.
    pub fn gender(&self) -> Option<u8> {
        match self.kind()? {
            ActorKind::Character { .. } | ActorKind::Npc => field(&self.fields, 7),
            _ => None,
        }
    }
    /// A character's line sent inside a fight has the level between the gender and the alignment, which moves the colors
    /// and the accessories one field on (the line of the map has 21 fields or less, the fight one 25 or more).
    fn fight_line_shift(&self) -> usize {
        usize::from(matches!(self.kind(), Some(ActorKind::Character { .. })) && self.fields.len() >= 25)
    }
    /// The three colors (hexadecimal in the protocol), when the kind has them.
    pub fn colors(&self) -> Option<[Color; 3]> {
        let i = match self.kind()? {
            ActorKind::Character { .. } => 9 + self.fight_line_shift(),
            ActorKind::Npc => 8,
            ActorKind::Merchant => 7,
            _ => return None,
        };
        let c = |k: usize| Color::from_hex(self.fields.get(k)?.trim());
        Some([c(i)?, c(i + 1)?, c(i + 2)?])
    }
    /// Accessory looks: weapon, hat, cape, pet, shield (item numbers in hexadecimal; empty = none). Living items may
    /// carry `number~kind~look`: only the number is kept.
    pub fn accessories(&self) -> Vec<Option<u32>> {
        let i = match self.kind() {
            Some(ActorKind::Character { .. }) => 12 + self.fight_line_shift(),
            Some(ActorKind::Npc) => 11,
            Some(ActorKind::Merchant) => 10,
            _ => return Vec::new(),
        };
        read_accessories(self.fields.get(i).map_or("", String::as_str))
    }
    /// The side of a fighter's line in a fight (`GM` sent inside a fight): the field after the nine characteristics of a
    /// character's line, the last field of a monster's. A fighter that comes back into a fight in progress gets no placement
    /// cells, so this field is what tells the client who is on whose side.
    pub fn fight_team(&self) -> Option<u8> {
        let at = match self.kind()? {
            ActorKind::Character { .. } if self.fields.len() >= 25 => 24,
            ActorKind::Fighter(_) if self.fields.len() >= 14 => self.fields.len() - 1,
            _ => return None,
        };
        field::<u8>(&self.fields, at).filter(|t| *t < 2)
    }
    /// Mount (mounted character): the field as it came, empty when on foot. On the map it is the third field from the
    /// end; a fight line ends with the side and carries the mount colors after it only when the fighter rides.
    pub fn mount(&self) -> Option<&str> {
        match self.kind()? {
            ActorKind::Character { .. } => {
                let at = if self.fields.len() >= 25 { 25 } else { self.fields.len().checked_sub(3)? };
                self.fields.get(at).map(String::as_str).filter(|s| !s.is_empty())
            }
            _ => None,
        }
    }

    pub fn read(s: &str) -> Self {
        Actor { fields: s.split(';').map(str::to_owned).collect() }
    }

    pub fn write(&self) -> String {
        self.fields.join(";")
    }

    /// Builds a character in the field order the server uses (for fake servers and tests).
    #[allow(clippy::too_many_arguments)]
    pub fn character(
        id: i64,
        name: &str,
        breed: u16,
        gender: u8,
        cell: CellId,
        direction: u8,
        sprite: SpriteId,
        colors: [Color; 3],
        accessories: &[Option<u32>],
    ) -> Self {
        let fields = vec![
            cell.to_string(),
            direction.to_string(),
            "0".into(),
            id.to_string(),
            name.into(),
            breed.to_string(),
            format!("{sprite}^100"),
            gender.to_string(),
            "0,0,0,0".into(),
            colors[0].hexadecimal(),
            colors[1].hexadecimal(),
            colors[2].hexadecimal(),
            write_accessories(accessories),
            "0".into(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            "0".into(),
            String::new(),
            "0".into(),
            String::new(),
        ];
        Actor { fields }
    }

    /// The alignment a character shows to the others (field 8, `side,0,grade,level and id[,1]`): side, grade (0 without
    /// wings) and whether the dishonor mark shows.
    pub fn alignment(&self) -> Option<(i64, i64, bool)> {
        let text = self.fields.get(8)?;
        let n: Vec<&str> = text.split(',').collect();
        Some((n.first()?.parse().ok()?, n.get(2)?.parse().ok()?, n.get(4) == Some(&"1")))
    }

    /// Writes the alignment into a character actor (see [`Actor::alignment`]); the fourth part stays as it was.
    pub fn set_alignment(&mut self, side: i64, grade: i64, dishonored: bool) {
        let Some(field) = self.fields.get_mut(8) else {
            return;
        };
        let level_and_id = field.split(',').nth(3).unwrap_or("0").to_owned();
        *field = format!("{side},0,{grade},{level_and_id}{}", if dishonored { ",1" } else { "" });
    }

    /// Writes the walking speed of a character actor (a ghost is slower: `-40`). It is the field before the mount look.
    pub fn set_speed(&mut self, speed: i32) {
        let Some(i) = self.fields.len().checked_sub(4) else { return };
        if self.kind().is_some_and(|k| matches!(k, ActorKind::Character { .. })) {
            self.fields[i] = speed.to_string();
        }
    }

    /// Writes the look of the mount the character rides (empty: on foot) in the mount field of a character actor.
    pub fn set_mount(&mut self, look: &str) {
        let Some(i) = self.fields.len().checked_sub(3) else { return };
        if self.kind().is_some_and(|k| matches!(k, ActorKind::Character { .. })) {
            self.fields[i] = look.to_owned();
        }
    }

    /// Puts the actor on `cell` facing `direction` (the other fields stay as they came).
    pub fn set_place(&mut self, cell: CellId, direction: u8) {
        if let Some(field) = self.fields.get_mut(0) {
            *field = cell.to_string();
        }
        if let Some(field) = self.fields.get_mut(1) {
            *field = direction.to_string();
        }
    }

    /// Builds an NPC (for fake servers and tests).
    pub fn npc(id: i64, model: u32, cell: CellId, direction: u8, sprite: SpriteId) -> Self {
        let fields = vec![
            cell.to_string(),
            direction.to_string(),
            "0".into(),
            id.to_string(),
            model.to_string(),
            "-4".into(),
            format!("{sprite}^100"),
            "0".into(),
            "-1".into(),
            "-1".into(),
            "-1".into(),
            ",,,,".into(),
            String::new(),
            "0".into(),
        ];
        Actor { fields }
    }

    /// Builds a monster group (for fake servers and tests).
    pub fn monster_group(id: i64, cell: CellId, direction: u8, monsters: &[(u32, SpriteId, u32)]) -> Self {
        let list = |f: &dyn Fn(&(u32, SpriteId, u32)) -> String| monsters.iter().map(f).collect::<Vec<_>>().join(",");
        let mut fields = vec![
            cell.to_string(),
            direction.to_string(),
            "0".into(),
            id.to_string(),
            list(&|m| m.0.to_string()),
            "-3".into(),
            list(&|m| format!("{}^100", m.1)),
            list(&|m| m.2.to_string()),
        ];
        for _ in monsters {
            fields.push("-1,-1,-1".into());
            fields.push("0,0,0,0".into());
        }
        fields.push(String::new());
        Actor { fields }
    }
}

/// Reads the accessory look list (`weapon,hat,cape,pet,shield` in hexadecimal).
pub fn read_accessories(s: &str) -> Vec<Option<u32>> {
    if s.is_empty() {
        return Vec::new();
    }
    s.split(',')
        .map(|a| {
            let number = a.split('~').next().unwrap_or("");
            u32::from_str_radix(number.trim(), 16).ok()
        })
        .collect()
}

pub fn write_accessories(a: &[Option<u32>]) -> String {
    let mut v: Vec<String> = a.iter().map(|x| x.map(|n| format!("{n:x}")).unwrap_or_default()).collect();
    while v.len() < 5 {
        v.push(String::new());
    }
    v.join(",")
}

/// A `GM` item: enters (`+`), changes (`~`) or leaves (`-id`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActorChange {
    Enter(Actor),
    Change(Actor),
    Leave(i64),
    /// Item that does not start with `+`, `~` or `-number` (or is empty): kept as it came.
    Raw(String),
}

impl ActorChange {
    pub fn read(s: &str) -> Self {
        if let Some(r) = s.strip_prefix('+') {
            ActorChange::Enter(Actor::read(r))
        } else if let Some(r) = s.strip_prefix('~') {
            ActorChange::Change(Actor::read(r))
        } else if let Some(id) = s.strip_prefix('-').and_then(|r| r.parse().ok()) {
            ActorChange::Leave(id)
        } else {
            ActorChange::Raw(s.to_owned())
        }
    }

    pub fn write(&self) -> String {
        match self {
            ActorChange::Enter(a) => format!("+{}", a.write()),
            ActorChange::Change(a) => format!("~{}", a.write()),
            ActorChange::Leave(id) => format!("-{id}"),
            ActorChange::Raw(s) => s.clone(),
        }
    }
}

// ---------------------------------------------------------------- objects (GDF, GDO)

/// State of the interactive object of a cell (`GDF|cell;state;interactive`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InteractiveState {
    pub cell: CellId,
    /// Frame or animation state of the object.
    pub state: u32,
    /// Whether it can be used now; none when the field did not come.
    pub interactive: Option<bool>,
}

impl InteractiveState {
    pub fn read(s: &str) -> Option<Self> {
        let c: Vec<&str> = s.split(';').collect();
        Some(InteractiveState {
            cell: c.first()?.parse().ok()?,
            state: c.get(1)?.parse().ok()?,
            interactive: c.get(2).map(|x| *x == "1"),
        })
    }
    pub fn write(&self) -> String {
        match self.interactive {
            Some(i) => format!("{};{};{}", self.cell, self.state, u8::from(i)),
            None => format!("{};{}", self.cell, self.state),
        }
    }
}

/// States an interactive object goes through, as the frame number of `GDF`.
pub mod object_state {
    pub const READY: u32 = 1;
    pub const LOCKED: u32 = 2;
    pub const IN_USE: u32 = 3;
    pub const NOT_READY: u32 = 4;
    pub const READYING: u32 = 5;
}

/// Game action kind of a skill being used on an object.
pub const ACTION_SKILL_USE: i32 = 501;

/// An actor started to use a skill on the object of a cell (`GA<action>;501;<actor>;<cell>,<time>[,<animation>]`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillUse {
    pub actor: i64,
    pub cell: CellId,
    /// How long it takes, in milliseconds.
    pub duration_ms: u64,
    /// Animation the actor plays meanwhile, when the server names one.
    pub animation: Option<u32>,
}

impl SkillUse {
    /// Reads the fields of a game action of kind [`ACTION_SKILL_USE`]; none for any other kind or a broken one.
    pub fn read(kind: i32, fields: &[String]) -> Option<Self> {
        if kind != ACTION_SKILL_USE {
            return None;
        }
        let [actor, rest] = fields else { return None };
        let mut c = rest.split(',');
        Some(SkillUse {
            actor: actor.parse().ok()?,
            cell: c.next()?.parse().ok()?,
            duration_ms: c.next()?.parse().ok()?,
            animation: match c.next() {
                Some(a) => Some(a.parse().ok()?),
                None => None,
            },
        })
    }

    pub fn fields(&self) -> Vec<String> {
        let mut rest = format!("{},{}", self.cell, self.duration_ms);
        if let Some(a) = self.animation {
            rest.push_str(&format!(",{a}"));
        }
        vec![self.actor.to_string(), rest]
    }
}

/// One side of the flag of a fight on the map (`Gc+`): who stands for it, on which cell, and how it is drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlagSide {
    pub id: i64,
    pub cell: i32,
    /// The two numbers the client draws the side with, as written (`0;-1`).
    pub look: String,
}

/// Object placed on the ground or removed (`GDO+cell;item;extra` or `GDO-cell`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroundObject {
    /// True for `+` (placed), false for `-` (removed).
    pub placed: bool,
    pub cell: CellId,
    /// Fields after the cell (item model and an extra number), as they came.
    pub rest: Vec<String>,
}

impl GroundObject {
    pub fn model(&self) -> Option<u32> {
        field(&self.rest, 0)
    }
}

// ---------------------------------------------------------------- stats (As)

/// Character stats (`As`): groups separated by `|`, values by `,`. The groups stay as they came; the methods read the
/// ones the minimal UI uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stats {
    pub groups: Vec<String>,
}

/// Indices of the `As` groups (see specification 11).
mod group {
    pub const EXPERIENCE: usize = 0;
    pub const KAMAS: usize = 1;
    pub const CAPITAL: usize = 2;
    pub const SPELL_POINTS: usize = 3;
    pub const ALIGNMENT: usize = 4;
    pub const LIFE: usize = 5;
    pub const ENERGY: usize = 6;
    pub const INITIATIVE: usize = 7;
    pub const PROSPECTING: usize = 8;
    pub const AP: usize = 9;
    pub const MP: usize = 10;
    pub const STRENGTH: usize = 11;
}

/// The alignment group of the sheet (`side~side,level,grade,honor,dishonor,wings`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SheetAlignment {
    pub side: i64,
    pub level: i64,
    pub grade: i64,
    pub honor: i64,
    pub dishonor: i64,
    pub wings: bool,
}

/// A stat in parts: base, equipment, gifts, effects and (when present) total.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Stat {
    pub base: i64,
    pub equipment: i64,
    pub gifts: i64,
    pub effects: i64,
    pub total: Option<i64>,
}

impl Stat {
    /// Total: the field when present; otherwise the sum of the parts.
    pub fn value(&self) -> i64 {
        self.total.unwrap_or(self.base + self.equipment + self.gifts + self.effects)
    }
}

impl Stats {
    pub fn read(s: &str) -> Self {
        Stats { groups: s.split('|').map(str::to_owned).collect() }
    }
    pub fn write(&self) -> String {
        self.groups.join("|")
    }
    fn numbers(&self, g: usize) -> Vec<i64> {
        self.groups.get(g).map(|x| x.split(',').filter_map(|n| n.trim().parse().ok()).collect()).unwrap_or_default()
    }
    fn one(&self, g: usize) -> Option<i64> {
        self.numbers(g).first().copied()
    }
    /// Experience: current, level minimum, next level minimum.
    pub fn experience(&self) -> Option<(i64, i64, i64)> {
        let n = self.numbers(group::EXPERIENCE);
        Some((*n.first()?, *n.get(1)?, *n.get(2)?))
    }
    pub fn kamas(&self) -> Option<i64> {
        self.one(group::KAMAS)
    }
    pub fn capital(&self) -> Option<i64> {
        self.one(group::CAPITAL)
    }
    pub fn spell_points(&self) -> Option<i64> {
        self.one(group::SPELL_POINTS)
    }
    /// The alignment group: side, level, grade, honor, dishonor and wings.
    pub fn alignment(&self) -> Option<SheetAlignment> {
        let text = self.groups.get(group::ALIGNMENT)?;
        let (side, rest) = text.split_once('~')?;
        let n: Vec<i64> = rest.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        if n.len() < 6 {
            return None;
        }
        Some(SheetAlignment {
            side: side.trim().parse().ok()?,
            level: n[1],
            grade: n[2],
            honor: n[3],
            dishonor: n[4],
            wings: n[5] == 1,
        })
    }
    /// Current and maximum life.
    pub fn life(&self) -> Option<(i64, i64)> {
        let n = self.numbers(group::LIFE);
        Some((*n.first()?, *n.get(1)?))
    }
    pub fn energy(&self) -> Option<(i64, i64)> {
        let n = self.numbers(group::ENERGY);
        Some((*n.first()?, *n.get(1)?))
    }
    pub fn initiative(&self) -> Option<i64> {
        self.one(group::INITIATIVE)
    }
    pub fn prospecting(&self) -> Option<i64> {
        self.one(group::PROSPECTING)
    }
    fn stat(&self, g: usize) -> Option<Stat> {
        let n = self.numbers(g);
        Some(Stat {
            base: *n.first()?,
            equipment: *n.get(1)?,
            gifts: *n.get(2)?,
            effects: *n.get(3)?,
            total: n.get(4).copied(),
        })
    }
    pub fn ap(&self) -> Option<Stat> {
        self.stat(group::AP)
    }
    pub fn mp(&self) -> Option<Stat> {
        self.stat(group::MP)
    }
    /// Strength, vitality, wisdom, chance, agility, intelligence (in this order, from group 11 on).
    pub fn traits(&self) -> Vec<Stat> {
        (0..6).filter_map(|k| self.stat(group::STRENGTH + k)).collect()
    }

    /// Builds minimal stats (for fake servers, tests and the game server's new characters): experience, kamas, capital, spell points, neutral alignment,
    /// life, energy, initiative, prospecting, AP, MP and six characteristics.
    pub fn minimal(life: (i64, i64), ap: i64, mp: i64, kamas: i64) -> Self {
        let mut g = vec![
            "0,0,110".to_owned(),
            kamas.to_string(),
            "0".into(),
            "0".into(),
            "0~0,0,0,0,0,0".into(),
            format!("{},{}", life.0, life.1),
            "10000,10000".into(),
            "100".into(),
            "100".into(),
            format!("{ap},0,0,0,{ap}"),
            format!("{mp},0,0,0,{mp}"),
        ];
        for _ in 0..6 {
            g.push("0,0,0,0".into());
        }
        Stats { groups: g }
    }
}

/// What the worn objects add to the sheet, as the equipment part of each stat of `As`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Equipment {
    pub ap: i64,
    pub mp: i64,
    pub initiative: i64,
    pub prospecting: i64,
    /// Strength, vitality, wisdom, chance, agility, intelligence (the order of `Stats::traits`).
    pub traits: [i64; 6],
}

impl Stats {
    /// Puts the alignment group in the sheet: `side~side,level,grade,honor,dishonor,wings`.
    pub fn with_alignment(mut self, a: &SheetAlignment) -> Self {
        let wings = i32::from(a.wings);
        self.put(
            group::ALIGNMENT,
            format!("{side}~{side},{},{},{},{},{wings}", a.level, a.grade, a.honor, a.dishonor, side = a.side),
        );
        self
    }

    /// Puts the energy and its maximum in the sheet (`energy,max`); a character dead by energy sends its own value.
    pub fn with_energy(mut self, energy: i64, max: i64) -> Self {
        self.put(group::ENERGY, format!("{energy},{max}"));
        self
    }

    /// Puts the unspent characteristic points and spell points on the sheet (spec 42 §3, groups 2 and 3).
    pub fn with_points(mut self, capital: i64, spell_points: i64) -> Self {
        self.put(group::CAPITAL, capital.to_string());
        self.put(group::SPELL_POINTS, spell_points.to_string());
        self
    }

    /// Adds the equipment to a sheet made by `minimal`: AP and MP keep their base and show the equipment and the total;
    /// initiative and prospecting are sent as base plus equipment (they are single numbers); each trait shows its
    /// equipment part.
    pub fn with_equipment(mut self, e: &Equipment) -> Self {
        for (g, eq) in [(group::AP, e.ap), (group::MP, e.mp)] {
            let base = self.one(g).unwrap_or(0);
            self.put(g, format!("{base},{eq},0,0,{}", base + eq));
        }
        for (g, eq) in [(group::INITIATIVE, e.initiative), (group::PROSPECTING, e.prospecting)] {
            let base = self.one(g).unwrap_or(0);
            self.put(g, (base + eq).to_string());
        }
        for (k, eq) in e.traits.iter().enumerate() {
            self.put(group::STRENGTH + k, format!("0,{eq},0,0"));
        }
        self
    }
    /// Puts the initiative and the prospecting the sheet shows (single numbers): the game shows the initiative of its formula
    /// (the life left, the equipment and the characteristics) and the prospecting with a tenth of the chance added.
    pub fn with_initiative_and_prospecting(mut self, initiative: i64, prospecting: i64) -> Self {
        self.put(group::INITIATIVE, initiative.to_string());
        self.put(group::PROSPECTING, prospecting.to_string());
        self
    }
    /// Puts the base part (bought with characteristic points) of the six characteristics, in the order of
    /// `Stats::traits`, keeping the equipment part each one already shows.
    pub fn with_base_traits(mut self, base: &[i64; 6]) -> Self {
        for (k, base) in base.iter().enumerate() {
            let eq = self.numbers(group::STRENGTH + k).get(1).copied().unwrap_or(0);
            self.put(group::STRENGTH + k, format!("{base},{eq},0,0"));
        }
        self
    }
    fn put(&mut self, g: usize, text: String) {
        if let Some(slot) = self.groups.get_mut(g) {
            *slot = text;
        }
    }
}

// ---------------------------------------------------------------- spells (SL)

/// A spell the character knows (`id~level~position`, position in hexadecimal; outside the bar the server uses a high
/// number).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LearnedSpell {
    pub id: u32,
    pub level: u8,
    /// Position on the bar (1 to 30) as it came, in hexadecimal.
    pub position: String,
}

impl LearnedSpell {
    /// Position on the bar, if it is on it (1 to 30).
    pub fn in_bar(&self) -> Option<u8> {
        u8::from_str_radix(&self.position, 16).ok().filter(|p| (1..=30).contains(p))
    }
    pub fn read(s: &str) -> Option<Self> {
        let mut c = s.split('~');
        Some(LearnedSpell {
            id: c.next()?.parse().ok()?,
            level: c.next()?.parse().ok()?,
            position: c.next().unwrap_or("").to_owned(),
        })
    }
    pub fn write(&self) -> String {
        format!("{}~{}~{}", self.id, self.level, self.position)
    }
}

// ---------------------------------------------------------------- info and chat

/// Chat message (`cMK<channel>|<id>|<name>|<text>[|<extra>]`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatMessage {
    /// Channel: empty for the map channel; one symbol for the others (group, guild, trade...).
    pub channel: String,
    pub id: i64,
    pub name: String,
    pub text: String,
    /// Fields after the text (mentioned objects), as they came.
    pub extra: Vec<String>,
}

impl ChatMessage {
    pub fn read(r: &str) -> Option<Self> {
        let (channel, rest) = r.split_once('|')?;
        let mut c = rest.splitn(4, '|');
        let id = c.next()?.parse().ok()?;
        let name = c.next()?.to_owned();
        let text = c.next()?.to_owned();
        let extra = c.next().map(|e| e.split('|').map(str::to_owned).collect()).unwrap_or_default();
        Some(ChatMessage { channel: channel.to_owned(), id, name, text, extra })
    }
    pub fn write(&self) -> String {
        let mut s = format!("cMK{}|{}|{}|{}", self.channel, self.id, self.name, self.text);
        for e in &self.extra {
            s.push('|');
            s.push_str(e);
        }
        s
    }
}

#[cfg(test)]
mod fight_team_tests {
    use super::Actor;

    #[test]
    fn a_fighter_line_names_its_side_in_the_last_field_of_a_monster_and_after_the_stats_of_a_character() {
        let monster = Actor::read("270;1;0;-2000;973;-2;1234^100;1;ff0000;-1;-1;0,0,0,0;17;4;3;1");
        assert_eq!(monster.fight_team(), Some(1));
        let hero = Actor::read("5;1;0;1;N;8;80^100;0;1;0,0,0,0;-1;-1;-1;,,,,;50;0;0;0;0;0;0;0;0;0;1");
        assert_eq!(hero.fight_team(), Some(1));
        // a map line has no side, and a number that is no side is none
        let on_the_map = Actor::read("309;1;0;1;N;8;80^100;0;0,0,0,0;-1;-1;-1;,,,,;0;;;;;0;;0;");
        assert_eq!(on_the_map.fight_team(), None);
        let odd = Actor::read("270;1;0;-2000;973;-2;1234^100;1;ff0000;-1;-1;0,0,0,0;17;4;3;9");
        assert_eq!(odd.fight_team(), None);
    }

    #[test]
    fn a_fighter_on_foot_has_no_mount_and_a_riding_one_has_the_colors_after_its_side() {
        let on_foot = Actor::read("325;1;0;1;Hero;8;80^100;0;200;0,0,0,201;-1;-1;-1;;1033;0;0;0;0;0;0;0;0;0;0");
        assert_eq!(on_foot.fight_team(), Some(0));
        assert_eq!(on_foot.mount(), None, "a resistance of the fight line is no mount");
        let riding = Actor::read("325;1;0;1;Hero;8;80^100;0;200;0,0,0,201;-1;-1;-1;;1033;0;0;0;0;0;0;0;0;0;1;a,b,c");
        assert_eq!(riding.fight_team(), Some(1));
        assert_eq!(riding.mount(), Some("a,b,c"));
        let map = Actor::read("409;1;0;1;Hero;8;80^100;0;0,0,0,0;-1;-1;-1;,,,,;0;;;;;0;;0;");
        assert_eq!(map.mount(), None);
    }

    #[test]
    fn a_character_line_of_a_fight_has_its_colors_and_accessories_one_field_after_the_map_line() {
        use crate::ids::Color;
        let fight =
            Actor::read("411;1;0;1;Hero;8;80^100;0;200;0,0,0,201;ff0000;-1;a0b0c;1f4,2a,,,;50;6;3;0;0;0;0;0;0;0;0");
        assert_eq!(fight.colors(), Some([Color(Some(0xff0000)), Color(None), Color(Some(0xa0b0c))]));
        assert_eq!(fight.accessories(), vec![Some(0x1f4), Some(0x2a), None, None, None]);
        let map = Actor::read("309;1;0;1;N;8;80^100;0;0,0,0,0;ff0000;-1;a0b0c;1f4,2a,,,;0;;;;;0;;0;");
        assert_eq!(map.colors(), Some([Color(Some(0xff0000)), Color(None), Color(Some(0xa0b0c))]));
        assert_eq!(map.accessories(), vec![Some(0x1f4), Some(0x2a), None, None, None]);
    }
}
