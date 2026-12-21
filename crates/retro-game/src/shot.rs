//! Frames without server and without window, to check the drawing with the real data pack (C13, C15, C16, C19): the
//! map with a character standing on a cell, and, on request, two fight frames (placement, and a turn with the range of
//! a spell shown). Used by `client --shot`. With the synthetic pack it is what the tests run.

use crate::compositor::{CpuCompositor, Painter};
use crate::grid::Grid;
use crate::resources::Resources;
use crate::state::{CurrentMap, GameState};
use crate::ui::{Screen, Ui};
use crate::{synthetic, texts};
use retro_data::png::Image;
use retro_data::typed_lang::SpellLevel;
use retro_protocol::fight::{FightJoin, FightPlaces, FighterTurnState};
use retro_protocol::ids::{CellId, Color, SpriteId};
use retro_protocol::map::{Actor, ActorChange, LearnedSpell};
use retro_protocol::ServerMessage as S;

/// Character sprite tried first (breed 8, male: `80`), then the synthetic avatar.
pub const DEFAULT_SPRITES: [u32; 2] = [80, synthetic::AVATAR_SPRITE];
/// Character id in the frames.
pub const ME: i64 = 1;
/// Monster id in the fight frames.
pub const MONSTER: i64 = -1;
/// Frames of the login screens drawn from the pack.
pub const SCREEN_LOGIN: &str = "screen-login.png";
pub const SCREEN_CHARACTERS: &str = "screen-characters.png";

#[derive(Debug, Clone)]
pub struct ShotOptions {
    pub map: u32,
    pub cell: Option<i32>,
    pub sprite: Option<u32>,
    pub fight: bool,
    /// Game clock of the frame (animated graphics move with it).
    pub now_ms: u64,
    /// Spell effect (`feiticos/<n>`) shown halfway in the fight frame instead of the default one (e.g. a particle
    /// effect, to check its executor).
    pub effect: Option<u32>,
    /// Only the animations of the twelve classes ([`class_frames`]), to compare them with the game.
    pub classes: bool,
}

/// The animations of a class figure drawn by [`class_frames`]: standing, walking, running, the attacks and spell casts
/// (`anim0` to `anim8`), the bonus, the hit and the death.
pub const CLASS_ANIMATIONS: [&str; 15] = [
    "static", "walk", "run", "anim0", "anim1", "anim2", "anim3", "anim4", "anim5", "anim6", "anim7", "anim8", "bonus",
    "hit", "die",
];
/// Moments of each animation drawn, in milliseconds from its start.
pub const CLASS_MOMENTS: [u64; 4] = [0, 150, 300, 600];
/// Side of the square cut around the figure.
const CLASS_CUT: u32 = 160;

/// For each class (male figure `<class>0` of the pack) and each of [`CLASS_ANIMATIONS`] at each of [`CLASS_MOMENTS`],
/// the square around the character: `classe-<class>-<animation>-<moment>.png`.
fn class_frames(ui: &Ui, game: &mut GameState, rec: &mut Resources, cell: i32) -> Vec<(String, Image)> {
    let mut out = Vec::new();
    let Some((cx, cy)) = game.map.as_ref().map(|m| m.grid.center(cell)) else { return out };
    for class in 1..=12u32 {
        let sprite = class * 10;
        if rec.sprite(sprite).is_none() {
            continue;
        }
        for action in CLASS_ANIMATIONS {
            for t in CLASS_MOMENTS {
                let start = 10_000;
                game.now_ms = start + t;
                if let Some(a) = game.actors.get_mut(&ME) {
                    a.sprite = sprite;
                    a.action = action.into();
                    a.direction = 1;
                    a.animator = crate::animation::Animator::new(start, true);
                }
                let frame = draw(ui, game, rec);
                let x = (cx as i64 - i64::from(CLASS_CUT) / 2).max(0) as u32;
                let y = (cy as i64 - i64::from(CLASS_CUT) * 3 / 4).max(0) as u32;
                if let Some(cut) = frame.crop(x, y, CLASS_CUT, CLASS_CUT) {
                    out.push((format!("classe-{class}-{action}-{t}.png"), cut));
                }
            }
        }
    }
    out
}

/// Walkable, non-edge cell nearest to the middle of the map (by cell number).
fn middle_cell(g: &Grid) -> Option<i32> {
    let mid = g.count() as i32 / 2;
    (0..g.count() as i32).filter(|&c| g.walkable(c, false) && !g.on_edge(c)).min_by_key(|&c| (c - mid).abs())
}

fn near(g: &Grid, c: i32, n: usize, skip: &[i32]) -> Vec<i32> {
    let mut v: Vec<i32> =
        (0..g.count() as i32).filter(|&x| g.walkable(x, true) && !g.on_edge(x) && !skip.contains(&x)).collect();
    v.sort_by_key(|&x| (g.distance(c, x), x));
    v.truncate(n);
    v
}

fn draw(ui: &Ui, game: &GameState, rec: &mut Resources) -> Image {
    let scene = ui.scene(game, Some(&mut *rec));
    CpuCompositor::default().draw(&scene, rec).clone()
}

/// The frames, named: `screen-login.png` and `screen-characters.png` (login screens from the pack), `map-<id>.png` (map
/// with the game bar), and with `fight`: `fight-<id>-placement.png`, `fight-<id>-turn.png` (the turn one with a spell
/// effect playing on the target), `fight-<id>-sheet.png` and, with challenges, `fight-<id>-challenge.png`.
pub fn frames(rec: &mut Resources, o: &ShotOptions) -> Result<Vec<(String, Image)>, String> {
    let plain = rec.map(o.map, None).ok_or_else(|| texts::map_not_in_pack(i64::from(o.map)))?;
    let grid = Grid::from_cells(plain.width, plain.height, &plain.cells);
    let cell = match o.cell {
        Some(c) => c,
        None => middle_cell(&grid).ok_or_else(|| texts::map_not_in_pack(i64::from(o.map)))?,
    };
    let sprite = o
        .sprite
        .or_else(|| DEFAULT_SPRITES.iter().copied().find(|s| rec.sprite(*s).is_some()))
        .unwrap_or(synthetic::AVATAR_SPRITE);
    let mut game = GameState::new(7);
    game.now_ms = o.now_ms;
    game.me = Some(ME);
    game.map = Some(CurrentMap { id: plain.id, plain, grid: grid.clone() });
    let me = Actor::character(
        ME,
        texts::SHOT_CHARACTER,
        8,
        0,
        CellId(cell as u16),
        1,
        SpriteId(sprite),
        [Color::NONE; 3],
        &[],
    );
    game.apply(&S::MapActors(vec![ActorChange::Enter(me)]));
    let mut ui = Ui::new(Some(&mut *rec));
    if o.classes {
        ui.screen = Screen::Game;
        return Ok(class_frames(&ui, &mut game, rec, cell));
    }
    // the login screens drawn from the pack (templates, program art and styles)
    ui.account = texts::SHOT_ACCOUNT.into();
    ui.password = texts::SHOT_ACCOUNT.into();
    let mut out = vec![(SCREEN_LOGIN.to_owned(), draw(&ui, &game, rec))];
    ui.screen = Screen::Characters;
    ui.characters = vec![retro_protocol::server::CharacterSummary {
        id: retro_protocol::ids::CharacterId(ME),
        name: texts::SHOT_CHARACTER.into(),
        level: 1,
        sprite: SpriteId(sprite),
        colors: [Color::NONE; 3],
        equipment: String::new(),
        merchant: false,
        server: retro_protocol::ids::ServerId(1),
        rest: Vec::new(),
    }];
    out.push((SCREEN_CHARACTERS.to_owned(), draw(&ui, &game, rec)));
    // the other login screens, as they open (one server on, a place in the queue); they go last in the list
    let mut others = Vec::new();
    // the real list of the login: 601 is up, the others are closed (the mark goes on 601)
    ui.servers = [(601, 1), (612, 0), (613, 0), (614, 0), (616, 0)]
        .into_iter()
        .map(|(id, state)| retro_protocol::server::ServerStatus {
            id: retro_protocol::ids::ServerId(id),
            state,
            completeness: 0,
            can_enter: state == 1,
        })
        .collect();
    ui.queue = Some((3, 12));
    // the creation with two colours chosen and the third being set
    ui.new_colors = [
        retro_protocol::ids::Color(Some(0xD0_40_20)),
        retro_protocol::ids::Color(Some(0x30_60_C0)),
        retro_protocol::ids::Color::NONE,
    ];
    ui.color_slot = 2;
    for (screen, file) in [
        (Screen::Servers, "screen-servers.png"),
        (Screen::Creation, "screen-creation.png"),
        (Screen::Nickname, "screen-nickname.png"),
        (Screen::Queue, "screen-queue.png"),
    ] {
        ui.screen = screen;
        others.push((file.to_owned(), draw(&ui, &game, rec)));
    }
    // the stats window over the map, with a sheet that has points to spend
    ui.screen = Screen::Game;
    let mut sheet = retro_protocol::map::Stats::minimal((55, 55), 6, 3, 1200);
    sheet.groups[0] = "350,110,650".into();
    sheet.groups[2] = "5".into();
    for (i, v) in ["12,3,0,0", "20,0,0,5", "0,0,0,0", "4,0,0,0", "8,2,0,0", "0,0,0,0"].iter().enumerate() {
        sheet.groups[11 + i] = (*v).into();
    }
    game.stats = Some(sheet);
    game.level = 3;
    ui.toggle(crate::windows::Kind::Stats, &mut game);
    others.push(("window-attributes.png".to_owned(), draw(&ui, &game, rec)));
    // the spells window: the first spells of the lang, one of them already raised
    let known: Vec<u32> = rec.lang.spells.values().filter(|s| s.level(1).is_some()).map(|s| s.id).take(6).collect();
    game.spells = known
        .iter()
        .enumerate()
        .map(|(i, id)| LearnedSpell { id: *id, level: if i == 1 { 3 } else { 1 }, position: format!("{:x}", i + 1) })
        .collect();
    if let Some(s) = &mut game.stats {
        s.groups[3] = "2".into();
    }
    ui.toggle(crate::windows::Kind::Spells, &mut game);
    others.push(("window-spells.png".to_owned(), draw(&ui, &game, rec)));
    ui.window = None;
    game.spells.clear();
    // the inventory window: some items of the lang whose icon is in the pack, two of them worn
    let models: Vec<(u32, u32)> = rec.lang.items.items.values().map(|i| (i.id, i.kind)).collect();
    let with_icon: Vec<(u32, u32)> =
        models.into_iter().filter(|(id, _)| crate::windows::item_icon(rec, *id, 30.0).is_some()).take(60).collect();
    let mut taken = Vec::new();
    let mut id = 0;
    for (model, kind) in with_icon.iter().copied() {
        let place = crate::character::slot_of_kind(kind, |p| !taken.contains(&p)).filter(|p| !taken.contains(p));
        // one worn item per equipment kind (up to four); the rest goes to the bag
        let position = place.filter(|_| taken.len() < 4);
        if position.is_none() && id >= 14 {
            continue;
        }
        taken.extend(position);
        id += 1;
        let quantity = if position.is_none() && id % 3 == 0 { 12 } else { 1 };
        game.items.insert(
            id,
            retro_protocol::inventory::CarriedItem { id, model, quantity, position, effects: String::new() },
        );
    }
    game.pods = Some((310, 1000));
    ui.toggle(crate::windows::Kind::Inventory, &mut game);
    others.push(("window-inventory.png".to_owned(), draw(&ui, &game, rec)));
    ui.window = None;
    game.items.clear();
    game.pods = None;
    // a guild (made-up name and members: a guild only exists on a server)
    {
        use retro_protocol::inventory::GuildMember;
        let member = |id: i64, name: &str, level: u32, rank: u32, on: u8| {
            GuildMember::read(&format!("{id};{name};{level};{sprite};{rank};0;0;1;{on};0;0"))
        };
        let members: Vec<GuildMember> =
            [member(ME, texts::SHOT_CHARACTER, 3, 3, 1), member(901, "Ayla", 42, 1, 1), member(902, "Borin", 17, 2, 0)]
                .into_iter()
                .flatten()
                .collect();
        game.apply(&S::GuildJoined { name: "Flowerbed Guardians".into(), rest: "1|0|1|16777215|1".into() });
        game.apply(&S::GuildGeneral { valid: false, level: 4, experience: (5000, 6200, 9000) });
        game.apply(&S::GuildMembers(members));
        ui.toggle(crate::windows::Kind::Guild, &mut game);
        // the second member is picked: its row offers to kick
        if let Some(w) = &mut ui.window {
            w.selected = Some(1);
        }
        others.push(("guild.png".to_owned(), draw(&ui, &game, rec)));
        ui.window = None;
        game.guild = None;
    }
    // the world-map panel of the map of the frame
    ui.toggle(crate::windows::Kind::WorldMap, &mut game);
    others.push(("world-map.png".to_owned(), draw(&ui, &game, rec)));
    // the world map lives in the travel panels, not in `window`: toggled again, it closes
    ui.toggle(crate::windows::Kind::WorldMap, &mut game);
    ui.window = None;
    // the character sitting (the held pose of the "sit" emote), turned to the other side, with the emotes panel closed
    {
        let before = game.actors.get(&ME).map(|a| (a.action.clone(), a.direction));
        if let Some(a) = game.actors.get_mut(&ME) {
            a.action = "emoteStatic1".into();
            a.direction = 3;
        }
        others.push(("emote-sentado.png".to_owned(), draw(&ui, &game, rec)));
        if let (Some(a), Some((action, direction))) = (game.actors.get_mut(&ME), before) {
            a.action = action;
            a.direction = direction;
        }
    }
    // a group of three led by the character (made-up members: a group only exists on a server)
    {
        use retro_protocol::inventory::PartyMember;
        let member = |id: i64, name: &str, life: i64, level: u32| {
            PartyMember::read(&format!("{id};{name};{sprite};-1;-1;-1;,,,,;{life},120;{level};100;100;0"))
        };
        let members: Vec<PartyMember> =
            [member(ME, texts::SHOT_CHARACTER, 55, 3), member(901, "Ayla", 120, 42), member(902, "Borin", 18, 17)]
                .into_iter()
                .flatten()
                .collect();
        game.apply(&S::PartyCreated(texts::SHOT_CHARACTER.to_owned()));
        game.apply(&S::PartyLeader(ME));
        let joined = S::PartyMembers { joined: true, members };
        game.apply(&joined);
        // the party panel at the side opens from the message, as in the game
        ui.message(&joined, &mut game);
        others.push(("group.png".to_owned(), draw(&ui, &game, rec)));
        ui.window = None;
        game.party = None;
        ui.message(&S::PartyLeft(String::new()), &mut game);
    }
    // friends and enemies (made-up names: the lists only exist on a server)
    {
        use retro_protocol::inventory::FriendEntry;
        let entry = |n: &str, d: &str| FriendEntry { nickname: n.into(), details: d.into() };
        game.apply(&S::FriendList {
            enemy: false,
            entries: vec![
                entry("north-friend", "?;Ayla;42;0;8;1;81"),
                entry("ferreiro-velho", ""),
                entry("neighbor", "?;Tester;?;-1;8;0;80"),
            ],
        });
        game.apply(&S::FriendList { enemy: true, entries: vec![entry("block-thief", "")] });
        ui.toggle(crate::windows::Kind::Friends, &mut game);
        if let Some(w) = &mut ui.window {
            w.input = "neighbor-new".into();
        }
        others.push(("amigos.png".to_owned(), draw(&ui, &game, rec)));
        ui.window = None;
        game.friends.clear();
        game.enemies.clear();
    }
    // the jobs: the first two jobs of the lang that have skills, with their first skills (made-up numbers)
    let with_skills: Vec<(u32, Vec<u32>)> = rec
        .lang
        .jobs
        .keys()
        .map(|j| (*j, rec.lang.skills.iter().filter(|(_, s)| s.job == *j).map(|(id, _)| *id).take(4).collect()))
        .filter(|(_, s): &(u32, Vec<u32>)| !s.is_empty())
        .take(2)
        .collect();
    if !with_skills.is_empty() {
        use retro_protocol::inventory::{JobProgress, JobSkill, JobSkills};
        let skills = with_skills.iter().map(|(job, list)| JobSkills {
            job: *job,
            skills: list
                .iter()
                .enumerate()
                .map(|(i, s)| JobSkill { skill: *s, params: if i % 2 == 0 { [1, 3, 0, 12000] } else { [2, 0, 0, 80] } })
                .collect(),
        });
        game.apply(&S::JobSkills(skills.collect()));
        let progress = with_skills.iter().enumerate().map(|(i, (job, _))| JobProgress {
            job: *job,
            level: 12 * (i as u32 + 1),
            experience: (1000, 1400, 2000),
        });
        game.apply(&S::JobProgress(progress.collect()));
        ui.toggle(crate::windows::Kind::Jobs, &mut game);
        others.push(("oficios.png".to_owned(), draw(&ui, &game, rec)));
        // its recipes tab and its options tab
        for (tab, frame) in [(1u8, "oficios-receitas.png"), (2, "oficios-opcoes.png")] {
            if let Some(w) = ui.window.as_mut() {
                w.tab = tab;
            }
            others.push((frame.to_owned(), draw(&ui, &game, rec)));
        }
        ui.window = None;
        game.jobs.clear();
    }
    // the quest book: the first quests of the lang, the first one picked at a step that has a description (the
    // objectives are left out: the lang does not say which ones belong to which step)
    let quest_ids: Vec<u32> = rec.lang.quests.names.keys().take(6).copied().collect();
    let step = rec.lang.quests.steps.iter().find(|(_, s)| s.description.len() > 40).map(|(id, _)| *id);
    if let (Some(first), Some(step)) = (quest_ids.first().copied(), step) {
        use retro_protocol::inventory::{QuestEntry, QuestStatus};
        let list =
            quest_ids.iter().enumerate().map(|(i, id)| QuestEntry { id: *id, finished: i == 3, rest: ";0;0".into() });
        game.apply(&S::QuestList(list.collect()));
        game.apply(&S::QuestStatus(QuestStatus {
            quest: first,
            flags: "0;0".into(),
            step,
            objectives: vec![],
            rest: vec![],
        }));
        ui.toggle(crate::windows::Kind::Quests, &mut game);
        // (the first quest is picked below, as before)
        if let Some(w) = &mut ui.window {
            w.selected = Some(0);
        }
        others.push(("missoes.png".to_owned(), draw(&ui, &game, rec)));
        ui.window = None;
        game.quests.clear();
        game.quest_status.clear();
    }
    // a dialog: the first NPC of the lang two cells away, saying the first question that takes no params, with
    // the first two answers of the lang
    let npc_model = rec.lang.npcs.npcs.values().find(|n| !n.name.is_empty()).map_or(1, |n| n.id);
    let plain = |min: usize| {
        rec.lang.dialogs.questions.iter().find(|(_, t)| !t.contains('#') && t.len() > min).map(|(id, _)| *id)
    };
    let question = plain(60).or_else(|| plain(0));
    let answers: Vec<u32> = rec.lang.dialogs.answers.keys().take(2).copied().collect();
    let npc_cell = grid.neighbor(grid.neighbor(cell, 1, true), 1, true);
    if let (Some(question), true) = (question, npc_cell >= 0) {
        const NPC: i64 = -50;
        let npc = Actor::npc(NPC, npc_model, CellId(npc_cell as u16), 3, SpriteId(sprite));
        game.apply(&S::MapActors(vec![ActorChange::Enter(npc)]));
        game.apply(&S::DialogStarted(NPC));
        game.apply(&S::DialogQuestion { question, params: vec![], answers });
        others.push(("dialogo.png".to_owned(), draw(&ui, &game, rec)));
        game.apply(&S::DialogEnded);
        // the box of a new level (`AN201`): the state it leaves is put back for the frames after it
        let (level, infos, notices) = (game.level, game.infos.len(), game.notice_texts.clone());
        if game.notice_texts.is_empty() {
            game.notice_texts = rec
                .lang
                .texts
                .iter()
                .filter(|(k, _)| k.as_str() == "NEW_LEVEL")
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
        }
        game.apply(&S::LevelUp(201));
        others.push(("nivel.png".to_owned(), draw(&ui, &game, rec)));
        game.level = level;
        game.level_up = None;
        game.infos.truncate(infos);
        game.notice_texts = notices;
        // the shop of the same NPC: the first items of the lang as offers, two things in the bag
        let offers: Vec<retro_protocol::inventory::ShopOffer> = rec
            .lang
            .items
            .items
            .values()
            .filter(|i| !i.name.is_empty())
            .take(8)
            .enumerate()
            .map(|(i, item)| retro_protocol::inventory::ShopOffer {
                model: item.id,
                effects: String::new(),
                currency: None,
                price: 10 * (i as i64 + 1) * (i as i64 + 1),
                rest: ";".into(),
            })
            .collect();
        let bag: Vec<retro_protocol::inventory::CarriedItem> = offers
            .iter()
            .take(2)
            .enumerate()
            .map(|(i, o)| retro_protocol::inventory::CarriedItem {
                id: i as u32 + 1,
                model: o.model,
                quantity: 3 * (i as u32 + 1),
                position: None,
                effects: String::new(),
            })
            .collect();
        game.apply(&S::ItemsAdded(bag));
        ui.message(&S::ExchangeStarted { kind: 0, target: Some(NPC) }, &mut game);
        game.apply(&S::ExchangeStarted { kind: 0, target: Some(NPC) });
        game.apply(&S::ShopOffers(offers));
        // the second thing the NPC sells is picked: the viewer shows it, with the button that buys it
        if let Some(w) = &mut ui.window {
            w.selected = Some(1);
        }
        others.push(("shop.png".to_owned(), draw(&ui, &game, rec)));
        ui.message(&S::ExchangeEnded(String::new()), &mut game);
        game.apply(&S::ExchangeEnded(String::new()));
        // a trade with the same stand-in as the other player: kamas and one thing from each side, both still to confirm
        let models: Vec<u32> = game.items.values().map(|i| i.model).collect();
        let asked = S::ExchangeAsked { from: NPC, to: ME, kind: 1 };
        ui.message(&asked, &mut game);
        game.apply(&asked);
        game.apply(&S::ExchangeStarted { kind: 1, target: None });
        game.apply(&S::TradeKamas { mine: true, kamas: 150 });
        game.apply(&S::TradeKamas { mine: false, kamas: 40 });
        let item = |item: u32, quantity: u32, model: Option<u32>| retro_protocol::inventory::TradeItem {
            add: true,
            item,
            quantity,
            model,
            effects: String::new(),
        };
        game.apply(&S::TradeItem { mine: true, item: item(1, 2, None) });
        if let Some(m) = models.last() {
            game.apply(&S::TradeItem { mine: false, item: item(9001, 1, Some(*m)) });
        }
        game.apply(&S::TradeReady { ready: true, player: NPC });
        // what the other side offers is picked: the viewer shows it
        if let Some(w) = &mut ui.window {
            w.picked_item = Some(9001);
        }
        others.push(("trade.png".to_owned(), draw(&ui, &game, rec)));
        ui.message(&S::ExchangeEnded(String::new()), &mut game);
        game.apply(&S::ExchangeEnded(String::new()));
        // the bank: the same bag, and three things and some kamas kept
        let kept: Vec<retro_protocol::inventory::CarriedItem> = models
            .iter()
            .rev()
            .chain(models.iter())
            .take(3)
            .enumerate()
            .map(|(i, m)| retro_protocol::inventory::CarriedItem {
                id: 500 + i as u32,
                model: *m,
                quantity: 5 * (i as u32 + 1),
                position: None,
                effects: String::new(),
            })
            .collect();
        let opened = S::ExchangeStarted { kind: 5, target: None };
        ui.message(&opened, &mut game);
        game.apply(&opened);
        game.apply(&S::BankContents { items: kept, kamas: 12_500 });
        // the first thing the bank holds is picked: the viewer shows it
        let first = game.bank.as_ref().and_then(|b| b.items.keys().next().copied());
        if let Some(w) = &mut ui.window {
            w.picked_item = first;
        }
        others.push(("banco.png".to_owned(), draw(&ui, &game, rec)));
        ui.message(&S::ExchangeEnded(String::new()), &mut game);
        game.apply(&S::ExchangeEnded(String::new()));
        game.items.clear();
        game.apply(&S::MapActors(vec![ActorChange::Leave(NPC)]));
    }
    // gathering: the first interactive object of the map in use, its notices in the chat box (a made-up job with
    // every skill of the object; on a map without objects the frame is the plain map)
    {
        use retro_protocol::map::{object_state, InteractiveState, SkillUse, ACTION_SKILL_USE};
        let cells = game.map.as_ref().map_or(0, |m| m.plain.cells.len() as i32);
        if let Some(cell) = (0..cells).find(|c| game.object_at(*c).is_some()) {
            let skills = game.object_at(cell).map(|o| o.1.clone()).unwrap_or_default();
            game.jobs.entry(1).or_default().skills = skills
                .iter()
                .map(|s| retro_protocol::inventory::JobSkill { skill: *s, params: [1, 3, 0, 12000] })
                .collect();
            let cell = retro_protocol::ids::CellId(cell as u16);
            let locked = InteractiveState { cell, state: object_state::LOCKED, interactive: Some(false) };
            game.apply(&S::MapObjects(vec![locked]));
            let u = SkillUse { actor: ME, cell, duration_ms: 12000, animation: None };
            game.apply(&S::GameAction { action: Some(0), kind: ACTION_SKILL_USE, fields: u.fields() });
            game.apply(&S::QuantityGained { actor: ME, quantity: 3 });
            game.show_notices();
        }
        others.push(("colheita.png".to_owned(), draw(&ui, &game, rec)));
        game.gathering = None;
        game.jobs.clear();
        game.objects.clear();
        game.chat.clear();
    }
    // a workbench: the first crafting skill of the lang with a recipe, its ingredients put (made-up items in the bag)
    {
        use retro_protocol::inventory::{CarriedItem, TradeItem, EXCHANGE_CRAFT};
        let recipe = rec.lang.skills.iter().find_map(|(id, s)| {
            let made = s.craftable.iter().find(|m| rec.lang.recipes.get(m).is_some_and(|r| r.len() >= 2))?;
            Some((*id, rec.lang.recipes[made].clone()))
        });
        if let Some((skill, parts)) = recipe {
            let opened = S::CraftStarted { kind: EXCHANGE_CRAFT, slots: parts.len() as u32 + 1, skill };
            ui.message(&opened, &mut game);
            game.apply(&opened);
            for (i, (model, quantity)) in parts.iter().enumerate() {
                let id = 700 + i as u32;
                let item =
                    CarriedItem { id, model: *model, quantity: quantity + 3, position: None, effects: String::new() };
                game.items.insert(id, item);
                let put = TradeItem { add: true, item: id, quantity: *quantity, model: None, effects: String::new() };
                game.apply(&S::TradeItem { mine: true, item: put });
            }
        }
        others.push(("bancada.png".to_owned(), draw(&ui, &game, rec)));
        ui.message(&S::ExchangeEnded(String::new()), &mut game);
        game.apply(&S::ExchangeEnded(String::new()));
        game.items.clear();
        game.chat.clear();
    }
    game.stats = None;
    game.level = 0;
    ui.screen = Screen::Game;
    // the map frame shows a four-digit life in the game bar (the heart counter), the case that overflowed the heart
    game.stats = Some(retro_protocol::map::Stats::minimal((3311, 3311), 6, 3, 1200));
    // and a few chat lines, a notice and two speakers, so the chat box shows text
    for (name, text) in [
        ("", texts::SHOT_CHAT_NOTICE),
        (texts::SHOT_CHARACTER, texts::SHOT_CHAT_LINE),
        ("Ayla", texts::SHOT_CHAT_REPLY),
    ] {
        game.chat.push(crate::state::ChatLine { channel: String::new(), name: name.into(), text: text.into() });
    }
    out.push((format!("map-{}.png", o.map), draw(&ui, &game, rec)));
    // the items page of the bar: two places with the model of an object the pack has an icon for
    let models: Vec<u32> = rec.lang.items.items.keys().copied().collect();
    if let Some(model) = models.into_iter().find(|m| crate::windows::item_icon(rec, *m, 24.0).is_some()) {
        game.shortcuts.insert(1, (model, String::new()));
        game.shortcuts.insert(2, (model, "x".into()));
        game.shortcut_tab = crate::state::ShortcutTab::Items;
        out.push((format!("map-{}-items.png", o.map), draw(&ui, &game, rec)));
        game.shortcuts.clear();
        game.shortcut_tab = crate::state::ShortcutTab::Spells;
    }
    game.chat.clear();
    game.stats = None;
    if !o.fight {
        out.extend(others);
        return Ok(out);
    }

    // fight: a monster from the lang whose sprite is in the pack (the synthetic one otherwise) a few cells away
    // (one that can stand still: some low sprite numbers are single-drawing helpers, not actors)
    let candidates: Vec<(u32, u32)> = rec.lang.monsters.monsters.values().map(|m| (m.id, m.sprite)).collect();
    let stands = |rec: &mut Resources, s: u32| {
        rec.sprite(s).is_some_and(|f| crate::animation::select(rec.sheet(f), "static", 1, "").is_some())
    };
    let (monster_kind, monster_sprite) =
        candidates.into_iter().find(|(_, s)| stands(rec, *s)).unwrap_or((1, synthetic::MONSTER_SPRITE));
    let mine = near(&grid, cell, 3, &[]);
    let far = grid.neighbor(grid.neighbor(grid.neighbor(cell, 1, true), 1, true), 1, true);
    let theirs = near(&grid, if far >= 0 { far } else { cell }, 3, &mine);
    let (Some(&a), Some(&b)) = (mine.first(), theirs.first()) else {
        out.extend(others);
        return Ok(out);
    };
    let join = FightJoin { state: 2, cancel_button: true, duel: false, spectator: false, time_ms: 0, kind: 4 };
    game.apply(&S::FightJoined(join));
    let ids = |v: &Vec<i32>| v.iter().map(|c| CellId(*c as u16)).collect::<Vec<_>>();
    game.apply(&S::FightPlaces(FightPlaces { teams: [ids(&mine), ids(&theirs)], my_team: 0 }));
    let monster =
        Actor::read(&format!("{b};5;0;{MONSTER};{monster_kind};-2;{monster_sprite}^100;1;-1;-1;-1;0,0,0,0;30;4;2;1"));
    game.apply(&S::MapActors(vec![ActorChange::Enter(monster)]));
    game.apply(&S::FightCells(vec![(ME, CellId(a as u16)), (MONSTER, CellId(b as u16))]));
    if let Some(x) = game.actors.get_mut(&ME) {
        x.cell = a;
    }
    out.push((format!("fight-{}-placement.png", o.map), draw(&ui, &game, rec)));

    // a turn: my spell 1 selected, its range shown
    let (spell, level) =
        rec.lang.spells.values().find_map(|s| Some((s.id, s.level(1)?.clone()))).unwrap_or((0, fallback_level()));
    game.spells = vec![LearnedSpell { id: spell, level: 1, position: "1".into() }];
    game.spell_levels.insert(spell, level);
    for m in [
        S::FightStarted,
        S::TurnOrder(vec![ME, MONSTER]),
        S::FighterStates(vec![
            // a part life: the heart fills from its base with 1200 of 3311 (the map frame keeps its full life)
            FighterTurnState::Alive { id: ME, life: 1200, ap: 6, mp: 3, cell: Some(CellId(a as u16)), max_life: 3311 },
            FighterTurnState::Alive { id: MONSTER, life: 30, ap: 4, mp: 2, cell: Some(CellId(b as u16)), max_life: 30 },
        ]),
        S::TurnStarted { id: ME, time_ms: 30000 },
    ] {
        game.apply(&m);
    }
    game.select_spell(spell);
    // a spell effect playing on the monster: the first spell animation of the pack (the synthetic one otherwise)
    let mut numbers: Vec<u32> = std::fs::read_dir(rec.root.join("feiticos"))
        .map(|d| d.flatten().filter_map(|e| e.file_name().to_str()?.parse().ok()).collect())
        .unwrap_or_default();
    numbers.sort_unstable();
    // prefer one whose root animation moves
    let frames = |rec: &mut Resources, n: u32| {
        rec.sheet_at(&format!("feiticos/{n}")).map(|f| {
            let sheet = rec.sheet(f);
            sheet
                .animations
                .iter()
                .find(|a| a.name == "raiz")
                .or(sheet.animations.first())
                .map_or(0, |a| a.frames.len())
        })
    };
    let anim = numbers
        .iter()
        .copied()
        .find(|n| frames(rec, *n).is_some_and(|q| q > 8))
        .or_else(|| numbers.iter().copied().find(|n| frames(rec, *n).is_some()))
        .unwrap_or(0);
    game.effects.push(crate::effects::ActiveEffect::new(spell, anim, a, b, o.now_ms.saturating_sub(400)));
    // two challenges: the first one met, the second still running
    let firsts: Vec<u32> = rec.lang.challenges.keys().take(2).copied().collect();
    for id in &firsts {
        game.apply(&S::ChallengeShown { challenge: *id, rest: String::new() });
    }
    if let Some(id) = firsts.first() {
        game.apply(&S::ChallengeResult { challenge: *id, met: true });
    }
    out.push((format!("fight-{}-turn.png", o.map), draw(&ui, &game, rec)));
    // an effect whose drawing lives in nested clips (the first one of the pack with a single-frame root before the
    // conversion drew them over time), halfway through
    let nested = match o.effect {
        Some(n) if rec.sheet_at(&format!("feiticos/{n}")).is_some() => n,
        _ if frames(rec, SPELL_FRAME_EFFECT).is_some() => SPELL_FRAME_EFFECT,
        _ => anim,
    };
    // a chosen effect is shown 250 ms after its start (3 particle frames, while its copies are alive)
    let half_ms = if o.effect.is_some() {
        250
    } else {
        rec.sheet_at(&format!("feiticos/{nested}")).map_or(0, |f| {
            let sheet = rec.sheet(f);
            let fps = if sheet.frames_per_second > 0.0 { sheet.frames_per_second } else { 12.0 };
            let n = sheet.animations.first().map_or(1, |a| a.frames.len());
            (n as f64 / fps * 500.0) as u64
        })
    };
    game.effects.clear();
    game.effects.push(crate::effects::ActiveEffect::new(spell, nested, a, b, o.now_ms.saturating_sub(half_ms)));
    out.push((format!("fight-{}-spell.png", o.map), draw(&ui, &game, rec)));
    // the card of the monster, the pointer on its portrait in the timeline, with two effects on it (AP lost for one
    // turn, and life restored for two)
    game.effects.clear();
    for m in ["GIE101;-1;1;;;;1;249", "GIE108;-1;5;;;;2;0"] {
        if let Ok(m) = S::read(m) {
            game.apply(&m);
        }
    }
    let n = game.fight.as_ref().map_or(0, |f| f.fighters.values().filter(|x| !x.dead).count());
    let (px, py) = crate::windows::timeline_place(1, n.max(2));
    ui.pointer = Some((px + 10.0, py + 10.0));
    out.push((format!("fight-{}-sheet.png", o.map), draw(&ui, &game, rec)));
    // the card of the first challenge of the fight, the pointer on its icon (only when the fight has challenges)
    if game.fight.as_ref().is_some_and(|f| !f.challenges.is_empty()) {
        let (x, y) = crate::windows::challenge_place(0);
        ui.pointer = Some((x + 5.0, y + 5.0));
        out.push((format!("fight-{}-challenge.png", o.map), draw(&ui, &game, rec)));
        // the column closed: only the button shows, and no card over the icon where it was
        ui.challenges_closed = true;
        out.push((format!("fight-{}-challenges-closed.png", o.map), draw(&ui, &game, rec)));
        ui.challenges_closed = false;
    }
    ui.pointer = None;
    out.extend(others);
    Ok(out)
}

/// Spell animation shown halfway in the spell frame (one drawn through its nested clips).
const SPELL_FRAME_EFFECT: u32 = 1001;

/// Level used when the pack lang has no spell levels: 3 AP, range 1 to 6, needs line of sight.
fn fallback_level() -> SpellLevel {
    SpellLevel {
        level: 1,
        effects: vec![],
        critical_effects: vec![],
        ap_cost: 3,
        range_min: 1,
        range_max: 6,
        critical_hit: 0,
        critical_failure: 0,
        line_only: false,
        line_of_sight: true,
        free_cell: false,
        boostable_range: false,
        undeciphered_11: 0,
        casts_per_turn: 0,
        casts_per_target: 0,
        cooldown: 0,
        zones: "Pa".into(),
        required_states: vec![],
        forbidden_states: vec![],
        required_level: 1,
        failure_ends_turn: false,
        id: 0,
    }
}
