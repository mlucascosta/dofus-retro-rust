//! Game state on the map: receives the server messages and the player actions, advances the clock, and tells the
//! shell what to do (send a message, load a map, play a sound). Deterministic: time comes from outside.

use crate::actors::MapActor;
use crate::fight::{FightPhase, FightRefusal, FightState};
use crate::fight_panel::FightPanel;
use crate::grid::Grid;
use crate::logical::{CellRole, LogicalMap, LogicalScene};
use crate::pathfinding::{compress, expand, find_path, PathOptions};
use crate::resources::Resources;
use crate::scene::Scene;
use crate::sound::{SoundCommand, SoundDirector};
use retro_data::destination::PlainMap;
use retro_data::sound::map_track;
use retro_data::typed_lang::SpellLevel;
use retro_protocol::ids::{CellId, MapDate, MapId, MapKey};
use retro_protocol::map::{ActorChange, InteractiveState, LearnedSpell, Stats};
use retro_protocol::path::MovePath;
use retro_protocol::{ClientMessage as C, ServerMessage as S};
use std::collections::BTreeMap;

/// What the shell must do.
/// A stand window: whose it is (None for the own stand) and what is on it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StandWindow {
    pub seller: Option<i64>,
    pub lines: Vec<retro_protocol::inventory::StoreLine>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Output {
    Send(C),
    /// Open the map (from the pack, by date; or from the original file, with the key) and call
    /// [`GameState::map_loaded`].
    LoadMap {
        map: MapId,
        data: MapDate,
        key: MapKey,
    },
    Sound(SoundCommand),
}

#[derive(Debug, Clone)]
pub struct CurrentMap {
    pub id: u32,
    pub plain: PlainMap,
    pub grid: Grid,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChatLine {
    /// The channel the line came by (`cMK<channel>`): empty for the map and for a notice of the game.
    pub channel: String,
    pub name: String,
    pub text: String,
}

impl ChatLine {
    /// The line as the chat box shows it; a notice of the game has no speaker.
    pub fn shown(&self) -> String {
        if self.name.is_empty() {
            self.text.clone()
        } else {
            format!("{}: {}", self.name, self.text)
        }
    }
}

/// The page of the shortcut bar in view: the spells (the combat ones) or the items (the standard ones, as potions and
/// bread). The bar starts on the spells; the game switches it when a fight starts (spells) and when it ends (items).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShortcutTab {
    #[default]
    Spells,
    Items,
}

/// What the server said about the conquest, as the window shows it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConquestState {
    /// The share of the world and of the area held by the side of the character (`Cb`).
    pub balance: Option<(i32, i32)>,
    /// The bonus: world share and grade share (`CB`).
    pub bonus: Option<(i32, i32)>,
    /// The world maps, one for each city, as the server wrote them (`CW`); the newest two are kept.
    pub worlds: Vec<String>,
    /// The state of the prism of the subarea (`CIJ`): `-3` none, `-1` standing, `-2` in a fight.
    pub prism: Option<String>,
}

impl ConquestState {
    fn record_world(&mut self, text: &str) {
        self.worlds.push(text.to_owned());
        let extra = self.worlds.len().saturating_sub(2);
        self.worlds.drain(..extra);
    }
}

pub struct GameState {
    pub now_ms: u64,
    pub me: Option<i64>,
    pub map: Option<CurrentMap>,
    pub actors: BTreeMap<i64, MapActor>,
    pub objects: BTreeMap<u16, InteractiveState>,
    pub chat: Vec<ChatLine>,
    /// The chat channels the server says the character listens to (`cC+`, `cC-`), as the symbols came.
    pub channels: String,
    /// The date of the server asked with `BD`: year, month (from 0) and day.
    pub server_date: Option<(u32, u32, u32)>,
    /// The last answer of the who-is (`BWK`): nickname, character name and area (-1: unknown).
    pub who_is: Option<(String, String, i32)>,
    /// The smileys shown on the map and not yet drawn: actor and smiley number.
    pub smileys: Vec<(i64, u32)>,
    /// The side the server says the character has (`ZS`, `ZC`); 0 for none.
    pub side: i32,
    /// What turning the wings off would cost, as the server answered (`GIP`).
    pub wings_cost: Option<u32>,
    /// What the server said about the conquest (`Cb`, `CB`, `CW`, `CIJ`).
    pub conquest: ConquestState,
    /// The stable, the pen and the sale panel of the mounts (`ECK16`, `Ee`, `Ef`, `Rd`, `Rv`).
    pub mounts: crate::mount_panels::MountState,
    /// The zaap and zaapi lists (`WC`, `Wc`, `WV`, `Wv`, `WUE`).
    pub waypoints: crate::window_panels::Waypoints,
    /// The houses of the guild panel (`gIH`).
    pub guild_houses: crate::window_panels::GuildHouses,
    /// The house window and the guild panel of the house (`h` packets).
    pub house: crate::window_panels::HouseInfo,
    /// The boosts and the collectors of the guild (`gIB`, `gITM`).
    pub guild_panels: crate::window_panels::GuildPanels,
    /// The document (sign or book) open now (`dCK`, `dV`).
    pub document: crate::extra_panels::Document,
    /// The market window open now (`ECK10`, `ECK11`), None outside one.
    pub market: Option<crate::market::MarketState>,
    /// The stand window open now: the own one (`ECK6`) or the one of a merchant (`ECK4`), None outside one.
    pub stand: Option<StandWindow>,
    /// What leaving the character as a merchant costs, as the server answered (`Eq`).
    pub merchant_tax: Option<u64>,
    /// The shortcut bar the server filled (`OrA`, `OrR`): place, model and effects.
    pub shortcuts: std::collections::BTreeMap<u32, (u32, String)>,
    /// The page of the shortcut bar in view.
    pub shortcut_tab: ShortcutTab,
    /// The lines of the book of artisans the server sent (`EJ`).
    pub book: Vec<String>,
    /// The fights of the map and the options their chiefs set (`fL`, `fD`, `Go`).
    pub fights: crate::fight_options::FightsState,
    pub infos: Vec<String>,
    /// How many of the notices already went to the chat box.
    pub infos_shown: usize,
    pub stats: Option<Stats>,
    pub spells: Vec<LearnedSpell>,
    pub pods: Option<(i64, i64)>,
    /// What the character carries, by item number (`17-personagem.md`).
    pub items: BTreeMap<u32, retro_protocol::inventory::CarriedItem>,
    /// The guild of the character, and the invitation to one that is open (`27-guilda.md`).
    pub guild: Option<crate::dialog::Guild>,
    pub guild_invite: Option<crate::dialog::GuildInvite>,
    /// Emotes the character knows (`25-emotes.md`); empty until the server says.
    pub emotes: Vec<u32>,
    /// Every emote of the lang (filled on map load; tests set it).
    pub all_emotes: Vec<u32>,
    /// The group of the character and the invitation that is open: who invited, who was invited (`24-grupo.md`).
    pub party: Option<crate::dialog::Party>,
    pub party_invite: Option<(String, String)>,
    /// Friends and enemies of the account (`23-amigos.md`), and the nickname being taken off a list (the answer of
    /// the server does not say which one it was).
    pub friends: Vec<retro_protocol::inventory::FriendEntry>,
    pub enemies: Vec<retro_protocol::inventory::FriendEntry>,
    pub removing_friend: Option<(bool, String)>,
    /// The jobs of the character: level, experience and skills, by job number (`22-oficios.md`).
    pub jobs: BTreeMap<u32, crate::dialog::Job>,
    /// Public craftsman mode of each job (`EW`): on or off.
    pub public_craftsman: BTreeMap<u32, bool>,
    /// Options (bits) and public places of each job of the character, by position (`JO`).
    pub job_options: BTreeMap<u32, (u32, u32)>,
    /// The job tool in hand (`OT`), if any.
    pub job_tool: Option<u32>,
    /// What each interactive map graphic is: the name of the object and the skills it takes (`28-colheita.md`).
    pub object_skills: BTreeMap<u32, (String, Vec<u32>)>,
    /// Skill to ask for when the walk to the object ends: cell of the object and skill.
    pub pending_skill: Option<(u16, u32)>,
    /// The skill the character is using on an object now.
    pub gathering: Option<crate::dialog::Gathering>,
    /// The workbench that is open (`29-criacao.md`).
    pub craft: Option<crate::dialog::Craft>,
    /// The bank of the account, while it is open (`21-banco.md`).
    pub bank: Option<crate::dialog::Bank>,
    /// The trade with another player: asked for, or open (`20-trocas.md`).
    pub trade: Option<crate::dialog::Trade>,
    /// The quests of the character and, for the ones asked, where it is in them (`19-missoes.md`).
    pub quests: Vec<retro_protocol::inventory::QuestEntry>,
    pub quest_status: BTreeMap<u32, retro_protocol::inventory::QuestStatus>,
    /// The NPC whose action menu is open (its actor number and the actions it offers).
    pub npc_menu: Option<crate::dialog::NpcMenu>,
    /// The menu of an object that takes more than one skill of the character: the cell and the skills it offers.
    pub gather_menu: Option<(i32, Vec<u32>)>,
    /// The NPC shop that is open (`18-npc-e-dialogo.md` §5).
    pub shop: Option<crate::dialog::Shop>,
    /// Actions each NPC offers, by NPC number, from the NPC lang (filled on map load; tests set it).
    pub npc_actions: BTreeMap<u32, Vec<u32>>,
    /// The dialog with an NPC that is open (`18-npc-e-dialogo.md`).
    pub dialog: Option<crate::dialog::Dialog>,
    /// The box of a new level, open until its button is clicked (`AN`): the level it shows.
    pub level_up: Option<u32>,
    /// Kind of each item model, from the items lang (filled on map load; tests set it): it says where an item is worn.
    pub item_kinds: BTreeMap<u32, u32>,
    /// Templates of the server notices (`Im`), by lang key: information, error and PvP texts. Filled on the first
    /// clock step (tests may set it).
    pub notice_texts: BTreeMap<String, String>,
    /// Item sets with pieces worn: set → item models worn and the bonus effects in force (`OS`).
    pub item_sets: BTreeMap<u32, (Vec<u32>, String)>,
    /// Names of items and quests for the notices that carry their numbers (`item:<n>`, `quest:<n>`), filled with
    /// the notice texts.
    pub notice_names: BTreeMap<String, String>,
    /// World coordinates of the map the compass points to (`IC`), if any.
    pub compass: Option<(i32, i32)>,
    /// Level of the selected character.
    pub level: u32,
    /// Breed of the selected character (`ASK`), and what a characteristic point costs by breed.
    pub breed: i32,
    pub boost_costs: crate::boost_cost::BoostCosts,
    pub shown_path: Vec<i32>,
    pub seed: u64,
    pub sound: SoundDirector,
    /// The fight the character is in (C19), from `GJK` until the next map load after the end.
    pub fight: Option<FightState>,
    /// The last fight that ended, as it was when the map came back (who fell, my life).
    pub last_fight: Option<FightState>,
    /// Levels of my spells, as the lang gives them for the learned level (filled on map load; tests set it).
    pub spell_levels: BTreeMap<u32, SpellLevel>,
    /// Spell effects playing on the map (cast in a fight), see [`crate::effects`].
    pub effects: Vec<crate::effects::ActiveEffect>,
    /// My movement action that the server sent and that has not finished yet.
    my_movement: Option<u32>,
}

impl GameState {
    pub fn new(seed: u64) -> Self {
        GameState {
            now_ms: 0,
            me: None,
            map: None,
            actors: BTreeMap::new(),
            objects: BTreeMap::new(),
            chat: Vec::new(),
            channels: String::new(),
            server_date: None,
            who_is: None,
            smileys: Vec::new(),
            side: 0,
            wings_cost: None,
            conquest: ConquestState::default(),
            mounts: Default::default(),
            waypoints: Default::default(),
            guild_houses: Default::default(),
            house: Default::default(),
            guild_panels: Default::default(),
            document: Default::default(),
            market: None,
            stand: None,
            merchant_tax: None,
            shortcuts: Default::default(),
            shortcut_tab: ShortcutTab::default(),
            book: Vec::new(),
            fights: Default::default(),
            infos: Vec::new(),
            infos_shown: 0,
            stats: None,
            spells: Vec::new(),
            pods: None,
            items: BTreeMap::new(),
            guild: None,
            guild_invite: None,
            emotes: Vec::new(),
            all_emotes: Vec::new(),
            party: None,
            party_invite: None,
            friends: Vec::new(),
            enemies: Vec::new(),
            removing_friend: None,
            jobs: BTreeMap::new(),
            public_craftsman: BTreeMap::new(),
            job_options: BTreeMap::new(),
            job_tool: None,
            bank: None,
            trade: None,
            quests: Vec::new(),
            quest_status: BTreeMap::new(),
            object_skills: BTreeMap::new(),
            pending_skill: None,
            gathering: None,
            craft: None,
            npc_menu: None,
            gather_menu: None,
            shop: None,
            npc_actions: BTreeMap::new(),
            dialog: None,
            level_up: None,
            item_kinds: BTreeMap::new(),
            notice_texts: BTreeMap::new(),
            item_sets: BTreeMap::new(),
            notice_names: BTreeMap::new(),
            compass: None,
            level: 0,
            breed: 0,
            boost_costs: Default::default(),
            shown_path: Vec::new(),
            seed,
            sound: SoundDirector::new(seed),
            fight: None,
            last_fight: None,
            spell_levels: BTreeMap::new(),
            effects: Vec::new(),
            my_movement: None,
        }
    }

    pub fn own_actor(&self) -> Option<&MapActor> {
        self.me.and_then(|e| self.actors.get(&e))
    }

    /// One server message.
    pub fn apply(&mut self, m: &S) -> Vec<Output> {
        // a summon (action 181 for a creature, 180 for a double) carries the new fighter as a map line after the
        // caster: it enters the fight and the map like a fighter of `GM` (spec 41)
        if let S::GameAction { kind: 180 | 181, fields, .. } = m {
            if fields.get(1).is_some_and(|f| f.starts_with('+')) {
                let sprite = fields[1..].join(";");
                return self.apply(&S::MapActors(sprite.split('|').map(ActorChange::read).collect()));
            }
        }
        let mut out = Vec::new();
        self.show_notices();
        if let S::FightJoined(j) = m {
            self.fight = Some(FightState::new(j.clone(), self.me.unwrap_or_default()));
            self.shown_path.clear();
            // a fight opens the spells of the bar
            self.shortcut_tab = ShortcutTab::Spells;
        }
        if let Some(f) = &mut self.fight {
            if let S::MapActors(v) = m {
                for x in v {
                    if let ActorChange::Enter(a) | ActorChange::Change(a) = x {
                        if let (Some(id), Some(c)) = (a.id(), a.cell()) {
                            f.put(id, i32::from(c.0));
                            if let Some(team) = a.fight_team() {
                                f.set_team(id, team);
                            }
                            if a.kind() == Some(retro_protocol::map::ActorKind::Fighter(-1)) {
                                f.mark_summoned(id);
                            }
                        }
                    }
                }
            }
            f.apply(m, self.now_ms);
            // after the end of my fight the server waits for the game to be created again before it sends the map
            if let S::FightEnded { .. } = m {
                out.push(Output::Send(C::CreateGame(1)));
                // the fight is over: the bar goes back to the items
                self.shortcut_tab = ShortcutTab::Items;
                // what the fight gave me stays in the log, since the map comes back at once
                let mine = f.end.as_ref().and_then(|e| e.entries.iter().find(|x| x.id == f.me)).cloned();
                if let Some(mine) = mine {
                    self.infos.push(crate::texts::fight_xp_won(mine.xp_won, mine.xp, mine.xp_min, mine.xp_max));
                    self.infos.push(crate::texts::fight_kamas_won(mine.kamas_won));
                    let items: Vec<String> = retro_protocol::fight::read_items(&mine.items)
                        .into_iter()
                        .map(|(model, quantity)| {
                            let name = self
                                .notice_names
                                .get(&format!("item:{model}"))
                                .cloned()
                                .unwrap_or_else(|| format!("objeto {model}"));
                            format!("{name} x{quantity}")
                        })
                        .collect();
                    if !items.is_empty() {
                        self.infos.push(crate::texts::fight_items_won(&items));
                    }
                }
            }
        }
        if let S::GameAction { kind, fields, .. } = m {
            if let Some(retro_protocol::fight::FightAction::SpellCast { caster, spell, cell, animation, .. }) =
                retro_protocol::fight::FightAction::read(*kind, fields)
            {
                let from = self.actors.get(&caster).map_or(i32::from(cell.0), |a| a.cell);
                // A negative animation (-1) is a cast without an animation.
                if let Ok(animation) = u32::try_from(animation) {
                    self.effects.push(crate::effects::ActiveEffect::new(
                        spell,
                        animation,
                        from,
                        i32::from(cell.0),
                        self.now_ms,
                    ));
                }
            }
        }
        if let S::GameAction { kind, fields, .. } = m {
            self.fight_animations(*kind, fields);
        }
        if let S::GameAction { action, kind, fields } = m {
            if let Some(u) = retro_protocol::map::SkillUse::read(*kind, fields).filter(|u| Some(u.actor) == self.me) {
                self.gathering = Some(crate::dialog::Gathering {
                    cell: u.cell.0,
                    action: action.unwrap_or(0),
                    until_ms: self.now_ms + u.duration_ms,
                    duration_ms: u.duration_ms,
                });
                let name = self.object_at(i32::from(u.cell.0)).map(|(n, _)| n.clone()).unwrap_or_default();
                self.infos.push(crate::texts::skill_started(&name, u.duration_ms));
            }
        }
        match m {
            S::ServerNotice(t) => self.infos.push(crate::texts::without_tags(t)),
            S::QuantityGained { actor, quantity } if Some(*actor) == self.me => {
                self.infos.push(crate::texts::quantity_gained(*quantity));
            }
            S::SelectedCharacter(p) => {
                self.me = Some(p.id.0);
                self.level = p.level;
                self.breed = p.breed;
                let list = retro_protocol::inventory::CarriedItem::read_list(&p.inventory).unwrap_or_default();
                self.items = list.into_iter().map(|i| (i.id, i)).collect();
            }
            S::GuildJoined { name, .. } => {
                self.guild_invite = None;
                self.guild.get_or_insert_with(Default::default).name = name.clone();
            }
            S::GuildGeneral { level, experience, .. } => {
                if let Some(g) = &mut self.guild {
                    g.level = *level;
                    g.experience = *experience;
                }
            }
            S::GuildMembers(v) => {
                if let Some(g) = &mut self.guild {
                    g.members = v.clone();
                }
            }
            S::GuildInvited { inviter, name, guild } => {
                self.guild_invite =
                    Some(crate::dialog::GuildInvite { inviter: *inviter, name: name.clone(), guild: guild.clone() });
            }
            S::GuildInviteRefused(reason) => {
                self.guild_invite = None;
                self.infos.push(crate::texts::guild_refused(reason));
            }
            S::GuildKicked { who, .. } => {
                if self.own_actor().is_some_and(|a| a.name == *who) {
                    self.guild = None;
                } else if let Some(g) = &mut self.guild {
                    g.members.retain(|m| m.name() != who);
                }
            }
            S::GuildKickRefused(reason) => self.infos.push(crate::texts::guild_refused(reason)),
            S::EmoteList { mask, .. } => {
                self.emotes = (1..=64u32).filter(|n| mask & (1 << (n - 1)) != 0).collect();
            }
            S::EmoteUsed { actor, emote } => {
                let now = self.now_ms;
                if let Some(a) = self.actors.get_mut(actor) {
                    a.emote(*emote, now);
                }
            }
            S::Turned { actor, direction } => {
                if let Some(a) = self.actors.get_mut(actor) {
                    a.direction = *direction;
                }
            }
            S::PartyInvited { from, to } => self.party_invite = Some((from.clone(), to.clone())),
            S::PartyInviteClosed => self.party_invite = None,
            S::PartyInviteRefused(reason) => self.infos.push(crate::texts::party_refused(reason)),
            S::PartyCreated(_) => {
                self.party_invite = None;
                self.party.get_or_insert_with(Default::default);
            }
            S::PartyLeader(id) => self.party.get_or_insert_with(Default::default).leader = Some(*id),
            S::PartyMembers { members, .. } => {
                let p = self.party.get_or_insert_with(Default::default);
                for m in members {
                    if let Some(id) = m.id() {
                        p.members.insert(id, m.clone());
                    }
                }
            }
            S::PartyMemberLeft(id) => {
                if let Some(p) = &mut self.party {
                    p.members.remove(id);
                }
            }
            S::PartyLeft(_) => self.party = None,
            S::FriendList { enemy, entries } => {
                *(if *enemy { &mut self.enemies } else { &mut self.friends }) = entries.clone();
            }
            S::FriendAdded { enemy, entry } => {
                let list = if *enemy { &mut self.enemies } else { &mut self.friends };
                list.retain(|e| e.nickname != entry.nickname);
                list.push(entry.clone());
            }
            S::FriendAddRefused { reason, .. } => self.infos.push(crate::texts::friend_refused(reason)),
            S::FriendRemoved { enemy } => {
                if let Some((e, nickname)) = self.removing_friend.take().filter(|(e, _)| e == enemy) {
                    let list = if e { &mut self.enemies } else { &mut self.friends };
                    list.retain(|x| x.nickname != nickname);
                }
            }
            S::JobSkills(v) => {
                for j in v {
                    self.jobs.entry(j.job).or_default().skills = j.skills.clone();
                }
            }
            S::JobProgress(v) => {
                for j in v {
                    let job = self.jobs.entry(j.job).or_default();
                    job.level = j.level;
                    job.experience = j.experience;
                }
            }
            S::JobLevelUp { job, level } => self.jobs.entry(*job).or_default().level = *level,
            S::PublicCraftsman { on, job, .. } => {
                self.public_craftsman.insert(*job, *on);
            }
            S::JobOptions { position, options, slots } => {
                self.job_options.insert(*position, (*options, *slots));
            }
            S::JobTool(tool) => self.job_tool = *tool,
            S::ActorAccessories { actor, accessories } => {
                if let Some(a) = self.actors.get_mut(actor) {
                    a.accessories = retro_protocol::map::read_accessories(accessories);
                }
            }
            S::ExchangeStarted { kind, .. } if *kind == retro_protocol::inventory::EXCHANGE_BANK => {
                self.bank = Some(crate::dialog::Bank::default());
            }
            S::BankContents { items, kamas } => {
                if let Some(b) = &mut self.bank {
                    b.items = items.iter().map(|i| (i.id, i.clone())).collect();
                    b.kamas = *kamas;
                }
            }
            S::BankItem(i) => {
                if let Some(b) = &mut self.bank {
                    if i.add {
                        let item = retro_protocol::inventory::CarriedItem {
                            id: i.item,
                            model: i.model.unwrap_or_default(),
                            quantity: i.quantity,
                            position: None,
                            effects: i.effects.clone(),
                        };
                        b.items.insert(i.item, item);
                    } else {
                        b.items.remove(&i.item);
                    }
                }
            }
            S::BankKamas(k) => {
                if let Some(b) = &mut self.bank {
                    b.kamas = *k;
                }
            }
            S::ExchangeStarted { kind: kind @ (4 | 6), target } => {
                self.stand = Some(StandWindow { seller: if *kind == 4 { *target } else { None }, lines: Vec::new() });
            }
            S::StoreList(v) => {
                if let Some(w) = &mut self.stand {
                    w.lines = v.clone();
                }
            }
            S::MerchantTax(tax) => self.merchant_tax = Some(*tax),
            S::ShortcutAdded { place, model, effects } => {
                self.shortcuts.insert(*place, (*model, effects.clone()));
            }
            S::ShortcutRemoved(place) => {
                self.shortcuts.remove(place);
            }
            S::BookEntry(line) => self.book.push(line.clone()),
            S::ExchangeEnded(_) if self.stand.is_some() => self.stand = None,
            S::MarketOpened { kind, info } => self.market = Some(crate::market::MarketState::opened(*kind, info)),
            S::MarketCategory { .. }
            | S::MarketLines { .. }
            | S::MarketLineAdd(_)
            | S::MarketLineDel(_)
            | S::MarketAverage { .. }
            | S::MarketSearch(_)
            | S::MarketMine(_)
            | S::MarketMoved { .. } => {
                if let Some(w) = &mut self.market {
                    w.apply(m);
                }
            }
            S::ExchangeEnded(_) if self.market.is_some() => self.market = None,
            S::ExchangeEnded(_) if self.bank.is_some() => self.bank = None,
            S::CraftStarted { slots, skill, .. } => {
                self.craft = Some(crate::dialog::Craft {
                    skill: *skill,
                    slots: *slots,
                    ingredients: Vec::new(),
                    made: None,
                    last: None,
                });
            }
            S::TradeItem { mine, item } if self.craft.is_some() && self.trade.is_none() => {
                if let Some(c) = &mut self.craft {
                    if *mine {
                        c.ingredients.retain(|x| x.item != item.item);
                        if item.add {
                            c.ingredients.push(item.clone());
                        }
                    } else if item.add {
                        c.made = Some(item.clone());
                    }
                }
            }
            S::CraftResult(r) => {
                if let Some(c) = &mut self.craft {
                    c.last = Some(*r);
                    // an attempt that ran uses the ingredients up, made or not
                    if *r != retro_protocol::inventory::CraftResult::Impossible {
                        c.ingredients.clear();
                    }
                }
                self.infos.push(crate::texts::craft_notice(*r).to_owned());
            }
            S::ExchangeEnded(_) if self.craft.is_some() => self.craft = None,
            S::ExchangeAsked { from, to, kind } if *kind == retro_protocol::inventory::EXCHANGE_PLAYER => {
                let me = self.me.unwrap_or_default();
                let partner = if *from == me { *to } else { *from };
                self.trade = Some(crate::dialog::Trade { partner, asked_by_me: *from == me, ..Default::default() });
            }
            S::ExchangeStarted { kind, .. } if *kind == retro_protocol::inventory::EXCHANGE_PLAYER => {
                self.trade.get_or_insert_with(Default::default).open = true;
            }
            S::TradeItem { mine, item } => {
                if let Some(t) = &mut self.trade {
                    let side = if *mine { &mut t.mine } else { &mut t.theirs };
                    side.retain(|x| x.item != item.item);
                    if item.add {
                        side.push(item.clone());
                    }
                }
            }
            S::TradeKamas { mine, kamas } => {
                if let Some(t) = &mut self.trade {
                    *(if *mine { &mut t.my_kamas } else { &mut t.their_kamas }) = *kamas;
                }
            }
            S::TradeReady { ready, player } => {
                let me = self.me.unwrap_or_default();
                if let Some(t) = &mut self.trade {
                    *(if *player == me { &mut t.ready_mine } else { &mut t.ready_theirs }) = *ready;
                }
            }
            S::ExchangeEnded(_) | S::ExchangeRefused(_) if self.trade.is_some() => self.trade = None,
            S::QuestList(v) => self.quests = v.clone(),
            S::QuestStatus(q) => {
                self.quest_status.insert(q.quest, q.clone());
            }
            S::ExchangeStarted { kind, target } if *kind == retro_protocol::inventory::EXCHANGE_NPC_SHOP => {
                self.shop = Some(crate::dialog::Shop { npc: target.unwrap_or_default(), offers: Vec::new() });
            }
            S::ShopOffers(v) => {
                if let Some(s) = &mut self.shop {
                    s.offers = v.clone();
                }
            }
            S::ExchangeEnded(_) => self.shop = None,
            S::DialogStarted(npc) => self.dialog = Some(crate::dialog::Dialog { npc: *npc, question: None }),
            S::DialogQuestion { question, params, answers } => {
                let q = crate::dialog::Question { id: *question, params: params.clone(), answers: answers.clone() };
                match &mut self.dialog {
                    Some(d) => d.question = Some(q),
                    None => self.dialog = Some(crate::dialog::Dialog { npc: 0, question: Some(q) }),
                }
            }
            S::DialogEnded | S::DialogRefused => self.dialog = None,
            S::Compass(c) => self.compass = *c,
            S::ItemSet { set, worn } => match worn {
                Some(w) => {
                    self.item_sets.insert(*set, w.clone());
                }
                None => {
                    self.item_sets.remove(set);
                }
            },
            S::AdminOutput { rest, .. } => {
                // the text after the optional `|..||` part
                let text = rest.rsplit_once("||").map_or(rest.as_str(), |(_, t)| t);
                self.infos.push(crate::texts::without_tags(text));
            }
            S::LevelUp(level) => {
                self.level = *level;
                self.level_up = Some(*level);
                self.infos.push(crate::texts::level_up(&self.notice_texts, *level));
            }
            S::NpcExtraClip { clip, actor } => {
                if let Some(a) = self.actors.get_mut(actor) {
                    a.extra_clip = *clip;
                }
            }
            S::ItemsAdded(v) | S::ItemsChanged(v) => {
                for i in v {
                    self.items.insert(i.id, i.clone());
                }
            }
            S::ItemRemoved(id) => {
                self.items.remove(id);
            }
            S::ItemQuantity { id, quantity } => {
                if let Some(i) = self.items.get_mut(id) {
                    i.quantity = *quantity;
                }
            }
            S::ItemMoved { id, position } => {
                if let Some(i) = self.items.get_mut(id) {
                    i.position = *position;
                }
            }
            S::SpellUpgraded { spell, level } => match self.spells.iter_mut().find(|s| s.id == *spell) {
                Some(s) => s.level = *level,
                None => self.spells.push(LearnedSpell { id: *spell, level: *level, position: String::new() }),
            },
            S::SpellMoved { spell, position } => {
                // a place of the bar holds one spell: whoever was there leaves it
                let place = u32::try_from(*position).ok().filter(|p| *p > 0).map(|p| format!("{p:x}"));
                for s in &mut self.spells {
                    if s.id == *spell {
                        s.position = place.clone().unwrap_or_default();
                    } else if place.as_ref().is_some_and(|p| *p == s.position) {
                        s.position.clear();
                    }
                }
            }
            S::MapData { map, data, key } => {
                out.push(Output::LoadMap { map: *map, data: data.clone(), key: key.clone() })
            }
            S::MapActors(v) => {
                for x in v {
                    match x {
                        ActorChange::Enter(a) | ActorChange::Change(a) => {
                            if let Some(new_value) = MapActor::from_protocol(a, self.now_ms) {
                                self.actors.insert(new_value.id, new_value);
                            }
                        }
                        ActorChange::Leave(id) => {
                            self.actors.remove(id);
                        }
                        ActorChange::Raw(_) => {}
                    }
                }
            }
            S::Movement { action, actor, path } => {
                let Some(map) = &self.map else { return out };
                let Some(start) = path.0.first().map(|p| i32::from(p.cell.0)) else { return out };
                let rest = MovePath(path.0.iter().skip(1).copied().collect());
                let mut cells = vec![start];
                cells.extend(expand(&map.grid, start, &rest, false).unwrap_or_default());
                if let Some(a) = self.actors.get_mut(actor) {
                    a.cell = start;
                    a.walk(&map.grid, cells, self.now_ms, *action);
                }
                if Some(*actor) == self.me {
                    self.my_movement = Some(*action);
                }
            }
            S::ActionRefused => self.shown_path.clear(),
            S::MapObjects(v) => {
                for o in v {
                    self.objects.insert(o.cell.0, o.clone());
                }
            }
            S::CellChange { cell, data, .. } => self.change_cell(cell.0, data),
            S::Chat(c) => {
                self.chat.push(ChatLine { channel: c.channel.clone(), name: c.name.clone(), text: c.text.clone() })
            }
            S::ChatChannels { on: true, channels } => {
                for c in channels.chars() {
                    if !self.channels.contains(c) {
                        self.channels.push(c);
                    }
                }
            }
            S::ChatChannels { on: false, channels } => self.channels.retain(|c| !channels.contains(c)),
            S::ServerDate { year, month, day } => self.server_date = Some((*year, *month, *day)),
            S::WhoIsAnswer { nickname, name, area } => self.who_is = Some((nickname.clone(), name.clone(), *area)),
            S::SmileyShown { actor, smiley } => self.smileys.push((*actor, *smiley)),
            S::Info { code, params } => {
                let params = params.as_deref().map(|p| crate::texts::named_params(code, p, &self.notice_names));
                self.infos.push(crate::texts::server_notice(&self.notice_texts, code, params.as_deref()))
            }
            S::Stats(a) => self.stats = Some(a.clone()),
            S::AlignmentSide(side) | S::AlignmentChanged(side) => self.side = *side,
            S::WingsCost(honor) => self.wings_cost = Some(*honor),
            S::ConquestBalance { world, area } => self.conquest.balance = Some((*world, *area)),
            S::ConquestBonus { world, rank } => self.conquest.bonus = Some((*world, *rank)),
            S::ConquestWorld(text) => self.conquest.record_world(text),
            S::PrismState(text) => self.conquest.prism = Some(text.clone()),
            S::StableOpened(_)
            | S::StableEntry { .. }
            | S::PenEntry { .. }
            | S::MountDescription(_)
            | S::MountEquipped(_)
            | S::MountOff
            | S::MountName(_)
            | S::MountPanelClosed => {
                self.mounts.apply(m);
            }
            S::DocumentOpen { .. } | S::DocumentClosed => {
                crate::extra_panels::apply(self, m);
            }
            S::ZaapList(_)
            | S::ZaapiList(_)
            | S::ZaapClosed
            | S::ZaapiClosed
            | S::ZaapRefused
            | S::PrismMenu(_)
            | S::GuildHouses(_) => {
                crate::window_panels::apply(self, m);
            }
            S::House(_) | S::GuildBoosts(_) | S::GuildCollectors(_) | S::GuildPaddocks(_) => {
                crate::window_panels::apply(self, m);
            }
            S::FightList(list) => self.fights.list = list.clone(),
            S::FightDetails(details) => self.fights.details = Some(details.clone()),
            S::FightOption { on, option, owner } => self.fights.set(*owner, *option, *on),
            S::FightLeft => {
                // out of the fight before it began: the server waits for the game to be created again
                self.fight = None;
                self.shortcut_tab = ShortcutTab::Items;
                out.push(Output::Send(C::CreateGame(1)));
            }
            S::Spells(f) => {
                self.spells = f.clone();
                self.spell_levels.clear();
            }
            S::Pods { used, max } => self.pods = Some((*used, *max)),
            _ => {}
        }
        out
    }

    /// The levels of the learned spells, read from the lang. The spell list (`SL`) can arrive after the map is loaded,
    /// so the shell calls this on every step; without it no spell can be cast.
    pub fn sync_spell_levels(&mut self, lang: &retro_data::typed_lang::GameLang) {
        for s in &self.spells {
            if let Some(l) = lang.spells.get(&s.id).and_then(|x| x.level(s.level)) {
                self.spell_levels.insert(s.id, l.clone());
            }
        }
    }

    /// The shell opened the requested map: changes map, requests the content and decides the sound.
    pub fn map_loaded(&mut self, rec: &Resources, plain: PlainMap) -> Vec<Output> {
        let track = map_track(&plain);
        let grid = Grid::from_cells(plain.width, plain.height, &plain.cells);
        self.map = Some(CurrentMap { id: plain.id, plain, grid });
        self.actors.clear();
        self.objects.clear();
        self.shown_path.clear();
        self.my_movement = None;
        self.dialog = None;
        self.npc_menu = None;
        self.gather_menu = None;
        self.shop = None;
        self.trade = None;
        self.bank = None;
        self.pending_skill = None;
        self.gathering = None;
        self.craft = None;
        if self.object_skills.is_empty() {
            let o = &rec.lang.objects;
            self.object_skills = o
                .by_graphic
                .iter()
                .filter_map(|(g, id)| o.objects.get(id).map(|x| (*g, (x.name.clone(), x.skills.clone()))))
                .collect();
        }
        if self.all_emotes.is_empty() {
            self.all_emotes = rec.lang.emotes.keys().copied().collect();
        }
        if self.npc_actions.is_empty() {
            self.npc_actions = rec.lang.npcs.npcs.iter().map(|(id, n)| (*id, n.actions.clone())).collect();
        }
        if self.fight.as_ref().is_some_and(|f| f.phase == FightPhase::Ended) {
            self.last_fight = self.fight.take();
        }
        self.sync_spell_levels(&rec.lang);
        if self.item_kinds.is_empty() {
            self.item_kinds = rec.lang.items.items.iter().map(|(id, i)| (*id, i.kind)).collect();
        }
        let mut out = vec![Output::Send(C::RequestMapContent)];
        out.extend(self.sound.map_loaded(rec, track, self.now_ms).into_iter().map(Output::Sound));
        out
    }

    /// The figures of a fight act what the server tells: the caster of a spell plays its cast (`anim1`, and `anim2` for
    /// a critical hit, the animations that carry the cast sounds), turned towards the target cell, and a fighter that
    /// loses life plays `hit`. A figure without the animation stays as it is.
    fn fight_animations(&mut self, kind: i32, fields: &[String]) {
        use retro_protocol::fight::FightAction as A;
        let now = self.now_ms;
        match A::read(kind, fields) {
            Some(A::SpellCast { caster, cell, critical, .. }) => {
                let facing = self.map.as_ref().and_then(|m| {
                    let from = self.actors.get(&caster)?.cell;
                    (from != i32::from(cell.0)).then(|| m.grid.facing(from, i32::from(cell.0)))
                });
                if let Some(a) = self.actors.get_mut(&caster) {
                    a.play(if critical { "anim2" } else { "anim1" }, facing, now);
                }
            }
            Some(A::Life { target, delta, .. }) if delta < 0 => {
                if let Some(a) = self.actors.get_mut(&target) {
                    a.play("hit", None, now);
                }
            }
            _ => {}
        }
    }

    /// Advances the clock to `now_ms`: movements, animations, sound events and the end notice of my movement.
    pub fn advance(&mut self, rec: &mut Resources, now_ms: u64) -> Vec<Output> {
        self.now_ms = now_ms.max(self.now_ms);
        if self.notice_texts.is_empty() {
            self.notice_texts = rec
                .lang
                .texts
                .iter()
                .filter(|(k, _)| {
                    crate::texts::NOTICE_KINDS.iter().any(|p| k.starts_with(p))
                        || crate::texts::NOTICE_KEYS.contains(&k.as_str())
                })
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            let items = rec.lang.items.items.iter().map(|(id, i)| (format!("item:{id}"), i.name.clone()));
            let quests = rec.lang.quests.names.iter().map(|(id, n)| (format!("quest:{id}"), n.clone()));
            self.notice_names = items.chain(quests).collect();
        }
        self.show_notices();
        let mut out = crate::effects::advance(&mut self.effects, rec, &mut self.sound, self.now_ms);
        let Some(map) = &self.map else { return out };
        for a in self.actors.values_mut() {
            let (events, finished) = a.advance(&map.grid, rec, self.now_ms);
            for e in events {
                if let crate::animation::Trigger::Sound { name, sound } = e {
                    if let Some(c) = self.sound.effect(rec, sound.as_deref(), &name) {
                        out.push(Output::Sound(c));
                    }
                }
            }
            if let (Some(action), true) = (finished, Some(a.id) == self.me) {
                if self.my_movement == Some(action) {
                    self.my_movement = None;
                    self.shown_path.clear();
                    out.push(Output::Send(C::ActionFinished(action)));
                    // the walk was towards an object: now the skill is asked for
                    if let Some((cell, skill)) = self.pending_skill.take() {
                        out.push(Output::Send(C::UseSkill { cell: CellId(cell), skill }));
                    }
                }
            }
        }
        // the time of the skill in use is over: the server is told, and answers with what came of it
        if let Some(g) = self.gathering.as_ref().filter(|g| g.until_ms <= self.now_ms) {
            out.push(Output::Send(C::ActionFinished(g.action)));
            self.gathering = None;
        }
        out.extend(self.sound.advance(rec, self.now_ms).into_iter().map(Output::Sound));
        out
    }

    /// The player clicked the cell: requests the path to it (if the character is standing still).
    pub fn click_cell(&mut self, cell: i32) -> Vec<Output> {
        if let (Some(f), Some(map)) = (&mut self.fight, &self.map) {
            if f.phase != FightPhase::Ended {
                let r = match (f.phase, f.selected_spell) {
                    (FightPhase::Placement, _) => f.place(cell),
                    (_, Some(crate::fight::WEAPON)) => f.strike(cell),
                    (_, Some(spell)) => match self.spell_levels.get(&spell) {
                        Some(l) => f.cast(&map.grid, spell, l, cell),
                        None => Err(FightRefusal::UnknownSpell),
                    },
                    _ => f.move_to(&map.grid, cell),
                };
                if r.is_ok() {
                    f.selected_spell = None;
                }
                return match r {
                    Ok(m) => vec![Output::Send(m)],
                    Err(e) => {
                        self.infos.push(crate::texts::fight_refusal(e).into());
                        vec![]
                    }
                };
            }
        }
        // outside a fight, a click on the cell of an NPC talks to it
        let npc = self.actors.values().find(|a| a.kind == Some(retro_protocol::map::ActorKind::Npc) && a.cell == cell);
        if let Some(npc) = npc {
            // an NPC that only talks is talked to at once; one that offers more opens its action menu
            let actions = npc.name.parse::<u32>().ok().and_then(|n| self.npc_actions.get(&n)).cloned();
            return match actions {
                Some(a) if a.iter().any(|x| *x != crate::dialog::action::TALK) => {
                    self.npc_menu = Some(crate::dialog::NpcMenu { npc: npc.id, cell, actions: a });
                    vec![]
                }
                _ => vec![Output::Send(C::DialogStart(npc.id))],
            };
        }
        // a click on another player opens the menu of what can be done with them
        let other = self.actors.values().find(|a| {
            matches!(a.kind, Some(retro_protocol::map::ActorKind::Character { .. }))
                && a.cell == cell
                && Some(a.id) != self.me
        });
        if let Some(other) = other {
            use crate::dialog::action;
            let mut actions =
                vec![action::PLAYER_TRADE, action::PLAYER_PARTY, action::PLAYER_FRIEND, action::PLAYER_ENEMY];
            // someone in a guild can invite to it
            if self.guild.is_some() {
                actions.push(action::PLAYER_GUILD);
            }
            self.npc_menu = Some(crate::dialog::NpcMenu { npc: other.id, cell, actions });
            return vec![];
        }
        let (Some(map), Some(me)) = (&self.map, self.own_actor()) else { return vec![] };
        if me.movement.is_some() || self.my_movement.is_some() || self.gathering.is_some() {
            return vec![];
        }
        let from = me.cell;
        self.pending_skill = None;
        // a click on an object the character has a skill for: goes next to it and uses the skill; an object that
        // takes more than one opens its menu and the player picks
        let skills = self.usable_skills(cell);
        if skills.len() > 1 {
            self.gather_menu = Some((cell, skills));
            return vec![];
        }
        if let Some(skill) = self.usable_skill(cell) {
            return self.go_use(cell, skill);
        }
        // a click on a monster group walks to it (on its cell, or next to it when its cell cannot be reached); the
        // server starts the fight when the character gets there
        let group = self
            .actors
            .values()
            .any(|a| a.kind == Some(retro_protocol::map::ActorKind::MonsterGroup) && a.cell == cell);
        if group {
            // onto its cell (the server starts the fight when the character steps on it); next to it only when its
            // cell cannot be reached
            let onto = find_path(&map.grid, from, cell, &PathOptions::default()).filter(|p| !p.is_empty());
            let best = onto.or_else(|| {
                (0..map.grid.cells.len() as i32)
                    .filter(|c| map.grid.distance(*c, cell) == 1 && map.grid.walkable(*c, false))
                    .filter_map(|c| find_path(&map.grid, from, c, &PathOptions::default()))
                    .filter(|p| !p.is_empty())
                    .min_by_key(Vec::len)
            });
            let Some(steps) = best else { return vec![] };
            let Some(path) = compress(&map.grid, from, &steps, false) else { return vec![] };
            self.shown_path = steps;
            return vec![Output::Send(C::RequestMove(path))];
        }
        let Some(cell) = find_path(&map.grid, from, cell, &PathOptions::default()) else { return vec![] };
        if cell.is_empty() {
            return vec![];
        }
        let Some(path) = compress(&map.grid, from, &cell, false) else { return vec![] };
        self.shown_path = cell;
        vec![Output::Send(C::RequestMove(path))]
    }

    /// Walks next to the object of the cell and, at the end of the walk, asks for the skill (at once when already next
    /// to it).
    fn go_use(&mut self, cell: i32, skill: u32) -> Vec<Output> {
        let (Some(map), Some(me)) = (&self.map, self.own_actor()) else { return vec![] };
        let from = me.cell;
        self.pending_skill = None;
        let target = CellId(cell as u16);
        if map.grid.distance(from, cell) <= 1 {
            return vec![Output::Send(C::UseSkill { cell: target, skill })];
        }
        let best = (0..map.grid.cells.len() as i32)
            .filter(|c| map.grid.distance(*c, cell) == 1 && map.grid.walkable(*c, false))
            .filter_map(|c| find_path(&map.grid, from, c, &PathOptions::default()))
            .filter(|p| !p.is_empty())
            .min_by_key(Vec::len);
        let Some(steps) = best else { return vec![] };
        let Some(path) = compress(&map.grid, from, &steps, false) else { return vec![] };
        self.shown_path = steps;
        self.pending_skill = Some((target.0, skill));
        vec![Output::Send(C::RequestMove(path))]
    }

    /// The player chose `skill` for the object of the cell (the menu of the object): the walk and the request, when the
    /// character is free and may use that skill on the object now.
    pub fn use_skill_on(&mut self, cell: i32, skill: u32) -> Vec<Output> {
        let busy = self.own_actor().is_none_or(|me| me.movement.is_some())
            || self.my_movement.is_some()
            || self.gathering.is_some()
            || self.fight.is_some();
        if busy || !self.usable_skills(cell).contains(&skill) {
            return vec![];
        }
        self.go_use(cell, skill)
    }

    /// Puts the notices of the game that are not there yet in the chat box, as lines nobody said.
    pub fn show_notices(&mut self) {
        let from = self.infos_shown.min(self.infos.len());
        self.chat.extend(self.infos[from..].iter().map(|t| ChatLine {
            channel: String::new(),
            name: String::new(),
            text: t.clone(),
        }));
        self.infos_shown = self.infos.len();
    }

    /// The interactive object of a cell: its name and the skills it takes.
    pub fn object_at(&self, cell: i32) -> Option<&(String, Vec<u32>)> {
        let c = self.map.as_ref()?.plain.cells.get(usize::try_from(cell).ok()?)?;
        self.object_skills.get(&u32::from(c.fields().object2))
    }

    /// The skills the character can use on the object of the cell now: the object is ready and the skills it takes
    /// that are among the ones of the jobs of the character.
    pub fn usable_skills(&self, cell: i32) -> Vec<u32> {
        let Some((_, skills)) = self.object_at(cell) else { return vec![] };
        let ready = u16::try_from(cell)
            .ok()
            .and_then(|c| self.objects.get(&c))
            .is_none_or(|o| o.state == retro_protocol::map::object_state::READY && o.interactive != Some(false));
        if !ready {
            return vec![];
        }
        skills.iter().copied().filter(|s| self.jobs.values().any(|j| j.skills.iter().any(|k| k.skill == *s))).collect()
    }

    /// The first skill of [`Self::usable_skills`].
    pub fn usable_skill(&self, cell: i32) -> Option<u32> {
        self.usable_skills(cell).first().copied()
    }

    /// `GDC`: a cell of the map changes. `data` is the 10 cell symbols and the hex mask of the fields the change carries;
    /// the movement field (bit 0x800) is the one doors use, and a mask of zero gives the cell back as the map has it.
    fn change_cell(&mut self, cell: u16, data: &str) {
        let Some(map) = &mut self.map else { return };
        let (Some(text), Some(mask)) = (data.get(..10), data.get(10..).and_then(|m| u32::from_str_radix(m, 16).ok()))
        else {
            return;
        };
        let Ok(new) = retro_data::map::Cell::from_text(text.as_bytes()) else { return };
        let i = usize::from(cell);
        if mask & 0x800 == 0 && mask != 0 || i >= map.plain.cells.len() || i >= map.grid.cells.len() {
            return;
        }
        map.plain.cells[i].raw[2] = new.raw[2];
        map.grid.cells[i].movement = new.fields().movement;
    }

    /// The player clicked a map point (original client pixels, map origin at 0, 0).
    pub fn click(&mut self, x: f32, y: f32) -> Vec<Output> {
        let Some(c) = self.map.as_ref().and_then(|m| m.grid.cell_at_point(x, y)) else { return vec![] };
        self.click_cell(c)
    }

    /// In a fight: chooses the spell for the next cell click (in my turn).
    /// Picks the weapon strike for the next cell click (the weapon place of the bar); a second click drops it.
    pub fn select_weapon(&mut self) {
        self.select_spell(crate::fight::WEAPON);
    }

    pub fn select_spell(&mut self, spell: u32) {
        if let Some(f) = self.fight.as_mut().filter(|f| f.my_turn()) {
            f.selected_spell = if f.selected_spell == Some(spell) { None } else { Some(spell) };
        }
    }

    /// The bag object an item place of the bar stands for: the one with its model and effects, not worn. None when
    /// the object is used up (the place keeps its model, as the server keeps it).
    pub fn shortcut_item(&self, place: u32) -> Option<&retro_protocol::inventory::CarriedItem> {
        let (model, effects) = self.shortcuts.get(&place)?;
        self.items.values().find(|i| i.model == *model && i.effects == *effects && i.position.is_none())
    }

    /// The object a click on an item place uses, when the bag's use applies to it (`UseItem`).
    pub fn shortcut_use(&self, place: u32) -> Option<u32> {
        let item = self.shortcut_item(place)?;
        (crate::character::item_action(self, item) == crate::character::ItemAction::Use).then_some(item.id)
    }

    /// In a fight, the confirm key: ready in placement, pass in my turn.
    pub fn fight_confirm(&mut self) -> Vec<Output> {
        let Some(f) = &self.fight else { return vec![] };
        let r = match f.phase {
            FightPhase::Placement => f.ready(!f.my_fighter().is_some_and(|x| x.ready)),
            _ => f.pass(),
        };
        r.map(|m| vec![Output::Send(m)]).unwrap_or_default()
    }

    pub fn speak(&mut self, text: &str) -> Vec<Output> {
        self.speak_in('*', text)
    }

    /// Speaks in a channel (`*` map, `#` team, `$` group, `%` guild, `!` alignment, `?` recruitment, `:` trade, `^`
    /// newbies, `@` admin). A text that starts with `/<name> ` is a private message to that name.
    pub fn speak_in(&mut self, channel: char, text: &str) -> Vec<Output> {
        let text = text.trim();
        if text.is_empty() {
            return vec![];
        }
        if let Some((name, rest)) = text
            .strip_prefix('/')
            .and_then(|r| r.split_once(' '))
            .filter(|(n, r)| n.chars().count() >= 2 && !r.trim().is_empty())
        {
            return vec![Output::Send(C::Whisper { name: name.to_owned(), text: rest.trim().to_owned() })];
        }
        vec![Output::Send(C::Speak { channel, text: text.to_owned() })]
    }

    /// Turns a chat channel on or off (the chat filters and the options send it).
    pub fn set_channel(&mut self, on: bool, channel: char) -> Vec<Output> {
        vec![Output::Send(C::Channel { on, channel })]
    }

    /// The wings of the alignment: `*` asks what turning them off costs, `+` turns them on, `-` off (`GP`).
    pub fn toggle_wings(&mut self, kind: char) -> Vec<Output> {
        vec![Output::Send(C::Wings(kind))]
    }

    /// Asks the server what the conquest window shows on `tab` (`Cb`, `CB`, `CW`, `CIJ`).
    pub fn ask_conquest(&mut self, tab: crate::conquest::Tab) -> Vec<Output> {
        crate::conquest::ConquestWindow::questions(tab).into_iter().map(Output::Send).collect()
    }

    /// Asks the server for the fights of the map (`fL`).
    pub fn ask_fights(&mut self) -> Vec<Output> {
        crate::fight_options::questions().into_iter().map(Output::Send).collect()
    }

    /// The chief turns an option of its fight on or off (`fN`, `fP`, `fH`, `fS`); the answer is `Go`.
    pub fn toggle_fight_option(&mut self, option: crate::fight_options::Option4) -> Vec<Output> {
        vec![Output::Send(option.click())]
    }

    /// Leaves the fight in its placement, or (the chief) expels the teammate (`GQ`).
    pub fn leave_fight(&mut self, teammate: Option<i64>) -> Vec<Output> {
        vec![Output::Send(C::LeaveFight(teammate))]
    }

    /// Joins the fight of the prism of the subarea (`CFJ`).
    pub fn join_prism_fight(&mut self) -> Vec<Output> {
        vec![Output::Send(C::PrismJoin)]
    }

    /// The date of the server (`BD`), the who-is of a name (`BW`; empty for oneself), away or invisible (`BYA`, `BYI`) and a
    /// smiley (`BS`).
    pub fn ask_date(&mut self) -> Vec<Output> {
        vec![Output::Send(C::AskDate)]
    }

    pub fn ask_who_is(&mut self, name: &str) -> Vec<Output> {
        vec![Output::Send(C::WhoIs(name.to_owned()))]
    }

    pub fn toggle_state(&mut self, invisible: bool) -> Vec<Output> {
        vec![Output::Send(C::SetState(if invisible { 'I' } else { 'A' }))]
    }

    pub fn show_smiley(&mut self, number: u32) -> Vec<Output> {
        vec![Output::Send(C::Smiley(number))]
    }

    /// The logical scene now (C23): map, actors on cells, animations by name, highlighted path. No pixels.
    pub fn logical_scene(&self) -> LogicalScene {
        let Some(map) = &self.map else { return LogicalScene { now_ms: self.now_ms, ..Default::default() } };
        let mut highlighted: Vec<(i32, CellRole)> = Vec::new();
        if let Some(f) = &self.fight {
            let level = f.selected_spell.and_then(|s| self.spell_levels.get(&s));
            let panel = FightPanel::build(f, Some(&map.grid), level, self.now_ms);
            let tag = |cells: &[i32], role| cells.iter().map(move |&c| (c, role)).collect::<Vec<_>>();
            highlighted.extend(tag(&panel.placement_cells, CellRole::PlacementMine));
            highlighted.extend(tag(&panel.enemy_placement_cells, CellRole::PlacementEnemy));
            if panel.my_turn {
                match level {
                    Some(_) => highlighted.extend(tag(&panel.range_cells, CellRole::Range)),
                    None if self.shown_path.is_empty() => {
                        highlighted.extend(tag(&f.reachable(&map.grid), CellRole::Reachable))
                    }
                    None => {}
                }
            }
        }
        for &c in &self.shown_path {
            if !highlighted.iter().any(|(h, _)| *h == c) {
                highlighted.push((c, CellRole::Path));
            }
        }
        LogicalScene {
            now_ms: self.now_ms,
            map: Some(LogicalMap { id: map.id, seed: self.seed }),
            actors: self.actors.values().map(|a| a.logical(&map.grid, self.now_ms)).collect(),
            highlighted,
        }
    }

    /// Builds the 2D map scene with the actors, with the map at the origin (`offset`): the logical scene translated by
    /// [`crate::render2d::render`].
    pub fn scene(&self, rec: &mut Resources, width: u32, height: u32, offset: (f32, f32)) -> Scene {
        let logical = self.logical_scene();
        match &self.map {
            Some(map) => crate::render2d::render(&logical, &map.plain, &map.grid, rec, width, height, offset),
            None => Scene::new(width, height, crate::render2d::MAP_BACKGROUND),
        }
    }
}

#[cfg(test)]
mod shortcut_bar_tests {
    use super::*;
    use retro_protocol::fight::FightJoin;
    use retro_protocol::inventory::CarriedItem;

    fn join() -> S {
        S::FightJoined(FightJoin { state: 2, cancel_button: true, duel: false, spectator: false, time_ms: 0, kind: 4 })
    }

    fn bag_item(id: u32, model: u32, effects: &str) -> CarriedItem {
        CarriedItem { id, model, quantity: 1, position: None, effects: effects.into() }
    }

    #[test]
    fn the_bar_starts_on_the_spells_and_a_fight_opens_them_while_its_end_turns_to_the_items() {
        let mut game = GameState::new(7);
        assert_eq!(game.shortcut_tab, ShortcutTab::Spells, "the spells page is the one drawn first");
        game.shortcut_tab = ShortcutTab::Items;
        game.apply(&join());
        assert_eq!(game.shortcut_tab, ShortcutTab::Spells, "entering a fight shows the spells");
        game.shortcut_tab = ShortcutTab::Items;
        game.apply(&S::FightEnded { duration_ms: Some(9), raw: "9|5|0".into() });
        assert_eq!(game.shortcut_tab, ShortcutTab::Items, "the end of the fight shows the items");
    }

    #[test]
    fn leaving_a_fight_before_it_began_also_shows_the_items() {
        let mut game = GameState::new(7);
        game.apply(&join());
        game.apply(&S::FightLeft);
        assert_eq!(game.shortcut_tab, ShortcutTab::Items);
    }

    #[test]
    fn an_item_place_stands_for_the_bag_object_with_its_model_and_effects_and_uses_it() {
        let mut game = GameState::new(7);
        game.apply(&S::ShortcutAdded { place: 3, model: 4001, effects: "a#1".into() });
        assert_eq!(
            game.shortcut_item(3),
            None,
            "no object in the bag: the place keeps its model and shows nothing to use"
        );
        game.items.insert(9, bag_item(9, 4002, "a#1"));
        game.items.insert(10, bag_item(10, 4001, ""));
        game.items.insert(11, bag_item(11, 4001, "a#1"));
        game.item_kinds.insert(4001, 33);
        assert_eq!(game.shortcut_item(3).map(|i| i.id), Some(11), "the model and the effects must both match");
        assert_eq!(game.shortcut_use(3), Some(11), "a usable object is used the way the bag does");
        game.item_kinds.insert(4001, 1);
        assert_eq!(game.shortcut_use(3), None, "an object the bag would wear is not used from the bar");
        assert_eq!(game.shortcut_use(4), None, "an empty place uses nothing");
    }
}
