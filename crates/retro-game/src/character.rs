//! The character windows (C18): what each window lists and what a click on a row does.
//! Specification: `ESPECIFICACOES/17-personagem.md`.

use crate::inventory_panel::{InventoryLine, InventoryPanel};
use crate::quest_journal::{JournalLine, QuestJournal};
use crate::resources::Resources;
use crate::state::GameState;
use crate::texts;
use crate::ui::Request;
use crate::windows::{Kind, Window, WindowOutput};
use retro_data::typed_lang::Items;
use retro_protocol::inventory::{slot, BaseStat, CarriedItem};
use retro_protocol::ClientMessage as C;

/// Highest level of a spell.
pub const MAX_SPELL_LEVEL: u8 = 6;
/// Rows of the stats window before the six base stats (life, energy, experience, AP, MP, initiative, prospecting,
/// kamas, capital).
pub const STAT_ROWS_BEFORE: usize = 9;

/// Spell points needed to raise a spell from `level` to the next one: as many as the level it is at.
pub fn spell_cost(level: u8) -> i64 {
    i64::from(level)
}

/// Where an item of this kind is worn (the kind number of the items lang); none for what is not equipment.
/// `free` says whether a position is free now (rings and trophies take the first free place).
pub fn slot_of_kind(kind: u32, free: impl Fn(u8) -> bool) -> Option<u8> {
    match kind {
        1 => Some(slot::AMULET),
        2..=8 | 19..=22 => Some(slot::WEAPON),
        9 => Some(if free(slot::RING_LEFT) || !free(slot::RING_RIGHT) { slot::RING_LEFT } else { slot::RING_RIGHT }),
        10 => Some(slot::BELT),
        11 => Some(slot::BOOTS),
        16 => Some(slot::HAT),
        17 | 81 => Some(slot::CAPE),
        18 => Some(slot::PET),
        23 => Some((slot::TROPHY_FIRST..=slot::TROPHY_LAST).find(|p| free(*p)).unwrap_or(slot::TROPHY_FIRST)),
        82 => Some(slot::SHIELD),
        _ => None,
    }
}

/// The inventory model of the state (the names come from the lang when the resources are there).
pub fn inventory_panel(game: &GameState, rec: Option<&Resources>) -> InventoryPanel {
    match rec {
        Some(r) => InventoryPanel::build(game, &r.lang.items),
        None => InventoryPanel::build(game, &Items::default()),
    }
}

/// The quest journal of the state, with the picked quest's detail (the names come from the lang when the resources
/// are there).
pub fn quest_journal(game: &GameState, rec: Option<&Resources>, picked: Option<u32>) -> QuestJournal {
    let (quests, npcs) = match rec {
        Some(r) => (r.lang.quests.clone(), r.lang.npcs.clone()),
        None => Default::default(),
    };
    QuestJournal::build(&game.quests, &game.quest_status, &quests, &npcs, picked)
}

/// What the action column of an item does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemAction {
    /// Wear it at this position.
    Wear(u8),
    /// Take it back to the bag.
    TakeOff,
    Use,
}

pub fn item_action(game: &GameState, item: &CarriedItem) -> ItemAction {
    if item.position.is_some() {
        return ItemAction::TakeOff;
    }
    let kind = game.item_kinds.get(&item.model).copied();
    let free = |p: u8| !game.items.values().any(|i| i.position == Some(p));
    match kind.and_then(|k| slot_of_kind(k, free)) {
        Some(p) => ItemAction::Wear(p),
        None => ItemAction::Use,
    }
}

/// The base stat of row `row` of the stats window.
pub fn stat_of_row(row: usize) -> Option<BaseStat> {
    row.checked_sub(STAT_ROWS_BEFORE).and_then(|i| BaseStat::ALL.get(i).copied())
}

/// Rows of a window (reserve drawing and clicks).
pub fn rows(kind: Kind, game: &GameState, rec: Option<&Resources>, picked_quest: Option<u32>) -> Vec<String> {
    match kind {
        Kind::Stats => {
            let Some(s) = &game.stats else { return Vec::new() };
            let pair = |p: Option<(i64, i64)>| p.unwrap_or_default();
            let (xp, _, next) = s.experience().unwrap_or_default();
            let mut v = vec![
                texts::stat_pair(texts::LIFE, pair(s.life())),
                texts::stat_pair(texts::ENERGY, pair(s.energy())),
                texts::stat_pair(texts::EXPERIENCE, (xp, next)),
                texts::stat_value(texts::ACTION_POINTS, s.ap().map_or(0, |x| x.value())),
                texts::stat_value(texts::MOVEMENT_POINTS, s.mp().map_or(0, |x| x.value())),
                texts::stat_value(texts::INITIATIVE, s.initiative().unwrap_or_default()),
                texts::stat_value(texts::PROSPECTING, s.prospecting().unwrap_or_default()),
                texts::stat_value(texts::KAMAS, s.kamas().unwrap_or_default()),
                texts::stat_value(texts::CAPITAL, s.capital().unwrap_or_default()),
            ];
            v.extend(
                inventory_panel(game, rec)
                    .stats
                    .iter()
                    .map(|l| texts::stat_parts(texts::base_stat(l.stat), l.base, l.total - l.base)),
            );
            v
        }
        Kind::Spells => game
            .spells
            .iter()
            .map(|s| {
                let name =
                    rec.and_then(|r| r.lang.spells.get(&s.id)).map_or_else(|| s.id.to_string(), |x| x.name.clone());
                texts::spell_row(&name, s.level)
            })
            .collect(),
        Kind::Guild => guild_rows(game)
            .into_iter()
            .map(|r| match r {
                GuildRow::Invited => {
                    let i = game.guild_invite.as_ref().expect("an invitation");
                    texts::guild_invited(&i.name, &i.guild)
                }
                GuildRow::Heading => {
                    let g = game.guild.as_ref().expect("in a guild");
                    texts::guild_heading(&g.name, g.level, g.experience)
                }
                GuildRow::Member(index) => {
                    let m = &game.guild.as_ref().expect("in a guild").members[index];
                    texts::guild_member(m.name(), m.level(), m.rank(), m.connected())
                }
                GuildRow::Nothing => texts::NO_GUILD.to_owned(),
            })
            .collect(),
        Kind::WorldMap => {
            let (Some(map), Some(r)) = (&game.map, rec) else { return Vec::new() };
            let maps = &r.lang.maps;
            let Some(here) = maps.maps.get(&map.id) else { return vec![texts::UNKNOWN_PLACE.to_owned()] };
            let subarea = maps.subareas.get(&here.subarea);
            let area = subarea.and_then(|s| maps.areas.get(&s.area));
            let world = area.and_then(|a| maps.superareas.get(&a.superarea));
            let mut v = vec![
                texts::map_position(here.x, here.y),
                texts::map_place(texts::SUBAREA, subarea.map_or("", |s| s.name.as_str())),
                texts::map_place(texts::AREA, area.map_or("", |a| a.name.as_str())),
                texts::map_place(texts::WORLD, world.map_or("", String::as_str)),
                String::new(),
            ];
            // what lies one position away, by name when it is another sub-area
            let around = maps.around(map.id, WORLD_MAP_RADIUS);
            let at = |dx: i32, dy: i32| around.iter().find(|(x, y, _)| (*x, *y) == (dx, dy)).map(|(_, _, id)| *id);
            for (name, dx, dy) in
                [(texts::NORTH, 0, -1), (texts::SOUTH, 0, 1), (texts::WEST, -1, 0), (texts::EAST, 1, 0)]
            {
                let place = at(dx, dy)
                    .and_then(|id| maps.maps.get(&id))
                    .and_then(|m| maps.subareas.get(&m.subarea))
                    .map_or(texts::NO_MAP, |s| s.name.as_str());
                v.push(texts::map_place(name, place));
            }
            v.push(String::new());
            // the surroundings drawn with letters: one row per latitude, the character in the middle
            for dy in -WORLD_MAP_RADIUS..=WORLD_MAP_RADIUS {
                let line: String = (-WORLD_MAP_RADIUS..=WORLD_MAP_RADIUS)
                    .map(|dx| match (dx, dy, at(dx, dy)) {
                        (0, 0, _) => texts::MAP_HERE,
                        (_, _, Some(_)) => texts::MAP_THERE,
                        _ => texts::MAP_NOTHING,
                    })
                    .collect();
                v.push(line);
            }
            v
        }
        Kind::Emotes => {
            let mut v = vec![texts::TURN.to_owned()];
            v.extend(
                listed_emotes(game)
                    .into_iter()
                    .map(|e| rec.map_or_else(String::new, |r| emote_name(&r.lang.emotes, e))),
            );
            v
        }
        Kind::Party => party_rows(game)
            .into_iter()
            .map(|r| match r {
                PartyRow::Invited => {
                    texts::party_invited(game.party_invite.as_ref().map_or("", |(from, _)| from.as_str()))
                }
                PartyRow::Waiting => texts::party_waiting(game.party_invite.as_ref().map_or("", |(_, to)| to.as_str())),
                PartyRow::Member(id) => {
                    let p = game.party.as_ref().expect("in a group");
                    let m = &p.members[&id];
                    texts::party_member(m.name(), m.level(), m.life(), p.leader == Some(id))
                }
                PartyRow::Leave => texts::LEAVE_PARTY.to_owned(),
                PartyRow::Nothing => texts::NO_PARTY.to_owned(),
            })
            .collect(),
        Kind::Friends => friend_rows(game)
            .into_iter()
            .map(|r| match r {
                FriendRow::Heading(enemy) => (if enemy { texts::ENEMIES } else { texts::FRIENDS_TITLE }).to_owned(),
                FriendRow::Entry { enemy, index } => {
                    let e = &(if enemy { &game.enemies } else { &game.friends })[index];
                    texts::friend_row(&e.nickname, e.character(), e.level())
                }
                FriendRow::Nobody => texts::NOBODY.to_owned(),
            })
            .collect(),
        Kind::Jobs => {
            // each job with its level and experience, then its skills
            let mut v = Vec::new();
            for (id, job) in &game.jobs {
                let name = rec.and_then(|r| r.lang.jobs.get(id)).cloned().unwrap_or_else(|| texts::unknown_text(*id));
                v.push(texts::job_row(&name, job.level, job.experience));
                for s in &job.skills {
                    let skill = rec
                        .and_then(|r| r.lang.skills.get(&s.skill))
                        .map_or_else(|| texts::unknown_text(s.skill), |x| x.name.clone());
                    v.push(if s.crafts() {
                        texts::craft_skill(&skill, s.params[0], s.params[3])
                    } else {
                        texts::gather_skill(&skill, s.params[0], s.params[1], s.params[3])
                    });
                }
            }
            if v.is_empty() {
                v.push(texts::NO_JOBS.to_owned());
            }
            v
        }
        Kind::Craft => {
            let name = |model: u32| {
                rec.and_then(|r| r.lang.items.items.get(&model)).map_or_else(|| model.to_string(), |x| x.name.clone())
            };
            let Some(c) = &game.craft else { return Vec::new() };
            craft_rows(game)
                .into_iter()
                .map(|r| match r {
                    CraftRow::Heading => {
                        let skill = rec.and_then(|r| r.lang.skills.get(&c.skill)).map(|s| s.name.clone());
                        texts::craft_heading(&skill.unwrap_or_default(), c.ingredients.len(), c.slots)
                    }
                    CraftRow::Ingredient(id) => {
                        let put = c.ingredients.iter().find(|i| i.item == id).map_or(0, |i| i.quantity);
                        let item = game.items.get(&id).map_or_else(|| id.to_string(), |i| name(i.model));
                        texts::item_row(&item, put, false)
                    }
                    CraftRow::Recipe => texts::craft_recipe(rec.and_then(|r| recipe_for(r, game)).map(name).as_deref()),
                    CraftRow::Make => texts::CRAFT_MAKE_ROW.to_owned(),
                    CraftRow::Result(r) => {
                        let made = match r {
                            retro_protocol::inventory::CraftResult::Made(m) => Some(name(m)),
                            _ => None,
                        };
                        texts::craft_result(r, made.as_deref())
                    }
                    CraftRow::Header => texts::IN_THE_BAG.to_owned(),
                    CraftRow::Mine(id) => {
                        let i = &game.items[&id];
                        texts::item_row(&name(i.model), i.quantity, false)
                    }
                })
                .collect()
        }
        Kind::Bank => {
            let name = |model: u32| {
                rec.and_then(|r| r.lang.items.items.get(&model)).map_or_else(|| model.to_string(), |x| x.name.clone())
            };
            bank_rows(game)
                .into_iter()
                .map(|r| match r {
                    BankRow::Kamas(k) => texts::bank_kamas(k),
                    BankRow::Mine(id) => {
                        let i = &game.items[&id];
                        texts::item_row(&name(i.model), i.quantity, false)
                    }
                    BankRow::Header => texts::IN_THE_BANK.to_owned(),
                    BankRow::Stored(id) => {
                        let i = &game.bank.as_ref().expect("the bank is open").items[&id];
                        texts::item_row(&name(i.model), i.quantity, false)
                    }
                })
                .collect()
        }
        Kind::Trade => {
            let item_name = |model: u32| {
                rec.and_then(|r| r.lang.items.items.get(&model)).map_or_else(|| model.to_string(), |x| x.name.clone())
            };
            let partner = game.trade.as_ref().and_then(|t| game.actors.get(&t.partner)).map(|a| a.name.clone());
            let partner = partner.unwrap_or_default();
            trade_rows(game)
                .into_iter()
                .map(|r| match r {
                    TradeRow::Asked => texts::trade_asked(&partner),
                    TradeRow::Waiting => texts::trade_waiting(&partner),
                    TradeRow::MyKamas(k) => texts::trade_my_kamas(k),
                    TradeRow::Mine { item, offered } => {
                        let i = &game.items[&item];
                        texts::trade_mine(&item_name(i.model), i.quantity, offered)
                    }
                    TradeRow::TheirKamas(k) => texts::trade_their_kamas(&partner, k),
                    TradeRow::Theirs { model, quantity } => texts::item_row(&item_name(model), quantity, false),
                    TradeRow::Ready { mine, theirs } => texts::trade_ready(mine, theirs),
                })
                .collect()
        }
        Kind::Quests => {
            // the sections, then the step, its description and its objectives of the picked one
            let journal = quest_journal(game, rec, picked_quest);
            let mut v: Vec<String> = journal
                .lines()
                .into_iter()
                .map(|l| match l {
                    JournalLine::Header(h) => h.to_owned(),
                    JournalLine::Quest(q) => q.name,
                })
                .collect();
            if let Some(d) = journal.detail {
                v.push(String::new());
                v.push(d.step_name);
                v.extend(crate::dialog::wrap(&d.description, QUEST_CHARS));
                v.extend(d.objectives.iter().map(|o| texts::quest_objective(&o.text, o.done)));
            }
            v
        }
        Kind::Shop => {
            let name = |model: u32| {
                rec.and_then(|r| r.lang.items.items.get(&model)).map_or_else(|| model.to_string(), |x| x.name.clone())
            };
            let offers = game.shop.iter().flat_map(|s| s.offers.iter());
            let mut v: Vec<String> = offers.map(|o| texts::shop_offer(&name(o.model), o.price)).collect();
            v.extend(bag_items(game).into_iter().map(|i| texts::item_row(&name(i.model), i.quantity, false)));
            v
        }
        Kind::Inventory => inventory_panel(game, rec)
            .lines()
            .into_iter()
            .map(|l| match l {
                InventoryLine::Header(h) => h,
                InventoryLine::Item(i) => texts::item_row(&i.name, i.quantity, i.action == ItemAction::TakeOff),
            })
            .collect(),
    }
}

/// Labels of the two action columns of row `row` (none: no action there).
pub fn row_actions(
    kind: Kind,
    game: &GameState,
    row: usize,
    pending_destroy: Option<u32>,
) -> [Option<&'static str>; 2] {
    match kind {
        Kind::Stats => {
            let can = stat_of_row(row).is_some() && game.stats.as_ref().and_then(|s| s.capital()).unwrap_or(0) > 0;
            [can.then_some(texts::RAISE), None]
        }
        Kind::Spells => {
            let points = game.stats.as_ref().and_then(|s| s.spell_points()).unwrap_or(0);
            let can = game.spells.get(row).is_some_and(|s| s.level < MAX_SPELL_LEVEL && points >= spell_cost(s.level));
            [can.then_some(texts::RAISE), None]
        }
        Kind::Guild => match guild_rows(game).get(row) {
            Some(GuildRow::Invited) => [Some(texts::ACCEPT), Some(texts::REFUSE)],
            Some(GuildRow::Member(index)) => {
                let mine = game.guild.as_ref().and_then(|g| g.members.get(*index)).map(|m| m.id()) == Some(game.me);
                [Some(if mine { texts::LEAVE } else { texts::KICK }), None]
            }
            _ => [None, None],
        },
        Kind::Emotes => match row {
            0 => [Some(texts::TURN_LEFT), Some(texts::TURN_RIGHT)],
            n if n <= listed_emotes(game).len() => [Some(texts::DO_EMOTE), None],
            _ => [None, None],
        },
        Kind::Party => match party_rows(game).get(row) {
            Some(PartyRow::Invited) => [Some(texts::ACCEPT), Some(texts::REFUSE)],
            Some(PartyRow::Waiting) => [None, Some(texts::CANCEL)],
            Some(PartyRow::Member(id)) => {
                let leading = game.party.as_ref().is_some_and(|p| p.leader == game.me);
                [(leading && Some(*id) != game.me).then_some(texts::KICK), None]
            }
            Some(PartyRow::Leave) => [Some(texts::LEAVE), None],
            _ => [None, None],
        },
        Kind::Friends => match friend_rows(game).get(row) {
            Some(FriendRow::Entry { .. }) => [Some(texts::REMOVE), None],
            _ => [None, None],
        },
        Kind::Craft => match craft_rows(game).get(row) {
            Some(CraftRow::Ingredient(_)) => [Some(texts::TAKE_BACK), None],
            Some(CraftRow::Make) => [Some(texts::CRAFT_MAKE), None],
            Some(CraftRow::Mine(_)) => [Some(texts::PUT), None],
            _ => [None, None],
        },
        Kind::Bank => match bank_rows(game).get(row) {
            Some(BankRow::Kamas(_)) => [Some(texts::DEPOSIT_KAMAS), Some(texts::WITHDRAW_KAMAS)],
            Some(BankRow::Mine(_)) => [Some(texts::STORE), None],
            Some(BankRow::Stored(_)) => [Some(texts::TAKE_OUT), None],
            _ => [None, None],
        },
        Kind::Trade => match trade_rows(game).get(row) {
            Some(TradeRow::Asked) => [Some(texts::ACCEPT), Some(texts::REFUSE)],
            Some(TradeRow::Waiting) => [None, Some(texts::CANCEL)],
            Some(TradeRow::MyKamas(_)) => [Some(texts::MORE_KAMAS), Some(texts::NO_KAMAS)],
            Some(TradeRow::Mine { offered, .. }) => [Some(texts::PUT), (*offered > 0).then_some(texts::TAKE_BACK)],
            Some(TradeRow::Ready { mine, .. }) => {
                [Some(if *mine { texts::NOT_READY } else { texts::CONFIRM_TRADE }), Some(texts::LEAVE)]
            }
            _ => [None, None],
        },
        Kind::Shop => match shop_row(game, row) {
            Some(ShopRow::Offer(_)) => [Some(texts::BUY), None],
            Some(ShopRow::Mine(_)) => [Some(texts::SELL), None],
            None => [None, None],
        },
        Kind::Inventory => match inventory_panel(game, None).item_at(row) {
            Some(i) => {
                let action = match i.action {
                    ItemAction::Wear(_) => texts::WEAR,
                    ItemAction::TakeOff => texts::TAKE_OFF,
                    ItemAction::Use => texts::USE,
                };
                let destroy = if pending_destroy == Some(i.id) { texts::CONFIRM_DESTROY } else { texts::DESTROY };
                // a worn item is taken off before it can be destroyed
                [Some(action), (i.action != ItemAction::TakeOff).then_some(destroy)]
            }
            None => [None, None],
        },
        _ => [None, None],
    }
}

/// Whether row `row` of the reserve panel is the picked one (a quest is picked by its number, the rest by row).
pub fn row_picked(w: &Window, game: &GameState, row: usize) -> bool {
    match w.kind {
        Kind::Quests => w.picked_quest.is_some() && quest_journal(game, None, None).quest_at(row) == w.picked_quest,
        _ => w.selected == Some(row),
    }
}

/// A click on row `row`; `column`: 0 the row itself, 1 and 2 the action columns.
pub fn row_click(w: &mut Window, game: &mut GameState, row: usize, column: u8) -> WindowOutput {
    if w.kind == Kind::Quests {
        // picking a quest asks where the character is in it; a heading picks nothing
        let Some(id) = quest_journal(game, None, None).quest_at(row) else { return WindowOutput::default() };
        w.picked_quest = Some(id);
        return WindowOutput { open: None, close: false, requests: vec![Request::Send(C::QuestSteps(id))] };
    }
    w.selected = Some(row);
    let pending = w.pending_destroy.take();
    let labels = row_actions(w.kind, game, row, pending);
    let Some(_) = column.checked_sub(1).and_then(|c| labels.get(usize::from(c)).copied().flatten()) else {
        return WindowOutput::default();
    };
    let send = |m: C| WindowOutput { open: None, close: false, requests: vec![Request::Send(m)] };
    match w.kind {
        Kind::Stats => stat_of_row(row).map(|b| send(C::BoostStat(b))).unwrap_or_default(),
        Kind::Spells => game.spells.get(row).map(|s| send(C::BoostSpell(s.id))).unwrap_or_default(),
        Kind::Guild => match (guild_rows(game).get(row), column) {
            (Some(GuildRow::Invited), 1 | 2) => {
                let inviter = game.guild_invite.as_ref().map_or(0, |i| i.inviter);
                send(C::GuildAnswer { accept: column == 1, inviter })
            }
            (Some(GuildRow::Member(index)), 1) => {
                let name = game.guild.as_ref().and_then(|g| g.members.get(*index)).map(|m| m.name().to_owned());
                name.map(|n| send(C::GuildKick(n))).unwrap_or_default()
            }
            _ => WindowOutput::default(),
        },
        Kind::Emotes => {
            let direction = game.own_actor().map_or(1, |a| a.direction);
            match (row, column) {
                (0, 1) => send(C::Turn((direction + 7) % 8)),
                (0, 2) => send(C::Turn((direction + 1) % 8)),
                (n, 1) => match listed_emotes(game).get(n - 1) {
                    Some(e) => send(C::UseEmote(*e)),
                    None => WindowOutput::default(),
                },
                _ => WindowOutput::default(),
            }
        }
        Kind::Party => match (party_rows(game).get(row), column) {
            (Some(PartyRow::Invited), 1) => send(C::PartyAccept),
            (Some(PartyRow::Invited | PartyRow::Waiting), 2) => send(C::PartyRefuse),
            (Some(PartyRow::Member(id)), 1) => send(C::PartyLeave(Some(*id))),
            (Some(PartyRow::Leave), 1) => send(C::PartyLeave(None)),
            _ => WindowOutput::default(),
        },
        Kind::Friends => match (friend_rows(game).get(row), column) {
            (Some(FriendRow::Entry { enemy, index }), 1) => {
                let nickname = (if *enemy { &game.enemies } else { &game.friends })[*index].nickname.clone();
                game.removing_friend = Some((*enemy, nickname.clone()));
                send(C::FriendRemove { enemy: *enemy, nickname })
            }
            _ => WindowOutput::default(),
        },
        Kind::Craft => match (craft_rows(game).get(row), column) {
            (Some(CraftRow::Ingredient(item)), 1) => send(C::TradeItem { add: false, item: *item, quantity: 1 }),
            (Some(CraftRow::Make), 1) => send(C::TradeReady),
            (Some(CraftRow::Mine(item)), 1) => send(C::TradeItem { add: true, item: *item, quantity: 1 }),
            _ => WindowOutput::default(),
        },
        Kind::Bank => match (bank_rows(game).get(row), column) {
            (Some(BankRow::Kamas(_)), 1) => send(C::TradeKamas(TRADE_KAMAS_STEP)),
            (Some(BankRow::Kamas(_)), 2) => send(C::TradeKamas(-TRADE_KAMAS_STEP)),
            (Some(BankRow::Mine(item)), 1) => send(C::TradeItem { add: true, item: *item, quantity: 1 }),
            (Some(BankRow::Stored(item)), 1) => send(C::TradeItem { add: false, item: *item, quantity: 1 }),
            _ => WindowOutput::default(),
        },
        Kind::Trade => match (trade_rows(game).get(row), column) {
            (Some(TradeRow::Asked), 1) => send(C::ExchangeAccept),
            (Some(TradeRow::Asked | TradeRow::Waiting | TradeRow::Ready { .. }), 2) => send(C::ExchangeLeave),
            (Some(TradeRow::MyKamas(k)), 1) => send(C::TradeKamas(k + TRADE_KAMAS_STEP)),
            (Some(TradeRow::MyKamas(_)), 2) => send(C::TradeKamas(0)),
            (Some(TradeRow::Mine { item, .. }), 1) => send(C::TradeItem { add: true, item: *item, quantity: 1 }),
            (Some(TradeRow::Mine { item, .. }), 2) => send(C::TradeItem { add: false, item: *item, quantity: 1 }),
            (Some(TradeRow::Ready { .. }), 1) => send(C::TradeReady),
            _ => WindowOutput::default(),
        },
        // (never reached: quest rows have no action column; a click on the row itself asks for the quest below)
        Kind::Shop => match shop_row(game, row) {
            Some(ShopRow::Offer(model)) => send(C::ShopBuy { model, quantity: 1 }),
            Some(ShopRow::Mine(item)) => send(C::ShopSell { item, quantity: 1 }),
            None => WindowOutput::default(),
        },
        Kind::Inventory => {
            let panel = inventory_panel(game, None);
            let Some(i) = panel.item_at(row) else { return WindowOutput::default() };
            if column == 2 {
                // the first click arms the destruction, the second one on the same item does it
                if pending == Some(i.id) {
                    return send(C::DestroyItem { id: i.id, quantity: i.quantity });
                }
                w.pending_destroy = Some(i.id);
                return WindowOutput::default();
            }
            panel.activate(i.id).map(send).unwrap_or_default()
        }
        _ => WindowOutput::default(),
    }
}

/// What one spend on the base stat with this number takes from the capital, from the table of the breed. Without a
/// line for it (no table in the pack) one point is enough, as the server does when it has no table either.
pub fn raise_cost(game: &GameState, panel: &InventoryPanel, number: u8) -> i64 {
    let base = panel.stats.iter().find(|l| l.stat.number() == number).map_or(0, |l| l.base);
    game.boost_costs.step(game.breed, number, base).map_or(1, |(cost, _)| cost)
}

/// A click on the "+" of the base stat with this number, in the window drawn from the pack: it only goes when the
/// capital pays the cost of the point.
pub fn raise_click(game: &GameState, number: u8) -> WindowOutput {
    let capital = game.stats.as_ref().and_then(|s| s.capital()).unwrap_or(0);
    let cost = raise_cost(game, &inventory_panel(game, None), number);
    match BaseStat::from_number(number) {
        Some(b) if capital >= cost && capital > 0 => {
            WindowOutput { open: None, close: false, requests: vec![Request::Send(C::BoostStat(b))] }
        }
        _ => WindowOutput::default(),
    }
}

/// The item viewer of a window: the item model shown (with a price text), or nothing, which hides the viewer.
fn viewer_fills(
    rec: &mut Resources,
    set: &mut dyn FnMut(crate::ui::Role, crate::template::Fill),
    shown: Option<(u32, String)>,
) {
    use crate::template::Fill;
    use crate::ui::Role;
    use crate::ui_roles::text;
    let Some((model, price)) = shown else {
        set(Role::Viewer, Fill::Hidden);
        return;
    };
    let item = rec.lang.items.items.get(&model).cloned();
    let name = item.as_ref().map_or_else(|| model.to_string(), |x| x.name.clone());
    set(Role::Value(text::NAME), Fill::Text(name));
    set(Role::Value(text::PRICE), Fill::Text(price));
    if let Some(i) = item {
        set(Role::Value(text::LEVEL), Fill::Text(texts::level(i.level)));
        set(Role::Value(text::KIND), Fill::Text(rec.lang.items.kinds.get(&i.kind).cloned().unwrap_or_default()));
        set(Role::Value(text::DESCRIPTION), Fill::Text(i.description));
    }
    if let Some(p) = crate::windows::item_icon(rec, model, 60.0) {
        set(Role::Picture, Fill::Pieces(vec![p]));
    }
}

/// What goes into the components of a window drawn from the pack.
pub fn window_fills(
    kind: Kind,
    game: &GameState,
    rec: &mut Resources,
    l: &crate::ui::ScreenLayout,
    f: &mut crate::template::Fills,
    window: Option<&Window>,
) {
    let picked = window.and_then(|w| w.picked_item);
    let selected = window.and_then(|w| w.selected);
    use crate::template::Fill;
    use crate::ui::Role;
    use crate::ui_roles::{gauge, text};
    if matches!(kind, Kind::Stats | Kind::Jobs) {
        // the jobs sit in the three job boxes of the window, by their icon (`clips/jobs/<id>`)
        for (i, id) in game.jobs.keys().take(JOB_BOXES).enumerate() {
            if let Some(icon) = crate::windows::job_icon(rec, *id, JOB_ICON_SIDE) {
                f.set(&format!("_ctrJob{i}"), Fill::Pieces(vec![icon]));
            }
        }
    }
    let mut set = |r: Role, x: Fill| {
        for (_, p) in l.paths.iter().filter(|(role, _)| *role == r) {
            f.set(p, x.clone());
        }
    };
    let value = |n: i64| Fill::Text(n.to_string());
    if kind == Kind::Spells {
        use crate::template::Fills;
        use crate::ui_roles::row;
        let points = game.stats.as_ref().and_then(|s| s.spell_points()).unwrap_or(0);
        set(Role::Value(text::SPELL_POINTS), value(points));
        set(Role::Value(text::TITLE), Fill::Text(texts::SPELLS_TITLE.to_owned()));
        let Some(rl) = &l.row else { return };
        let rows: Vec<Fills> = game
            .spells
            .iter()
            .map(|sp| {
                let mut r = Fills::default();
                let mut put = |role: Role, x: Fill| {
                    for (_, p) in rl.paths.iter().filter(|(k, _)| *k == role) {
                        r.set(p, x.clone());
                    }
                };
                let name = rec.lang.spells.get(&sp.id).map_or_else(|| sp.id.to_string(), |x| x.name.clone());
                put(Role::RowText(row::NAME), Fill::Text(name));
                put(Role::RowText(row::LEVEL), Fill::Text(texts::level(sp.level)));
                if let Some(lv) = rec.lang.spells.get(&sp.id).and_then(|x| x.level(sp.level)) {
                    put(Role::RowText(row::COST), Fill::Text(texts::ap_cost(lv.ap_cost)));
                    put(Role::RowText(row::RANGE), Fill::Text(texts::spell_range(lv.range_min, lv.range_max)));
                }
                if sp.level < MAX_SPELL_LEVEL {
                    put(Role::RowText(row::TO_RAISE), Fill::Text(texts::points_to_raise(spell_cost(sp.level))));
                }
                if sp.level >= MAX_SPELL_LEVEL || points < spell_cost(sp.level) {
                    put(Role::RowRaise, Fill::Hidden);
                }
                if let Some(p) = crate::windows::spell_icon(rec, sp.id) {
                    put(Role::RowPicture, Fill::Pieces(vec![p]));
                }
                r
            })
            .collect();
        set(Role::Rows, Fill::Rows(rows));
        return;
    }
    if kind == Kind::Shop {
        use crate::template::ItemRow;
        let name = |rec: &Resources, model: u32| {
            rec.lang.items.items.get(&model).map_or_else(|| model.to_string(), |x| x.name.clone())
        };
        let picked = selected.and_then(|row| shop_row(game, row));
        let offers: Vec<_> = game.shop.iter().flat_map(|s| s.offers.iter()).cloned().collect();
        let goods: Vec<ItemRow> = offers
            .iter()
            .map(|o| ItemRow {
                pieces: crate::windows::item_icon(rec, o.model, 16.0).into_iter().collect(),
                name: name(rec, o.model),
                right: o.price.to_string(),
                selected: picked == Some(ShopRow::Offer(o.model)),
            })
            .collect();
        set(Role::ItemList(0), Fill::ItemRows(goods));
        let bag: Vec<ItemRow> = bag_items(game)
            .into_iter()
            .map(|i| ItemRow {
                pieces: crate::windows::item_icon(rec, i.model, 16.0).into_iter().collect(),
                name: name(rec, i.model),
                right: if i.quantity > 1 { format!("x{}", i.quantity) } else { String::new() },
                selected: picked == Some(ShopRow::Mine(i.id)),
            })
            .collect();
        set(Role::ItemList(1), Fill::ItemRows(bag));
        if let Some(s) = &game.stats {
            set(Role::Value(text::KAMAS), value(s.kamas().unwrap_or_default()));
        }
        if let Some((used, max)) = game.pods {
            let load = if max > 0 { (used as f32 / max as f32).clamp(0.0, 1.0) } else { 0.0 };
            set(Role::Gauge(gauge::LOAD), Fill::Gauge(load));
        }
        // the picked item in the viewer, with the button of what can be done with it
        let shown = match picked {
            Some(ShopRow::Offer(model)) => {
                let price = offers.iter().find(|o| o.model == model).map_or(0, |o| o.price);
                Some((model, texts::shop_price(price)))
            }
            Some(ShopRow::Mine(id)) => game.items.get(&id).map(|i| (i.model, String::new())),
            None => None,
        };
        if !matches!(picked, Some(ShopRow::Offer(_))) {
            set(Role::Buy, Fill::Hidden);
        }
        if !matches!(picked, Some(ShopRow::Mine(_))) {
            set(Role::Sell, Fill::Hidden);
        }
        viewer_fills(rec, &mut set, shown);
        return;
    }
    if kind == Kind::Bank {
        let Some(bank) = &game.bank else { return };
        let side = l.widget(Role::ItemGrid(1)).map_or(30.0, |w| w.w / crate::template::GRID_COLUMNS as f32 - 6.0);
        for which in [0, 1] {
            let cells = grid_cells(rec, game, kind, which, side, picked);
            set(Role::ItemGrid(which), Fill::Cells(cells));
        }
        set(Role::KamasOf(0), value(bank.kamas));
        if let Some(s) = &game.stats {
            set(Role::KamasOf(1), value(s.kamas().unwrap_or_default()));
        }
        if let Some((used, max)) = game.pods {
            let load = if max > 0 { (used as f32 / max as f32).clamp(0.0, 1.0) } else { 0.0 };
            set(Role::Gauge(gauge::LOAD), Fill::Gauge(load));
        }
        let model = picked.and_then(|id| game.items.get(&id).or_else(|| bank.items.get(&id))).map(|i| i.model);
        viewer_fills(rec, &mut set, model.map(|m| (m, String::new())));
        return;
    }
    if kind == Kind::Guild {
        use crate::template::ItemRow;
        let (Some(g), Some(w)) = (&game.guild, window) else { return };
        set(Role::Value(text::NAME), Fill::Text(g.name.clone()));
        set(Role::Value(text::LEVEL), Fill::Text(texts::level(g.level)));
        let (floor, now, ceiling) = g.experience;
        let part =
            if ceiling > floor { ((now - floor) as f32 / (ceiling - floor) as f32).clamp(0.0, 1.0) } else { 0.0 };
        set(Role::Gauge(gauge::EXPERIENCE), Fill::Gauge(part));
        let connected = g.members.iter().filter(|m| m.connected()).count();
        set(Role::Value(text::COUNT), Fill::Text(texts::guild_count(g.members.len(), connected)));
        for t in 0..5 {
            set(Role::Tab(t), if t == w.tab { Fill::Pressed } else { Fill::Released });
        }
        if w.tab != 0 {
            set(Role::ItemList(0), Fill::ItemRows(guild_tab_rows(w.tab, w.selected, game)));
            return;
        }
        let rows: Vec<ItemRow> = g
            .members
            .iter()
            .enumerate()
            .map(|(i, m)| {
                let picked = w.selected == Some(i);
                let right = if picked {
                    (if m.id() == game.me { texts::LEAVE } else { texts::KICK }).to_owned()
                } else {
                    texts::guild_member_state(m.level(), m.rank(), m.connected())
                };
                ItemRow { pieces: Vec::new(), name: m.name().to_owned(), right, selected: picked }
            })
            .collect();
        set(Role::ItemList(0), Fill::ItemRows(rows));
        return;
    }
    if kind == Kind::Friends {
        use crate::template::Fills;
        use crate::ui_roles::{mark, row};
        let Some(w) = window else { return };
        let enemy = w.tab == 1;
        let list = if enemy { &game.enemies } else { &game.friends };
        let lang = |key: &str, own: &str| rec.lang.texts.get(key).cloned().unwrap_or_else(|| own.to_owned());
        let (add, info, empty) = if enemy {
            (
                lang("ADD_AN_ENEMY", texts::ADD_AN_ENEMY),
                lang("FRIENDS_INFO_ENEMIES", texts::ENEMIES),
                lang("EMPTY_ENEMY_LIST", texts::NOBODY),
            )
        } else {
            (
                lang("ADD_A_FRIEND", texts::ADD_A_FRIEND),
                lang("FRIENDS_INFO_FRIENDS", texts::FRIENDS_TITLE),
                lang("EMPTY_FRIEND_LIST", texts::NOBODY),
            )
        };
        set(Role::Value(text::NAME), Fill::Text(add));
        set(Role::Value(text::TITLE), Fill::Text(info));
        set(Role::Value(text::COUNT), Fill::Text(texts::friends_count(list.iter().filter(|e| e.connected()).count())));
        set(Role::Value(text::DESCRIPTION), Fill::Text(if list.is_empty() { empty } else { String::new() }));
        set(Role::Tab(w.tab), Fill::Pressed);
        set(Role::Tab(1 - w.tab.min(1)), Fill::Released);
        set(Role::NameInput, Fill::Text(w.input.clone()));
        if w.input_focus {
            set(Role::NameInput, Fill::Focused);
        }
        let Some(rl) = &l.row else { return };
        let rows: Vec<Fills> = list
            .iter()
            .enumerate()
            .map(|(i, e)| {
                let mut r = Fills::default();
                let mut put = |role: Role, x: Fill| {
                    for (_, p) in rl.paths.iter().filter(|(k, _)| *k == role) {
                        r.set(p, x.clone());
                    }
                };
                let name = match e.character() {
                    Some(c) => format!("{} ({c})", e.nickname),
                    None => e.nickname.clone(),
                };
                put(Role::RowText(row::NAME), Fill::Text(name));
                put(Role::RowText(row::LEVEL), Fill::Text(e.level().map(|n| n.to_string()).unwrap_or_default()));
                if selected == Some(i) {
                    put(Role::RowText(row::NAME), Fill::Selected);
                }
                put(Role::RowMark(mark::OTHER), Fill::Hidden);
                r
            })
            .collect();
        set(Role::Rows, Fill::Rows(rows));
        return;
    }
    if kind == Kind::Quests {
        use crate::template::Fills;
        use crate::ui_roles::{mark, row};
        let Some(rl) = &l.row else { return };
        let picked_quest = window.and_then(|w| w.picked_quest);
        // the picked quest on the left: its name, the step, the description and the objectives
        let journal = quest_journal(game, Some(rec), picked_quest);
        let rows: Vec<Fills> = journal
            .lines()
            .into_iter()
            .map(|line| {
                let mut r = Fills::default();
                let mut put = |role: Role, x: Fill| {
                    for (_, p) in rl.paths.iter().filter(|(k, _)| *k == role) {
                        r.set(p, x.clone());
                    }
                };
                match line {
                    JournalLine::Header(h) => {
                        put(Role::RowText(row::NAME), Fill::Text(h.to_owned()));
                        put(Role::RowMark(mark::CURRENT), Fill::Hidden);
                        put(Role::RowMark(mark::FINISHED), Fill::Hidden);
                    }
                    JournalLine::Quest(q) => {
                        put(Role::RowText(row::NAME), Fill::Text(q.name));
                        if picked_quest == Some(q.id) {
                            put(Role::RowText(row::NAME), Fill::Selected);
                        }
                        put(Role::RowMark(if q.finished { mark::CURRENT } else { mark::FINISHED }), Fill::Hidden);
                    }
                }
                put(Role::RowMark(mark::OTHER), Fill::Hidden);
                r
            })
            .collect();
        set(Role::Rows, Fill::Rows(rows));
        set(Role::Value(text::COUNT), Fill::Text(texts::quests_count(game.quests.len())));
        let Some(d) = journal.detail else {
            set(Role::Viewer, Fill::Hidden);
            return;
        };
        set(Role::Value(text::TITLE), Fill::Text(d.name));
        let mut lines = Vec::new();
        if !d.step_name.is_empty() || !d.description.is_empty() {
            lines.push(d.step_name);
            lines.extend(crate::dialog::wrap(&d.description, QUEST_CHARS));
            lines.push(String::new());
        }
        for o in &d.objectives {
            lines.extend(crate::dialog::wrap(&texts::quest_objective(&o.text, o.done), QUEST_CHARS));
        }
        set(Role::Details, Fill::Lines { lines, selected: None });
        return;
    }
    if kind == Kind::Craft {
        let Some(c) = game.craft.clone() else { return };
        let icon = |w: Option<crate::ui::Widget>| {
            w.map_or(30.0, |w| w.w / crate::template::grid_columns(w.w, w.h) as f32 - 6.0)
        };
        for which in [1, 2] {
            let cells = grid_cells(rec, game, kind, which, icon(l.widget(Role::ItemGrid(which))), picked);
            set(Role::ItemGrid(which), Fill::Cells(cells));
        }
        // the result slot: what the ingredients make (by the lang), or what was just made
        let side = icon(l.widget(Role::ItemGrid(0)));
        let preview = if c.ingredients.is_empty() { None } else { recipe_for(rec, game) };
        let shown = preview.or_else(|| c.made.as_ref().and_then(|m| m.model));
        let result: Vec<crate::template::Cell> = shown
            .map(|m| crate::template::Cell {
                pieces: crate::windows::item_icon(rec, m, side).into_iter().collect(),
                label: String::new(),
                selected: false,
            })
            .into_iter()
            .collect();
        if !result.is_empty() {
            set(Role::EmptyMark, Fill::Hidden);
        }
        set(Role::ItemGrid(0), Fill::Cells(result));
        let skill = rec.lang.skills.get(&c.skill).map(|s| s.name.clone()).unwrap_or_default();
        set(Role::Value(text::TITLE), Fill::Text(texts::craft_heading(&skill, c.ingredients.len(), c.slots)));
        let status = match c.last {
            Some(r) => texts::craft_short(r),
            None => texts::CRAFT_TITLE,
        };
        set(Role::Value(text::RESULT), Fill::Text(status.to_owned()));
        if let Some(s) = &game.stats {
            set(Role::KamasOf(1), value(s.kamas().unwrap_or_default()));
        }
        if let Some((used, max)) = game.pods {
            let load = if max > 0 { (used as f32 / max as f32).clamp(0.0, 1.0) } else { 0.0 };
            set(Role::Gauge(gauge::LOAD), Fill::Gauge(load));
        }
        if c.ingredients.is_empty() {
            set(Role::Ready, Fill::Hidden);
        } else {
            set(Role::Ready, Fill::Text(texts::CRAFT_MAKE.to_owned()));
        }
        let model = picked.and_then(|id| {
            game.items.get(&id).map(|i| i.model).or_else(|| c.made.as_ref().filter(|m| m.item == id)?.model)
        });
        viewer_fills(rec, &mut set, model.map(|m| (m, String::new())));
        return;
    }
    if kind == Kind::Trade {
        let Some(t) = &game.trade else { return };
        let side = l.widget(Role::ItemGrid(1)).map_or(30.0, |w| w.w / crate::template::GRID_COLUMNS as f32 - 6.0);
        for which in [0, 1, 2] {
            let cells = grid_cells(rec, game, kind, which, side, picked);
            set(Role::ItemGrid(which), Fill::Cells(cells));
        }
        set(Role::KamasOf(0), value(t.their_kamas));
        set(Role::KamasOf(2), value(t.my_kamas));
        if let Some(s) = &game.stats {
            set(Role::KamasOf(1), value(s.kamas().unwrap_or_default() - t.my_kamas));
        }
        if let Some((used, max)) = game.pods {
            let load = if max > 0 { (used as f32 / max as f32).clamp(0.0, 1.0) } else { 0.0 };
            set(Role::Gauge(gauge::LOAD), Fill::Gauge(load));
        }
        // the other side's offer is framed when they confirmed it
        if t.ready_theirs {
            set(Role::ItemGrid(0), Fill::Selected);
        }
        set(Role::Ready, Fill::Text(if t.ready_mine { texts::NOT_READY } else { texts::CONFIRM_TRADE }.to_owned()));
        let model = picked.and_then(|id| {
            game.items.get(&id).map(|i| i.model).or_else(|| t.theirs.iter().find(|x| x.item == id)?.model)
        });
        viewer_fills(rec, &mut set, model.map(|m| (m, String::new())));
        return;
    }
    if kind == Kind::Inventory {
        use crate::template::Cell;
        let panel = inventory_panel(game, Some(rec));
        let slot_side = |r: Role| l.widget(r).map_or(30.0, |w| w.w.min(w.h) - 4.0);
        for s in &panel.slots {
            let Some(i) = &s.item else { continue };
            let side = slot_side(Role::Worn(s.position));
            if let Some(piece) = crate::windows::item_icon(rec, i.model, side) {
                set(Role::Worn(s.position), Fill::Pieces(vec![piece]));
            }
        }
        let side = l.widget(Role::Bag).map_or(30.0, |w| w.w / crate::template::GRID_COLUMNS as f32 - 6.0);
        let cells: Vec<Cell> = panel
            .categories
            .iter()
            .flat_map(|c| c.items.iter())
            .map(|i| Cell {
                pieces: crate::windows::item_icon(rec, i.model, side).into_iter().collect(),
                label: if i.quantity > 1 { i.quantity.to_string() } else { String::new() },
                selected: picked == Some(i.id),
            })
            .collect();
        set(Role::Bag, Fill::Cells(cells));
        if game.stats.is_some() {
            set(Role::Value(text::KAMAS), value(panel.kamas));
        }
        // the lower-left panel shows the sheet of the picked item (drawn over it), or asks for a pick
        match picked.and_then(|id| panel.find(id)) {
            Some(_) => set(Role::Value(text::PICKED), Fill::Hidden),
            None => set(Role::Value(text::PICKED), Fill::Text(texts::PICK_AN_ITEM.to_owned())),
        }
        if let Some((used, max)) = panel.pods {
            set(Role::Gauge(gauge::LOAD), Fill::Gauge(panel.load()));
            // the number of the pods, on the weight label (`Ow` from the server)
            set(Role::Value(text::PODS), Fill::Text(format!("{used}/{max}")));
        }
        return;
    }
    // the jobs window is the sheet too, with the job viewer in its left panel
    if !matches!(kind, Kind::Stats | Kind::Jobs) {
        return;
    }
    if let Some(me) = game.own_actor() {
        set(Role::Value(text::NAME), Fill::Text(me.name.clone()));
    }
    set(Role::Value(text::LEVEL), Fill::Text(texts::level(game.level)));
    let Some(s) = &game.stats else { return };
    let (life, life_max) = s.life().unwrap_or_default();
    set(Role::Value(text::LIFE), value(life));
    set(Role::Value(text::LIFE_MAX), value(life_max));
    let panel = inventory_panel(game, Some(rec));
    set(Role::Value(text::AP), value(panel.ap.value().max(0)));
    set(Role::Value(text::MP), value(panel.mp.value().max(0)));
    set(Role::Value(text::INITIATIVE), value(s.initiative().unwrap_or_default()));
    set(Role::Value(text::PROSPECTING), value(s.prospecting().unwrap_or_default()));
    let capital = s.capital().unwrap_or_default();
    set(Role::Value(text::CAPITAL), value(capital));
    for line in &panel.stats {
        // the base, and what equipment and effects add in parentheses
        let number = line.stat.number();
        set(Role::Value(number), Fill::Text(texts::stat_parts("", line.base, line.total - line.base)));
        if capital <= 0 || capital < raise_cost(game, &panel, number) {
            set(Role::Raise(number), Fill::Hidden);
        }
    }
    let ratio = |now: i64, low: i64, high: i64| {
        if high > low {
            ((now - low) as f32 / (high - low) as f32).clamp(0.0, 1.0)
        } else {
            0.0
        }
    };
    if let Some((xp, low, high)) = s.experience() {
        set(Role::Gauge(gauge::EXPERIENCE), Fill::Gauge(ratio(xp, low, high)));
    }
    if let Some((now, max)) = s.energy() {
        set(Role::Gauge(gauge::ENERGY), Fill::Gauge(ratio(now, 0, max)));
    }
}

/// The items of the bag in the order of the grid cells (by item number).
pub fn bag_items(game: &GameState) -> Vec<&CarriedItem> {
    game.items.values().filter(|i| i.position.is_none()).collect()
}

/// A click on a slot of worn items, in the window drawn from the pack: the item there goes back to the bag.
pub fn worn_click(w: &mut Window, game: &GameState, position: u8) -> WindowOutput {
    w.picked_item = None;
    match inventory_panel(game, None).unequip(position) {
        Some(m) => WindowOutput { open: None, close: false, requests: vec![Request::Send(m)] },
        None => WindowOutput::default(),
    }
}

/// A click on cell `cell` of the bag grid: the first click picks the item, the second one on the same item wears it
/// (or uses it, when it is not equipment).
pub fn bag_click(w: &mut Window, game: &GameState, cell: usize) -> WindowOutput {
    let Some(id) = crate::inventory_panel::bag_order(game).get(cell).map(|i| i.id) else {
        w.picked_item = None;
        return WindowOutput::default();
    };
    if w.picked_item != Some(id) {
        w.picked_item = Some(id);
        return WindowOutput::default();
    }
    w.picked_item = None;
    match inventory_panel(game, None).activate(id) {
        Some(m) => WindowOutput { open: None, close: false, requests: vec![Request::Send(m)] },
        None => WindowOutput::default(),
    }
}

/// A row of the shop panel: first what the NPC sells (by item model), then the bag (by item number).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShopRow {
    Offer(u32),
    Mine(u32),
}

pub fn shop_row(game: &GameState, row: usize) -> Option<ShopRow> {
    let offers = game.shop.as_ref().map_or(&[][..], |s| &s.offers[..]);
    match offers.get(row) {
        Some(o) => Some(ShopRow::Offer(o.model)),
        None => bag_items(game).get(row - offers.len()).map(|i| ShopRow::Mine(i.id)),
    }
}

/// A click on a member of the guild drawn from the pack: picks the member; on the right end of the picked row, kicks
/// them (or, on my own row, leaves the guild).
pub fn guild_member_click(w: &mut Window, game: &GameState, row: usize, action: bool) -> WindowOutput {
    if w.tab != 0 {
        return guild_tab_click(w, game, row, action);
    }
    let Some(m) = game.guild.as_ref().and_then(|g| g.members.get(row)) else {
        w.selected = None;
        return WindowOutput::default();
    };
    if action && w.selected == Some(row) {
        let kick = C::GuildKick(m.name().to_owned());
        return WindowOutput { requests: vec![Request::Send(kick)], ..Default::default() };
    }
    w.selected = Some(row);
    WindowOutput::default()
}

/// The boosts the panel lets the guild spend points on, in order: the letter the server knows each one by.
const GUILD_BOOSTS: [char; 4] = ['k', 'o', 'p', 'x'];

/// The rows of a tab of the guild window that is not the members (1 boosts, 2 collectors, 3 paddocks, 4 houses). The
/// picked row shows its action at the right end.
pub fn guild_tab_rows(tab: u8, picked: Option<usize>, game: &GameState) -> Vec<crate::template::ItemRow> {
    let panels = &game.guild_panels;
    let mut rows: Vec<(String, &str)> = Vec::new();
    match tab {
        1 => match &panels.boosts {
            Some(b) => {
                rows.push((texts::guild_boost_points(b.points), ""));
                rows.push((
                    texts::guild_boost_collectors(b.collectors_placed, b.collectors_allowed),
                    texts::GUILD_ACTION_RAISE,
                ));
                rows.push((texts::guild_boost_pods(b.pods), texts::GUILD_ACTION_RAISE));
                rows.push((texts::guild_boost_prospecting(b.prospecting), texts::GUILD_ACTION_RAISE));
                rows.push((texts::guild_boost_wisdom(b.wisdom), texts::GUILD_ACTION_RAISE));
            }
            None => rows.push((texts::GUILD_NO_BOOSTS.to_owned(), "")),
        },
        2 if panels.collectors.is_empty() => rows.push((texts::GUILD_NO_COLLECTORS.to_owned(), "")),
        2 => rows.extend(panels.collectors.iter().map(|c| {
            (
                texts::guild_collector_row(&c.placed_by, &c.map, c.coordinates.0, c.coordinates.1),
                texts::GUILD_ACTION_REMOVE,
            )
        })),
        3 if panels.paddocks.is_empty() => rows.push((texts::GUILD_NO_PADDOCKS.to_owned(), "")),
        3 => rows.extend(
            panels
                .paddocks
                .iter()
                .map(|p| (texts::guild_paddock_row(p.map, p.mounts, p.capacity), texts::GUILD_ACTION_GO)),
        ),
        4 if game.guild_houses.houses.is_empty() => rows.push((texts::GUILD_NO_HOUSES.to_owned(), "")),
        4 => rows.extend(
            game.guild_houses
                .houses
                .iter()
                .map(|h| (texts::guild_house_row(&h.owner, &h.coordinates), texts::GUILD_ACTION_GO)),
        ),
        _ => {}
    }
    rows.into_iter()
        .enumerate()
        .map(|(i, (name, action))| {
            let on = picked == Some(i);
            crate::template::ItemRow {
                pieces: Vec::new(),
                name,
                right: if on { action.to_owned() } else { String::new() },
                selected: on,
            }
        })
        .collect()
}

/// What asking for the content of a tab of the guild window sends (the server answers each with its own list).
pub fn guild_tab_requests(tab: u8) -> Vec<C> {
    let what = match tab {
        0 => 'M',
        1 => 'B',
        2 => 'T',
        3 => 'E',
        4 => 'H',
        _ => return Vec::new(),
    };
    vec![C::GuildInfo(what)]
}

/// A click on a row of a tab of the guild window that is not the members: picks the row; on the right end of the
/// picked row, does its action (spend a boost point, take a collector off, go to a paddock or to a house).
pub fn guild_tab_click(w: &mut Window, game: &GameState, row: usize, action: bool) -> WindowOutput {
    let valid = guild_tab_rows(w.tab, None, game).len();
    if row >= valid {
        w.selected = None;
        return WindowOutput::default();
    }
    let panels = &game.guild_panels;
    let request = if action && w.selected == Some(row) {
        match w.tab {
            1 if row >= 1 && panels.boosts.as_ref().is_some_and(|b| b.points > 0) => {
                GUILD_BOOSTS.get(row - 1).map(|c| C::GuildBoost(*c))
            }
            2 => panels.collectors.get(row).map(|c| C::GuildRemoveCollector(c.id)),
            3 => panels.paddocks.get(row).map(|p| C::GuildPaddockTeleport(p.map)),
            4 => game.guild_houses.houses.get(row).map(|h| C::GuildHouseTeleport(h.house)),
            _ => None,
        }
    } else {
        None
    };
    w.selected = Some(row);
    WindowOutput { requests: request.into_iter().map(Request::Send).collect(), ..Default::default() }
}

/// A click on a row of the friends list drawn from the pack: picks the entry, or, on its remove button, asks to take
/// it off the list of the tab shown.
pub fn friend_list_click(w: &mut Window, game: &mut GameState, row: usize, remove: bool) -> WindowOutput {
    let enemy = w.tab == 1;
    let Some(e) = (if enemy { &game.enemies } else { &game.friends }).get(row) else {
        w.selected = None;
        return WindowOutput::default();
    };
    w.selected = Some(row);
    if !remove {
        return WindowOutput::default();
    }
    let nickname = e.nickname.clone();
    game.removing_friend = Some((enemy, nickname.clone()));
    WindowOutput { requests: vec![Request::Send(C::FriendRemove { enemy, nickname })], ..Default::default() }
}

/// A click on a row of an item list of the shop drawn from the pack: picks what the NPC sells (side 0) or an item of
/// the bag (side 1); a click below the last row picks nothing.
pub fn item_list_click(w: &mut Window, game: &GameState, side: u8, row: usize) -> WindowOutput {
    let offers = game.shop.as_ref().map_or(0, |s| s.offers.len());
    let index = if side == 0 { (row < offers).then_some(row) } else { Some(offers + row) };
    w.selected = index.filter(|i| shop_row(game, *i).is_some());
    WindowOutput::default()
}

/// The items of a grid of a window with sides, in the order they are drawn: (item number, model, quantity shown).
/// Bank: 0 what the bank holds, 1 the bag. Trade: 0 the other side's offer, 1 what is left in my bag, 2 my offer.
pub fn grid_items(game: &GameState, kind: Kind, side: u8) -> Vec<(u32, u32, u32)> {
    match (kind, side) {
        (Kind::Bank, 0) => {
            game.bank.iter().flat_map(|b| b.items.values()).map(|i| (i.id, i.model, i.quantity)).collect()
        }
        (Kind::Bank, 1) => bag_items(game).into_iter().map(|i| (i.id, i.model, i.quantity)).collect(),
        (Kind::Trade, 0) => {
            game.trade.iter().flat_map(|t| &t.theirs).map(|x| (x.item, x.model.unwrap_or(0), x.quantity)).collect()
        }
        (Kind::Trade, 1) => {
            let offered =
                |id: u32| game.trade.iter().flat_map(|t| &t.mine).find(|x| x.item == id).map_or(0, |x| x.quantity);
            bag_items(game)
                .into_iter()
                .map(|i| (i.id, i.model, i.quantity.saturating_sub(offered(i.id))))
                .filter(|(_, _, q)| *q > 0)
                .collect()
        }
        (Kind::Trade, 2) => game
            .trade
            .iter()
            .flat_map(|t| &t.mine)
            .filter_map(|x| Some((x.item, game.items.get(&x.item)?.model, x.quantity)))
            .collect(),
        (Kind::Craft, 0) => {
            game.craft.iter().filter_map(|c| c.made.as_ref()).map(|m| (m.item, m.model.unwrap_or(0), 1)).collect()
        }
        (Kind::Craft, 1) => {
            let put = |id: u32| {
                game.craft.iter().flat_map(|c| &c.ingredients).find(|x| x.item == id).map_or(0, |x| x.quantity)
            };
            bag_items(game)
                .into_iter()
                .map(|i| (i.id, i.model, i.quantity.saturating_sub(put(i.id))))
                .filter(|(_, _, q)| *q > 0)
                .collect()
        }
        (Kind::Craft, 2) => game
            .craft
            .iter()
            .flat_map(|c| &c.ingredients)
            .filter_map(|x| Some((x.item, game.items.get(&x.item)?.model, x.quantity)))
            .collect(),
        _ => Vec::new(),
    }
}

fn grid_cells(
    rec: &mut Resources,
    game: &GameState,
    kind: Kind,
    side: u8,
    icon: f32,
    picked: Option<u32>,
) -> Vec<crate::template::Cell> {
    grid_items(game, kind, side)
        .into_iter()
        .map(|(id, model, quantity)| crate::template::Cell {
            pieces: crate::windows::item_icon(rec, model, icon).into_iter().collect(),
            label: if quantity > 1 { quantity.to_string() } else { String::new() },
            selected: picked == Some(id),
        })
        .collect()
}

/// A click on a cell of an item grid of a window with sides drawn from the pack: the first click picks the item, the
/// next one on it moves one of it (bank: to the other side; trade: from the bag into my offer, or back). The other
/// side's offer can only be looked at.
pub fn item_grid_click(w: &mut Window, game: &GameState, side: u8, cell: usize) -> WindowOutput {
    let Some((id, _, _)) = grid_items(game, w.kind, side).get(cell).copied() else {
        w.picked_item = None;
        return WindowOutput::default();
    };
    let add = match (w.kind, side) {
        (Kind::Bank, 1) | (Kind::Trade, 1) | (Kind::Craft, 1) => Some(true),
        (Kind::Bank, 0) | (Kind::Trade, 2) | (Kind::Craft, 2) => Some(false),
        _ => None,
    };
    let again = w.picked_item == Some(id) && w.picked_side == Some(side);
    if let (true, Some(add)) = (again, add) {
        let m = C::TradeItem { add, item: id, quantity: 1 };
        return WindowOutput { requests: vec![Request::Send(m)], ..Default::default() };
    }
    w.picked_item = Some(id);
    w.picked_side = Some(side);
    WindowOutput::default()
}

/// A click on the kamas of a side. Bank: the bag's deposit a step, the bank's withdraw it. Trade: my kamas put a step
/// more into the offer, the kamas of my offer take it all back.
pub fn kamas_click(game: &GameState, kind: Kind, side: u8) -> WindowOutput {
    let m = match (kind, side) {
        (Kind::Bank, 1) => C::TradeKamas(TRADE_KAMAS_STEP),
        (Kind::Bank, 0) => C::TradeKamas(-TRADE_KAMAS_STEP),
        (Kind::Trade, 1) => C::TradeKamas(game.trade.as_ref().map_or(0, |t| t.my_kamas) + TRADE_KAMAS_STEP),
        (Kind::Trade, 2) => C::TradeKamas(0),
        _ => return WindowOutput::default(),
    };
    WindowOutput { requests: vec![Request::Send(m)], ..Default::default() }
}

/// The buy or sell button of the shop drawn from the pack: one of the picked item.
pub fn shop_button(w: &mut Window, game: &GameState, buy: bool) -> WindowOutput {
    let send = |m: C| WindowOutput { requests: vec![Request::Send(m)], ..Default::default() };
    match (w.selected.and_then(|row| shop_row(game, row)), buy) {
        (Some(ShopRow::Offer(model)), true) => send(C::ShopBuy { model, quantity: 1 }),
        (Some(ShopRow::Mine(item)), false) => send(C::ShopSell { item, quantity: 1 }),
        _ => WindowOutput::default(),
    }
}

/// Characters per line of a quest description in the reserve panel.
pub const QUEST_CHARS: usize = 50;

pub use crate::quest_journal::{objective_text as journal_objective_text, OBJECTIVE_TALK};

/// Text of an objective (see [`crate::quest_journal::objective_text`]).
pub fn objective_text(rec: &Resources, id: u32) -> String {
    journal_objective_text(&rec.lang.quests, &rec.lang.npcs, id)
}

/// Kamas each click on "more kamas" adds to the offer (the reserve panel has no number field).
pub const TRADE_KAMAS_STEP: i64 = 10;

/// A row of the trade panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TradeRow {
    /// The other player asked: accept or refuse.
    Asked,
    /// I asked: waiting for the answer.
    Waiting,
    MyKamas(i64),
    /// An item of my bag and how many of it are in the trade.
    Mine {
        item: u32,
        offered: u32,
    },
    TheirKamas(i64),
    Theirs {
        model: u32,
        quantity: u32,
    },
    Ready {
        mine: bool,
        theirs: bool,
    },
}

/// The rows of the trade panel: the request, or my offer (kamas, then every item of the bag), their offer, and the
/// line of who is ready.
pub fn trade_rows(game: &GameState) -> Vec<TradeRow> {
    let Some(t) = &game.trade else { return Vec::new() };
    if !t.open {
        return vec![if t.asked_by_me { TradeRow::Waiting } else { TradeRow::Asked }];
    }
    let mut v = vec![TradeRow::MyKamas(t.my_kamas)];
    v.extend(bag_items(game).into_iter().map(|i| TradeRow::Mine {
        item: i.id,
        offered: t.mine.iter().find(|x| x.item == i.id).map_or(0, |x| x.quantity),
    }));
    v.push(TradeRow::TheirKamas(t.their_kamas));
    v.extend(t.theirs.iter().map(|x| TradeRow::Theirs { model: x.model.unwrap_or_default(), quantity: x.quantity }));
    v.push(TradeRow::Ready { mine: t.ready_mine, theirs: t.ready_theirs });
    v
}

/// A row of the workbench panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CraftRow {
    /// The skill in use and how many ingredients are in.
    Heading,
    /// An item put as an ingredient (it can be taken back).
    Ingredient(u32),
    /// What the ingredients make, as far as the lang knows.
    Recipe,
    /// The row that asks the server to make it.
    Make,
    /// How the last attempt went.
    Result(retro_protocol::inventory::CraftResult),
    /// The line that separates the workbench from the bag.
    Header,
    /// An item of my bag (it can be put).
    Mine(u32),
}

/// The rows of the workbench panel: the skill, what was put, the recipe, the button, the last result, then the bag.
pub fn craft_rows(game: &GameState) -> Vec<CraftRow> {
    let Some(c) = &game.craft else { return Vec::new() };
    let mut v = vec![CraftRow::Heading];
    v.extend(c.ingredients.iter().map(|i| CraftRow::Ingredient(i.item)));
    v.push(CraftRow::Recipe);
    if !c.ingredients.is_empty() {
        v.push(CraftRow::Make);
    }
    if let Some(r) = c.last {
        v.push(CraftRow::Result(r));
    }
    v.push(CraftRow::Header);
    v.extend(bag_items(game).into_iter().map(|i| CraftRow::Mine(i.id)));
    v
}

/// The item model the ingredients on the workbench make: a recipe of the skill in use with exactly these models and
/// quantities.
pub fn recipe_for(rec: &Resources, game: &GameState) -> Option<u32> {
    let c = game.craft.as_ref()?;
    let mut put: Vec<(u32, u32)> =
        c.ingredients.iter().filter_map(|i| Some((game.items.get(&i.item)?.model, i.quantity))).collect();
    put.sort_unstable();
    if put.is_empty() || put.len() != c.ingredients.len() {
        return None;
    }
    rec.lang.skills.get(&c.skill)?.craftable.iter().copied().find(|m| {
        rec.lang.recipes.get(m).is_some_and(|r| {
            let mut r = r.clone();
            r.sort_unstable();
            r == put
        })
    })
}

/// A row of the bank panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BankRow {
    /// The kamas the bank holds.
    Kamas(i64),
    /// An item of my bag (it can be stored).
    Mine(u32),
    /// The line that separates the bag from the bank.
    Header,
    /// An item the bank holds (it can be taken out).
    Stored(u32),
}

/// The rows of the bank panel: the kamas of the bank, the bag, then what the bank holds.
pub fn bank_rows(game: &GameState) -> Vec<BankRow> {
    let Some(b) = &game.bank else { return Vec::new() };
    let mut v = vec![BankRow::Kamas(b.kamas)];
    v.extend(bag_items(game).into_iter().map(|i| BankRow::Mine(i.id)));
    v.push(BankRow::Header);
    v.extend(b.items.keys().map(|id| BankRow::Stored(*id)));
    v
}

/// A row of the friends panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FriendRow {
    /// "Friends" or "Enemies".
    Heading(bool),
    Entry {
        enemy: bool,
        index: usize,
    },
    /// The list above is empty.
    Nobody,
}

/// The rows of the friends panel: the friends, then the enemies, each list under its heading.
pub fn friend_rows(game: &GameState) -> Vec<FriendRow> {
    let mut v = Vec::new();
    for (enemy, list) in [(false, &game.friends), (true, &game.enemies)] {
        v.push(FriendRow::Heading(enemy));
        if list.is_empty() {
            v.push(FriendRow::Nobody);
        }
        v.extend((0..list.len()).map(|index| FriendRow::Entry { enemy, index }));
    }
    v
}

/// A row of the group panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartyRow {
    /// Someone invited me: accept or refuse.
    Invited,
    /// I invited someone: waiting (it can be cancelled).
    Waiting,
    Member(i64),
    Leave,
    /// Neither a group nor an invitation.
    Nothing,
}

/// The rows of the group panel: the open invitation, or the members and the line to leave.
pub fn party_rows(game: &GameState) -> Vec<PartyRow> {
    if let Some((from, _)) = &game.party_invite {
        let mine = game.own_actor().is_some_and(|a| a.name == *from);
        return vec![if mine { PartyRow::Waiting } else { PartyRow::Invited }];
    }
    match &game.party {
        Some(p) => p.members.keys().map(|id| PartyRow::Member(*id)).chain([PartyRow::Leave]).collect(),
        None => vec![PartyRow::Nothing],
    }
}

/// The emotes the panel lists: the ones the server said the character knows; before it says, every emote of the lang.
pub fn listed_emotes(game: &GameState) -> Vec<u32> {
    if game.emotes.is_empty() {
        game.all_emotes.clone()
    } else {
        game.emotes.clone()
    }
}

/// The label of an emote: its name in the lang. An emote the lang does not name (emote 32 is in no language file)
/// gets an empty label, so the row stays without a "[texto n]".
pub fn emote_name(names: &std::collections::BTreeMap<u32, String>, emote: u32) -> String {
    names.get(&emote).cloned().unwrap_or_default()
}

/// How many positions around the current map the world-map panel draws, each way.
pub const WORLD_MAP_RADIUS: i32 = 4;

/// A row of the guild panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuildRow {
    /// Someone invites me to a guild: accept or refuse.
    Invited,
    /// The guild: name, level, experience.
    Heading,
    Member(usize),
    /// Neither a guild nor an invitation.
    Nothing,
}

/// The rows of the guild panel: the open invitation, or the guild and its members.
pub fn guild_rows(game: &GameState) -> Vec<GuildRow> {
    if game.guild_invite.is_some() {
        return vec![GuildRow::Invited];
    }
    match &game.guild {
        Some(g) => [GuildRow::Heading].into_iter().chain((0..g.members.len()).map(GuildRow::Member)).collect(),
        None => vec![GuildRow::Nothing],
    }
}

/// Job boxes of the stats window (`_ctrJob0` to `_ctrJob2`) and the side of a job icon in one.
const JOB_BOXES: usize = 3;
const JOB_ICON_SIDE: f32 = 32.0;

/// Where the job viewer sits in the stats window: the left panel (`Rectangle#11` of `UI_StatsJob`).
pub const JOB_PANEL: (f32, f32) = (70.0, 28.0);
/// Side of the job icon in the job viewer (`_ldrIcon`).
const JOB_VIEWER_ICON: f32 = 40.0;
/// Parts of `JobViewer`: the name and level of the title row, the experience label, the skills heading and list, the
/// tool heading, and the parts of the other tabs and of the tool, which stay hidden.
const JOB_VIEWER_NAME: &str = "@13";
const JOB_VIEWER_LEVEL: &str = "@12";
const JOB_VIEWER_XP: &str = "@14";
const JOB_VIEWER_SKILLS_TITLE: &str = "@16";
const JOB_VIEWER_SKILLS: &str = "@17";
const JOB_VIEWER_TOOL_TITLE: &str = "@18";
const JOB_VIEWER_NO_TOOL: &str = "@20";
const JOB_VIEWER_HIDDEN: [&str; 2] = ["@26", "@50"];

/// Draws the job viewer (`JobViewer`) of job number `pick` (the first when none) at `origin`: icon, name, level,
/// experience, and the skills of the job.
pub fn draw_job_viewer(
    c: &mut crate::scene::Scene,
    rec: &mut Resources,
    game: &GameState,
    origin: (f32, f32),
    w: &Window,
    depth: i64,
) -> Vec<Vec<(u32, u32)>> {
    use crate::template::{Fill, Fills};
    let pick = w.selected;
    let Some((id, job)) = game.jobs.iter().nth(pick.unwrap_or(0)).or_else(|| game.jobs.iter().next()) else {
        return Vec::new();
    };
    let mut f = Fills::default();
    let name = rec.lang.jobs.get(id).cloned().unwrap_or_else(|| texts::unknown_text(*id));
    f.set(JOB_VIEWER_NAME, Fill::Text(name));
    f.set(JOB_VIEWER_LEVEL, Fill::Text(texts::level(job.level)));
    f.set(JOB_VIEWER_XP, Fill::Text(texts::EXPERIENCE.to_owned()));
    let (floor, now, ceiling) = job.experience;
    let part = if ceiling > floor { (now - floor) as f32 / (ceiling - floor) as f32 } else { 1.0 };
    f.set("_pbXP", Fill::Gauge(part.clamp(0.0, 1.0)));
    f.set(JOB_VIEWER_SKILLS_TITLE, Fill::Text(texts::JOB_SKILLS.to_owned()));
    f.set(JOB_VIEWER_TOOL_TITLE, Fill::Text(texts::JOB_TOOL.to_owned()));
    let lines = job
        .skills
        .iter()
        .map(|s| {
            let skill = rec.lang.skills.get(&s.skill).map_or_else(|| texts::unknown_text(s.skill), |x| x.name.clone());
            let row = if s.crafts() {
                texts::craft_skill(&skill, s.params[0], s.params[3])
            } else {
                texts::gather_skill(&skill, s.params[0], s.params[1], s.params[3])
            };
            row.trim_start().to_owned()
        })
        .collect();
    f.set(JOB_VIEWER_SKILLS, Fill::Lines { lines, selected: None });
    f.set(JOB_VIEWER_NO_TOOL, Fill::Text(texts::JOB_NO_TOOL.to_owned()));
    for p in JOB_VIEWER_HIDDEN {
        f.set(p, Fill::Hidden);
    }
    // the three tabs, the chosen one pressed; another tab than the skills hides them and the tool
    let tab = w.tab.min(2);
    for (n, (path, label)) in [
        ("_btnTabCharacteristics", texts::JOB_TAB_SKILLS),
        ("_btnTabCrafts", texts::JOB_TAB_RECIPES),
        ("_btnTabOptions", texts::JOB_TAB_OPTIONS),
    ]
    .into_iter()
    .enumerate()
    {
        f.set(path, Fill::Text(label.to_owned()));
        // as in the game, the open tab is the light one and the others are dark (their pressed drawing)
        f.set(path, if n == usize::from(tab) { Fill::Released } else { Fill::Pressed });
    }
    if tab != 0 {
        for p in [JOB_VIEWER_SKILLS_TITLE, JOB_VIEWER_SKILLS, JOB_VIEWER_TOOL_TITLE, JOB_VIEWER_NO_TOOL] {
            f.set(p, Fill::Hidden);
        }
    }
    if let Some(icon) = crate::windows::job_icon(rec, *id, JOB_VIEWER_ICON) {
        f.set("_ldrIcon", Fill::Pieces(vec![icon]));
    }
    crate::template::draw(c, rec, "JobViewer", origin, &f, depth);
    let area = (origin.0 + JOB_TAB_AREA.0, origin.1 + JOB_TAB_AREA.1);
    match tab {
        1 => {
            let panel = crate::craft_panel::CraftPanel::for_job(game, &rec.lang, *id);
            draw_recipe_panel(c, rec, &panel, area, w.recipe_filter, depth + 1)
        }
        2 => {
            draw_job_options(c, rec, game, area, *id, job_draft(w, game), depth + 1);
            Vec::new()
        }
        _ => Vec::new(),
    }
}

/// Where the content of a tab other than the skills sits in the job viewer (the frame `@50` of `JobViewer`).
const JOB_TAB_AREA: (f32, f32) = (3.0, 80.0);
/// The tab buttons of the job viewer: where the first starts, the step between them and their height.
const JOB_TABS_AT: (f32, f32) = (4.0, 58.0);
const JOB_TAB_STEP: f32 = 100.0;
const JOB_TAB_HEIGHT: f32 = 22.0;
/// Options of a job (`JO`): the work is paid; free when it fails; the customer brings no resources.
pub const JOB_OPTION_NOT_FREE: u32 = 1;
pub const JOB_OPTION_FREE_IF_FAILED: u32 = 2;
pub const JOB_OPTION_RESOURCES_NEEDED: u32 = 4;
/// Least and most ingredients a public job can ask for.
const JOB_SLOTS: (u32, u32) = (2, 8);
/// Parts of `JobOptionsViewer`: the check boxes (top left corner), the slider and the two buttons (x, y, w, h).
const OPTION_BOXES: [(u32, (f32, f32)); 3] = [
    (JOB_OPTION_NOT_FREE, (7.0, 36.0)),
    (JOB_OPTION_FREE_IF_FAILED, (17.0, 56.0)),
    (JOB_OPTION_RESOURCES_NEEDED, (7.0, 76.0)),
];
const OPTION_BOX_SIDE: f32 = 16.0;
const OPTION_SLIDER: (f32, f32, f32, f32) = (191.75, 96.5, 60.0, 16.5);
const OPTION_VALIDATE: (f32, f32, f32, f32) = (103.0, 132.0, 110.0, 22.0);
const OPTION_PUBLIC: (f32, f32, f32, f32) = (103.0, 292.0, 110.0, 22.0);

fn inside((x0, y0, w, h): (f32, f32, f32, f32), x: f32, y: f32) -> bool {
    x >= x0 && x < x0 + w && y >= y0 && y < y0 + h
}

/// The options being set for the job picked in the viewer: the draft, else what the server said (`JO`), else none.
fn job_draft(w: &Window, game: &GameState) -> (u32, u32) {
    let position = w.selected.unwrap_or(0) as u32;
    w.job_draft.or_else(|| game.job_options.get(&position).copied()).unwrap_or((0, JOB_SLOTS.0))
}

/// Draws the options tab (`JobOptionsViewer`) of job `job` at `origin` with the options `(bits, least ingredients)`.
fn draw_job_options(
    c: &mut crate::scene::Scene,
    rec: &mut Resources,
    game: &GameState,
    origin: (f32, f32),
    job: u32,
    (bits, slots): (u32, u32),
    depth: i64,
) {
    use crate::template::{Fill, Fills};
    let mut f = Fills::default();
    let check = |on: bool| if on { Fill::Pressed } else { Fill::Released };
    f.set("_lblReferencingOptions", Fill::Text(texts::JOB_OPTIONS_TITLE.to_owned()));
    f.set("@14", Fill::Text(texts::JOB_NOT_FREE.to_owned()));
    f.set("@12", Fill::Text(texts::JOB_FREE_IF_FAILED.to_owned()));
    f.set("@19", Fill::Text(texts::JOB_RESOURCES_NEEDED.to_owned()));
    f.set("@16", Fill::Text(texts::JOB_MIN_INGREDIENTS.to_owned()));
    f.set("@17", Fill::Text(slots.to_string()));
    f.set("_btnNotFree", check(bits & JOB_OPTION_NOT_FREE != 0));
    // "free when it fails" only means something for paid work
    if bits & JOB_OPTION_NOT_FREE != 0 {
        f.set("_btnFreeIfFailed", check(bits & JOB_OPTION_FREE_IF_FAILED != 0));
    } else {
        f.set("_btnFreeIfFailed", Fill::Hidden);
        f.set("@12", Fill::Hidden);
    }
    f.set("_btnRessourcesNeeded", check(bits & JOB_OPTION_RESOURCES_NEEDED != 0));
    let part = (slots.clamp(JOB_SLOTS.0, JOB_SLOTS.1) - JOB_SLOTS.0) as f32 / (JOB_SLOTS.1 - JOB_SLOTS.0) as f32;
    f.set("_vsCraftComplexity", Fill::Gauge(part));
    f.set("_btnValidate", Fill::Text(texts::VALIDATE.to_owned()));
    let public = game.public_craftsman.get(&job).copied().unwrap_or(false);
    f.set("@22", Fill::Text(if public { texts::JOB_PUBLIC_ON } else { texts::JOB_PUBLIC_OFF }.to_owned()));
    f.set("@21", Fill::Text(texts::JOB_PUBLIC_HELP.to_owned()));
    f.set("_btnEnabled", Fill::Text(if public { texts::DISABLE } else { texts::ENABLE }.to_owned()));
    // the mark beside the heading: the green tick when public, the red cross when not
    f.set(if public { "@25" } else { "@27" }, Fill::Hidden);
    crate::template::draw(c, rec, "JobOptionsViewer", origin, &f, depth);
}

/// A click on the job viewer of the sheet: a tab, then in the recipes tab the filter boxes, and in the options tab
/// the boxes, the slider, "Validar" (sends `JO`) and the public mode (sends `EW`). `None` when the click is elsewhere.
pub fn job_viewer_click(w: &mut Window, game: &GameState, x: f32, y: f32) -> Option<WindowOutput> {
    let (px, py) = (x - JOB_PANEL.0, y - JOB_PANEL.1);
    if py >= JOB_TABS_AT.1 && py < JOB_TABS_AT.1 + JOB_TAB_HEIGHT && px >= JOB_TABS_AT.0 {
        let n = ((px - JOB_TABS_AT.0) / JOB_TAB_STEP).floor();
        if n < 3.0 {
            w.tab = n as u8;
            return Some(WindowOutput::default());
        }
    }
    let (ax, ay) = (px - JOB_TAB_AREA.0, py - JOB_TAB_AREA.1);
    match w.tab {
        1 => {
            let n = ((ax - RECIPE_FILTER_AT.0) / RECIPE_FILTER_STEP).floor();
            let on_filter = ay >= RECIPE_FILTER_AT.1 && ay < RECIPE_FILTER_AT.1 + RECIPE_FILTER_SIDE;
            (on_filter && n >= 0.0 && (n as usize) < RECIPE_KINDS).then(|| {
                w.recipe_filter ^= 1 << n as u8;
                WindowOutput::default()
            })
        }
        2 => {
            let (bits, slots) = job_draft(w, game);
            for (bit, (bx, by)) in OPTION_BOXES {
                if inside((bx, by, OPTION_BOX_SIDE, OPTION_BOX_SIDE), ax, ay)
                    && (bit != JOB_OPTION_FREE_IF_FAILED || bits & JOB_OPTION_NOT_FREE != 0)
                {
                    let mut bits = bits ^ bit;
                    if bits & JOB_OPTION_NOT_FREE == 0 {
                        bits &= !JOB_OPTION_FREE_IF_FAILED;
                    }
                    w.job_draft = Some((bits, slots));
                    return Some(WindowOutput::default());
                }
            }
            if inside(OPTION_SLIDER, ax, ay) {
                let part = ((ax - OPTION_SLIDER.0) / OPTION_SLIDER.2).clamp(0.0, 1.0);
                let slots = JOB_SLOTS.0 + (part * (JOB_SLOTS.1 - JOB_SLOTS.0) as f32).round() as u32;
                w.job_draft = Some((bits, slots));
                return Some(WindowOutput::default());
            }
            let position = w.selected.unwrap_or(0) as u32;
            if inside(OPTION_VALIDATE, ax, ay) {
                w.job_draft = None;
                let requests = vec![Request::Send(C::JobOptions { position, options: bits, slots })];
                return Some(WindowOutput { requests, ..Default::default() });
            }
            if inside(OPTION_PUBLIC, ax, ay) {
                let job = game.jobs.keys().nth(position as usize).copied().unwrap_or(0);
                let on = game.public_craftsman.get(&job).copied().unwrap_or(false);
                return Some(WindowOutput { requests: vec![Request::Send(C::PublicMode(!on))], ..Default::default() });
            }
            None
        }
        _ => None,
    }
}

/// Where the recipe list sits in the workbench window: the list box of its left panel (`Rectangle#0` of `UI_Craft`).
pub const RECIPE_PANEL: (f32, f32) = (19.0, 67.0);
/// Parts of `CraftViewer` (the heading and its filter label) and of its row `CraftViewerCraftItem` (name, summary).
const RECIPES_TITLE: &str = "@7";
const RECIPES_FILTER: &str = "@16";
const RECIPES_LIST: &str = "@5";
const RECIPES_EMPTY: &str = "@6";
const RECIPE_NAME: &str = "@5";
const RECIPE_SUMMARY: &str = "@21";
/// Kinds of ingredient a recipe may ask for (the filter boxes and the ingredient boxes of a row).
const RECIPE_KINDS: usize = 8;
/// Places in `CraftViewer` (from its template): the first filter box, the step between the boxes, the side of a box,
/// the top of the list and the height of a row.
const RECIPE_FILTER_AT: (f32, f32) = (186.0, 5.0);
const RECIPE_FILTER_STEP: f32 = 16.14;
const RECIPE_FILTER_SIDE: f32 = 14.0;
const RECIPE_LIST_TOP: f32 = 22.2;
const RECIPE_ROW: f32 = 60.0;
const RECIPE_LIST_HEIGHT: f32 = 300.0;
const RECIPE_PANEL_WIDTH: f32 = 316.0;
/// How far the recipe name is lowered in its row.
const RECIPE_NAME_DROP: f32 = 3.0;

/// Draws the recipes of the skill of the open workbench (`CraftViewer`) at `origin`: each recipe with its item, its
/// name and its ingredients, all the filter boxes on, as the game shows them on the left of the workbench.
pub fn draw_recipes(
    c: &mut crate::scene::Scene,
    rec: &mut Resources,
    game: &GameState,
    origin: (f32, f32),
    filter: u8,
    depth: i64,
) -> Vec<Vec<(u32, u32)>> {
    let Some(panel) = crate::craft_panel::CraftPanel::build(game, &rec.lang) else { return Vec::new() };
    draw_recipe_panel(c, rec, &panel, origin, filter, depth)
}

/// Draws the recipe list `CraftViewer` of `panel` at `origin`, with its filter; returns the ingredients of each row.
fn draw_recipe_panel(
    c: &mut crate::scene::Scene,
    rec: &mut Resources,
    panel: &crate::craft_panel::CraftPanel,
    origin: (f32, f32),
    filter: u8,
    depth: i64,
) -> Vec<Vec<(u32, u32)>> {
    use crate::template::{Fill, Fills};
    let mut f = Fills::default();
    f.set(RECIPES_TITLE, Fill::Text(texts::RECIPES.to_owned()));
    f.set(RECIPES_FILTER, Fill::Text(texts::RECIPES_FILTER.to_owned()));
    for n in 0..RECIPE_KINDS {
        f.set(&format!("_btnSlot{n}"), if filter & (1 << n) != 0 { Fill::Pressed } else { Fill::Released });
    }
    let shown = shown_recipes(panel, filter);
    if shown.is_empty() {
        f.set(RECIPES_EMPTY, Fill::Text(texts::NO_RECIPES.to_owned()));
    } else {
        f.set(RECIPES_EMPTY, Fill::Hidden);
    }
    let rows = shown
        .iter()
        .map(|r| {
            let mut row = Fills::default();
            row.set(RECIPE_NAME, Fill::Text(r.name.clone()));
            // the name sits 2 px above its row: name and summary go a little lower so the list box does not cut the first
            row.set(RECIPE_NAME, Fill::Shift(0.0, RECIPE_NAME_DROP));
            row.set(RECIPE_SUMMARY, Fill::Text(texts::recipe_card(r.ingredients.len())));
            row.set(RECIPE_SUMMARY, Fill::Shift(0.0, RECIPE_NAME_DROP));
            let icon = |rec: &mut Resources, model: u32, side: f32| {
                crate::windows::item_icon(rec, model, side).into_iter().collect::<Vec<_>>()
            };
            row.set("_ctrItemIcon", Fill::Pieces(icon(rec, r.item, 18.0)));
            for n in 0..RECIPE_KINDS {
                match r.ingredients.get(n) {
                    Some(i) => {
                        row.set(&format!("_ctr{n}"), Fill::Pieces(icon(rec, i.model, 20.0)));
                    }
                    None => {
                        row.set(&format!("_ctr{n}"), Fill::Hidden);
                        if n > 0 {
                            row.set(&format!("_lblPlus{n}"), Fill::Hidden);
                        }
                    }
                }
            }
            row
        })
        .collect();
    f.set(RECIPES_LIST, Fill::Rows(rows));
    crate::template::draw(c, rec, "CraftViewer", origin, &f, depth);
    shown.iter().map(|r| r.ingredients.iter().map(|i| (i.model, i.needed)).collect()).collect()
}

/// The recipes of the open workbench that the filter lets through (a recipe of `n` ingredients needs bit `n - 1`).
fn shown_recipes(panel: &crate::craft_panel::CraftPanel, filter: u8) -> Vec<&crate::craft_panel::RecipeRow> {
    panel
        .recipes
        .iter()
        .filter(|r| r.ingredients.len().checked_sub(1).is_some_and(|n| n < RECIPE_KINDS && filter & (1 << n) != 0))
        .collect()
}

/// A click on the recipe panel of the workbench: a filter box turns its number of ingredients on or off; a recipe puts
/// its ingredients from the bag on the workbench (those the bag has enough of). `None` when the click is elsewhere.
pub fn recipe_panel_click(w: &mut Window, game: &GameState, x: f32, y: f32) -> Option<WindowOutput> {
    let (px, py) = (x - RECIPE_PANEL.0, y - RECIPE_PANEL.1);
    if py >= RECIPE_FILTER_AT.1 && py < RECIPE_FILTER_AT.1 + RECIPE_FILTER_SIDE {
        let n = ((px - RECIPE_FILTER_AT.0) / RECIPE_FILTER_STEP).floor();
        if n >= 0.0 && (n as usize) < RECIPE_KINDS {
            w.recipe_filter ^= 1 << n as u8;
            return Some(WindowOutput::default());
        }
        return None;
    }
    if !(0.0..RECIPE_PANEL_WIDTH).contains(&px)
        || !(RECIPE_LIST_TOP..RECIPE_LIST_TOP + RECIPE_LIST_HEIGHT).contains(&py)
    {
        return None;
    }
    let row = ((py - RECIPE_LIST_TOP) / RECIPE_ROW).floor() as usize;
    let ingredients = w.recipe_rows.borrow().get(row).cloned()?;
    let requests = ingredients
        .iter()
        .filter_map(|&(model, needed)| {
            let item = game
                .items
                .iter()
                .find(|(_, it)| it.position.is_none() && it.model == model && it.quantity >= needed)
                .map(|(id, _)| *id)?;
            Some(Request::Send(C::TradeItem { add: true, item, quantity: needed }))
        })
        .collect();
    Some(WindowOutput { requests, ..Default::default() })
}
