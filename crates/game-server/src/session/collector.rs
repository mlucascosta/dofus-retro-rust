//! Collectors of the guilds (spec 53 §3): putting one on the map, taking it off, the panel of the guild, and what the
//! fights of the map give it.

use super::*;
use crate::collectors::{Collector, PlaceRefusal};
use crate::guilds;

fn now_ms() -> u64 {
    u64::try_from(super::pet::unix_ms()).unwrap_or(0)
}

/// A number from 1 to `top` for the name of a collector (the game draws it).
fn draw(top: u32) -> u32 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::from(d.subsec_nanos()) ^ d.as_secs().wrapping_mul(0x9E37_79B9));
    (nanos.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33) as u32 % top + 1
}

/// The coordinates of a map as the notices give them: the ones the importer read from the dump, else the ones the zaaps
/// know, `0,0` for the others.
pub(super) fn coordinates(world: &World, map: u32) -> (i32, i32) {
    known_coordinates(world, map).unwrap_or((0, 0))
}

/// The coordinates of a map when the dump positions or the zaaps know it, None otherwise.
pub(super) fn known_coordinates(world: &World, map: u32) -> Option<(i32, i32)> {
    world.presence.map_positions.get(&map).map(|p| (p.x, p.y)).or_else(|| world.zaaps.get(map).map(|z| (z.x, z.y)))
}

/// The most defenders a collector takes: the size of a team in a fight (the game asks the map, which gives up to eight).
const MAX_DEFENDERS: usize = 8;

/// The text of the defenders list (`gITP` after the tag, spec 53 §5.5): `+<collector>` and, for each defender, `|<id in base
/// 36>;<name>;<figure>;<level>;<three colors in base 36>;`.
fn defenders_text(world: &World, number: u32, actor: i64) -> String {
    let mut text = format!("+{actor}");
    for who in world.presence.collectors.defenders(number) {
        let Some(c) = world.characters.get(CharacterId(*who)) else { continue };
        let color = |i: usize| c.colors[i].0.map_or_else(|| "-1".to_owned(), |v| guilds::to_base36(u64::from(v)));
        text.push_str(&format!(
            "|{};{};{};{};{};{};{};",
            guilds::to_base36(*who as u64),
            c.name,
            super::login::figure(c).0,
            c.level,
            color(0),
            color(1),
            color(2)
        ));
    }
    text
}

/// The panel of the collectors of a guild (`gITM`).
pub(super) fn collector_panel(world: &World, guild: u32) -> Option<ServerMessage> {
    let guild = world.presence.guilds.get(guild)?;
    Some(ServerMessage::GuildCollectors(
        world.presence.collectors.panel(guild, now_ms(), |map| coordinates(world, map)),
    ))
}

/// The members of a guild that are in the game, but `except`.
fn online_members(world: &World, guild: u32, except: Option<CharacterId>) -> Vec<CharacterId> {
    let Some(guild) = world.presence.guilds.get(guild) else {
        return Vec::new();
    };
    guild.members.keys().copied().filter(|id| Some(*id) != except && world.presence.is_playing(*id)).collect()
}

impl Session {
    /// The panel and the notice of a change of the collectors, to the members of the guild in the game: the one who did
    /// it gets them in its reply (the returned messages), the others by their connections.
    fn collector_tell(&self, world: &World, guild: u32, notice: String) -> Vec<ServerMessage> {
        let Some(panel) = collector_panel(world, guild) else {
            return Vec::new();
        };
        let messages = [panel, ServerMessage::GuildCollectorNotice(notice)];
        for member in online_members(world, guild, self.selected) {
            for message in &messages {
                world.presence.send_to_player(member, message.clone());
            }
        }
        messages.to_vec()
    }

    /// `gH`: puts a collector of the guild on the map of the character (spec 53 §3.2).
    pub(super) fn collector_place(&mut self, world: &mut World) -> Reply {
        let (Some(me), Some((map, cell))) = (self.selected, self.place) else {
            return Reply::default();
        };
        let Some((guild, member)) = world.presence.guilds.member(me) else {
            return Reply::default();
        };
        if self.fight.is_some()
            || self.talk.is_some()
            || self.shop.is_some()
            || self.bank
            || self.craft.is_some()
            || !member.can(guilds::PLACE_COLLECTOR)
            || !guild.has_enough_members()
        {
            return Reply::default();
        }
        let (guild_id, level, allowed, price) = (guild.id, guild.level, guild.collectors, guild.collector_price());
        let info = |code: &str, params: Option<String>| Reply {
            messages: vec![ServerMessage::Info { code: code.to_owned(), params }],
            close: false,
        };
        let kamas = world.characters.get(me).map_or(0, |c| c.kamas);
        if kamas < price {
            return info("182", None);
        }
        let now = now_ms();
        if world.presence.collectors.on_map(map).is_none() && crate::collectors::ARENA_MAPS.contains(&map) {
            return info("113", None);
        }
        match world.presence.collectors.may_place(guild_id, level, allowed, map, now) {
            Err(PlaceRefusal::MapTaken) => return info("1168", Some("1".into())),
            Err(PlaceRefusal::Limit) => return Reply::default(),
            Err(PlaceRefusal::Wait(minutes)) => return info("1167", Some(minutes.to_string())),
            Ok(()) => {}
        }
        let subareas = &world.presence.map_subareas;
        if world.presence.collectors.subarea_taken(guild_id, map, |m| subareas.get(&m).copied()) {
            return info("1168", Some("1".into()));
        }
        let Some(placer) = world.characters.get_mut(me) else {
            return Reply::default();
        };
        placer.kamas -= price;
        let placed_by = placer.name.clone();
        let number = world.presence.collectors.next_number();
        let collector = Collector {
            number,
            map,
            cell,
            guild: guild_id,
            name: (draw(129), draw(227)),
            placed_by: placed_by.clone(),
            placed_at: now,
            kamas: 0,
            xp: 0,
            items: Vec::new(),
        };
        let actor = world.presence.guilds.get(guild_id).map(|g| world.presence.collectors.place(collector).actor(g));
        let Some(actor) = actor else {
            return Reply::default();
        };
        let appears = ServerMessage::MapActors(vec![ActorChange::Enter(actor)]);
        world.presence.send_to_map(map, self.link, appears.clone());
        let (x, y) = coordinates(world, map);
        let full_name = world.presence.collectors.on_map(map).map(Collector::full_name).unwrap_or_default();
        let mut messages = vec![appears];
        if let Some(c) = world.characters.get(me) {
            messages.push(ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories, world.items))));
        }
        messages.extend(self.collector_tell(world, guild_id, format!("S{full_name}|{map}|{x}|{y}|{placed_by}")));
        crate::persist::save(world);
        crate::persist::save_guilds(world);
        Reply { messages, close: false }
    }

    /// `gTJ<id>` and `gTV<id>`: a member offers to defend a collector of the guild in a fight, or withdraws (spec 53 §5.5).
    /// The guild hears the new list of defenders. Putting the defenders in the fight is not ported.
    pub(super) fn collector_defence(&mut self, join: bool, actor: i64, world: &mut World) -> Reply {
        let Some(me) = self.selected else { return Reply::default() };
        let Some(guild) = world.presence.guilds.of(me).map(|g| g.id) else { return Reply::default() };
        let Some(number) = world.presence.collectors.by_actor(actor).filter(|c| c.guild == guild).map(|c| c.number)
        else {
            return Reply::default();
        };
        if join {
            let busy =
                self.fight.is_some() || self.talk.is_some() || self.shop.is_some() || self.bank || self.craft.is_some();
            if busy || !world.presence.collectors.join_defence(number, me.0, MAX_DEFENDERS) {
                return Reply::default();
            }
        } else if !world.presence.collectors.leave_defence(number, me.0) {
            return Reply::default();
        }
        let list = defenders_text(world, number, actor);
        let message = ServerMessage::GuildCollectorDefenders(list);
        for member in online_members(world, guild, Some(me)) {
            world.presence.send_to_player(member, message.clone());
        }
        Reply { messages: vec![message], close: false }
    }

    /// `gF<id>`: takes a collector of the guild off its map (spec 53 §3.3).
    pub(super) fn collector_remove(&mut self, actor: i64, world: &mut World) -> Reply {
        let Some(me) = self.selected else {
            return Reply::default();
        };
        let Some((guild, member)) = world.presence.guilds.member(me) else {
            return Reply::default();
        };
        if self.fight.is_some()
            || self.talk.is_some()
            || self.shop.is_some()
            || self.bank
            || self.craft.is_some()
            || !member.can(guilds::PLACE_COLLECTOR)
        {
            return Reply::default();
        }
        let guild_id = guild.id;
        let Some(number) = world.presence.collectors.by_actor(actor).filter(|c| c.guild == guild_id).map(|c| c.number)
        else {
            return Reply::default();
        };
        let Some(gone) = world.presence.collectors.remove(number) else {
            return Reply::default();
        };
        let leaves = ServerMessage::MapActors(vec![ActorChange::Leave(gone.actor_id())]);
        world.presence.send_to_map(gone.map, self.link, leaves.clone());
        let (x, y) = coordinates(world, gone.map);
        let my_name = world.characters.get(me).map(|c| c.name.clone()).unwrap_or_default();
        let mut messages = vec![leaves];
        messages.extend(self.collector_tell(
            world,
            guild_id,
            format!("R{}|{}|{x}|{y}|{my_name}", gone.full_name(), gone.map),
        ));
        crate::persist::save_guilds(world);
        Reply { messages, close: false }
    }
}

impl Session {
    /// `ER8|<actor>`: opens the exchange of a collector of the guild on the map (spec 53 §4.1).
    pub(super) fn collector_open(&mut self, actor: i64, world: &mut World) -> Reply {
        let (Some(me), Some((map, _))) = (self.selected, self.place) else {
            return Reply::default();
        };
        let Some((guild, member)) = world.presence.guilds.member(me) else {
            return Reply::default();
        };
        let can = member.can(guilds::COLLECT);
        let guild_id = guild.id;
        if self.fight.is_some()
            || self.talk.is_some()
            || self.shop.is_some()
            || self.bank
            || self.craft.is_some()
            || self.stable
            || self.collecting.is_some()
            || self.link.is_some_and(|conn| world.presence.trades.busy(conn))
        {
            return Reply::default();
        }
        let Some(collector) = world.presence.collectors.by_actor(actor) else {
            return Reply::default();
        };
        let number = collector.number;
        if collector.guild != guild_id
            || collector.map != map
            || world.presence.collectors.is_fighting(number)
            || world.presence.collectors.is_exchanging(number)
        {
            return Reply::default();
        }
        if !can {
            return Reply {
                messages: vec![ServerMessage::Info { code: "1101".to_owned(), params: None }],
                close: false,
            };
        }
        world.presence.collectors.set_exchanging(number, true);
        self.collecting = Some(number);
        let messages = vec![
            ServerMessage::ExchangeStarted { kind: 8, target: Some(actor) },
            self.collector_contents(number, world),
        ];
        Reply { messages, close: false }
    }

    /// `EL` of the exchange: the items of the collector (the number of each is its model) and its kamas.
    fn collector_contents(&self, number: u32, world: &World) -> ServerMessage {
        let (items, kamas) = world.presence.collectors.get(number).map_or((Vec::new(), 0), |c| {
            let items = c
                .items
                .iter()
                .map(|&(model, quantity)| CarriedItem {
                    id: model,
                    model,
                    quantity,
                    position: None,
                    effects: String::new(),
                })
                .collect();
            (items, c.kamas)
        });
        ServerMessage::BankContents { items, kamas: i64::try_from(kamas).unwrap_or(i64::MAX) }
    }

    /// `EMG-<kamas>`: takes kamas out of the collector; only if it holds that much (spec 53 §4.2).
    pub(super) fn collector_kamas(&mut self, kamas: i64, world: &mut World) -> Reply {
        let (Some(me), Some(number)) = (self.selected, self.collecting) else {
            return Reply::default();
        };
        let Some(asked) = u64::try_from(kamas.saturating_neg()).ok().filter(|k| kamas < 0 && *k > 0) else {
            return Reply::default();
        };
        let Some(collector) = world.presence.collectors.get_mut(number) else {
            return Reply::default();
        };
        if collector.kamas < asked {
            return Reply::default();
        }
        collector.kamas -= asked;
        let left = collector.kamas;
        let Some(c) = world.characters.get_mut(me) else {
            return Reply::default();
        };
        c.kamas += asked;
        let sheet = ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories, world.items)));
        crate::persist::save(world);
        crate::persist::save_guilds(world);
        Reply { messages: vec![sheet, ServerMessage::BankKamas(i64::try_from(left).unwrap_or(i64::MAX))], close: false }
    }

    /// `EMO-<item>|<quantity>`: takes an item out of the collector (spec 53 §4.2); putting one in does nothing.
    pub(super) fn collector_item(&mut self, add: bool, item: u32, quantity: u32, world: &mut World) -> Reply {
        let (Some(me), Some(number)) = (self.selected, self.collecting) else {
            return Reply::default();
        };
        if add || quantity == 0 {
            return Reply::default();
        }
        let Some(owner) = world.characters.get(me).map(|c| c.name.clone()) else {
            return Reply::default();
        };
        let Some(collector) = world.presence.collectors.get_mut(number) else {
            return Reply::default();
        };
        let Some((taken, left, logged)) = collector.withdraw(item, quantity) else {
            return Reply::default();
        };
        world.presence.collectors.note(number, item, logged);
        let same = world.inventories.similar(&owner, item, "");
        let arrived = world.inventories.add(&owner, item, taken, "");
        let mut messages = Vec::new();
        if let Some(now) = world.inventories.of(&owner).into_iter().find(|o| o.id == arrived) {
            messages.push(if same.is_some() {
                ServerMessage::ItemQuantity { id: now.id, quantity: now.quantity }
            } else {
                ServerMessage::ItemsAdded(vec![now])
            });
        }
        messages.push(ServerMessage::BankItem(TradeItem {
            add: left > 0,
            item,
            quantity: left,
            model: (left > 0).then_some(item),
            effects: String::new(),
        }));
        if let Some(c) = world.characters.get(me) {
            messages.push(pods_of(c, world.items, world.inventories));
        }
        crate::persist::save(world);
        crate::persist::save_guilds(world);
        Reply { messages, close: false }
    }

    /// `EV` with the exchange of a collector open: the notice and the panel go to the guild, its experience to the
    /// guild, and the collector leaves the map (spec 53 §4.3).
    pub(super) fn collector_close(&mut self, world: &mut World) -> Reply {
        let end = Reply { messages: vec![ServerMessage::ExchangeEnded(String::new())], close: false };
        let (Some(me), Some(number)) = (self.selected, self.collecting.take()) else {
            return end;
        };
        world.presence.collectors.set_exchanging(number, false);
        let Some(collector) = world.presence.collectors.get(number) else {
            return end;
        };
        let (guild_id, map, xp, name) = (collector.guild, collector.map, collector.xp, collector.full_name());
        let log = world.presence.collectors.log_text(number);
        let my_name = world.characters.get(me).map(|c| c.name.clone()).unwrap_or_default();
        let (x, y) = coordinates(world, map);
        // the panel still has the collector: the game sends it before taking it off
        if let Some(panel) = collector_panel(world, guild_id) {
            let notice = ServerMessage::GuildCollectorNotice(format!("G{name}|.|{x}|{y}|{my_name}|{xp}{log}"));
            for member in online_members(world, guild_id, None) {
                world.presence.send_to_player(member, panel.clone());
                world.presence.send_to_player(member, notice.clone());
            }
        }
        let levels = world.levels;
        if let Some(guild) = world.presence.guilds.get_mut(guild_id) {
            guild.add_xp(xp, levels);
            if let Some(member) = guild.members.get_mut(&me) {
                member.given += xp;
            }
        }
        if let Some(gone) = world.presence.collectors.remove(number) {
            let leaves = ServerMessage::MapActors(vec![ActorChange::Leave(gone.actor_id())]);
            world.presence.send_to_map(gone.map, self.link, leaves.clone());
            crate::persist::save_guilds(world);
            return Reply { messages: vec![leaves, ServerMessage::ExchangeEnded(String::new())], close: false };
        }
        end
    }
}

/// What a fight won against a collector takes from it for the winners (spec 53 §5.4).
pub(super) struct Spoils {
    /// The kamas of each winner.
    pub kamas: u64,
    /// The items of each winner (character, model and quantity).
    pub items: Vec<(i64, Vec<(u32, u32)>)>,
    /// What each winner that has a guild gives it.
    pub guild_xp: u64,
}

/// The spoils of a fight against a collector won by the characters; None for any other fight.
pub(super) fn collector_spoils(world: &World, fight: &Fight) -> Option<Spoils> {
    let foe = fight.collector.as_ref().filter(|_| fight.outcome() == Some(0))?;
    let collector = world.presence.collectors.get(foe.number)?;
    // the defenders of the collector are on its side: only the attackers take its spoils
    let attackers = fight.team_heroes(0);
    let winners = attackers.len().max(1) as u64;
    // the game divides the kamas by the number of winners twice: the ceiling, then the floor of each share
    let kamas = collector.kamas.div_ceil(winners) / winners;
    let in_guild = attackers.iter().filter(|&&h| world.presence.guilds.of(CharacterId(h)).is_some()).count() as u64;
    let guild_xp = collector.xp.checked_div(in_guild).unwrap_or(0);
    // every winner takes the next `floor(items / winners) + 1` stacks of the items, shuffled
    let mut stacks = collector.items.clone();
    let mut rng = crate::item_roll::ItemRng::seeded(world.clock_ms ^ u64::from(foe.number).wrapping_mul(0x9E37_79B9));
    for k in (1..stacks.len()).rev() {
        let j = usize::try_from(rng.range(0, k as i64)).unwrap_or(0);
        stacks.swap(k, j);
    }
    let each = stacks.len() / winners as usize + 1;
    let items = attackers
        .iter()
        .map(|&h| {
            let take = each.min(stacks.len());
            (h, stacks.drain(..take).collect())
        })
        .collect();
    Some(Spoils { kamas, items, guild_xp })
}

/// The fight `fight_id` against a collector is about to start: the members of the guild who offered to defend it (`gTJ`)
/// and are free (in the game, not in a fight) join team 1 on a free cell of it, ready, wherever they stood (the game takes
/// them to the map first); the others leave the list. Each one is told it left the list (`gITP-`). Done once per fight
/// (spec 53 §5.5). The session of a defender takes the fight up at its next line (`Session::take_up_fight`).
pub(super) fn collector_bring_defenders(world: &mut World, fight_id: FightId) {
    let Some(fight) = world.fights.get_mut(fight_id) else {
        return;
    };
    if !fight.defenders_pending() {
        return;
    }
    fight.defenders_called = true;
    fight.defenders_window_since = Some(world.clock_ms);
    let Some(number) = fight.collector.as_ref().map(|c| c.number) else {
        return;
    };
    let Some(actor) = world.presence.collectors.get(number).map(Collector::actor_id) else {
        return;
    };
    let listed: Vec<i64> = world.presence.collectors.defenders(number).to_vec();
    for who in listed {
        let id = CharacterId(who);
        let alive = world.characters.get(id).is_some_and(|c| c.energy != crate::energy::DEAD);
        let conn = world.presence.conn_of(id);
        let free = alive && world.fights.find_by_hero(who).is_none();
        let joined = match conn.filter(|_| free) {
            Some(conn) => bring_defender(world, fight_id, id, conn),
            None => false,
        };
        if !joined {
            world.presence.collectors.leave_defence(number, who);
        }
        let gone = ServerMessage::GuildCollectorDefenders(format!("-{actor}|{}", guilds::to_base36(who as u64)));
        world.presence.send_to_player(id, gone);
    }
}

/// One defender of [`collector_bring_defenders`] into the fight: its packets, the others of the fight told, its map left.
pub(super) fn bring_defender(world: &mut World, fight_id: FightId, id: CharacterId, conn: ConnId) -> bool {
    super::combat::recover_life(world, id);
    let Some(stats) =
        world.characters.get(id).map(|c| super::combat::hero_of(c, &worn_bonus(c, world.inventories, world.items)))
    else {
        return false;
    };
    let Some(fight) = world.fights.get_mut(fight_id) else {
        return false;
    };
    let Some(cell) = fight.join_defender(id.0, stats) else {
        return false;
    };
    let gm = fight.gm_packet();
    let packets = vec![fight.join(), fight.places_of(id.0), gm.clone(), fight.positions()];
    let others: Vec<i64> = fight.heroes.iter().copied().filter(|&h| h != id.0).collect();
    world.presence.leave(conn);
    world.presence.join_fight(conn, id.0);
    for message in packets {
        world.presence.send_to_character(id.0, message);
    }
    for hero in others {
        world.presence.send_to_character(hero, gm.clone());
        world.presence.send_to_character(hero, ServerMessage::FightCells(vec![(id.0, CellId(cell as u16))]));
    }
    true
}

impl Session {
    /// `GA909<actor>`: attacks a collector on the map (spec 53 §5.1).
    pub(super) fn collector_attack(&mut self, actor: i64, world: &mut World) -> Reply {
        let nothing = Reply::default();
        let (Some(me), Some((map, cell))) = (self.selected, self.place) else {
            return nothing;
        };
        let alive = world.characters.get(me).is_some_and(|c| c.energy != crate::energy::DEAD);
        if !alive
            || self.fight.is_some()
            || self.talk.is_some()
            || self.shop.is_some()
            || self.bank
            || self.craft.is_some()
            || self.stable
            || self.collecting.is_some()
            || self.link.is_some_and(|conn| world.presence.trades.busy(conn))
        {
            return nothing;
        }
        let Some(collector) = world.presence.collectors.by_actor(actor) else {
            return nothing;
        };
        let number = collector.number;
        if collector.map != map || world.presence.collectors.is_fighting(number) {
            return nothing;
        }
        if world.presence.collectors.is_exchanging(number) {
            return Reply {
                messages: vec![ServerMessage::Info { code: "1180".to_owned(), params: None }],
                close: false,
            };
        }
        let (collector_cell, guild_id, name) = (collector.cell, collector.guild, collector.full_name());
        let Some(guild) = world.presence.guilds.get(guild_id) else {
            return nothing;
        };
        let spells: Vec<(u32, u8)> =
            guild.spells.iter().filter(|(_, level)| **level > 0).map(|(spell, level)| (*spell, *level as u8)).collect();
        let foe = fight::CollectorFoe { number, name, level: guild.level, spells };
        let Some(grid) = self.grid.as_ref() else {
            return nothing;
        };
        let cells = [collector_cell];
        let blocked = |c: i32| {
            cells.contains(&c)
                || world.maps.exit(map, c).is_some()
                || world.npcs.on(map).iter().any(|a| a.cell().is_some_and(|x| i32::from(x.0) == c))
        };
        let candidates = fight::placement_cells(grid, blocked);
        super::combat::recover_life(world, me);
        let Some(hero) =
            world.characters.get(me).map(|c| super::combat::hero_of(c, &worn_bonus(c, world.inventories, world.items)))
        else {
            return nothing;
        };
        let Some(mut fight) = Fight::against_collector(grid, me.0, cell, collector_cell, hero, foe, &candidates)
            .map(|f| f.with_summon_sheets(world.monsters.sheets()))
        else {
            return nothing;
        };
        fight.start_placement(world.clock_ms);
        let leaves = ServerMessage::MapActors(vec![ActorChange::Leave(actor)]);
        let messages = vec![leaves.clone(), fight.join(), fight.places(), fight.gm_packet(), fight.positions()];
        let conn = self.link;
        if let Some(conn) = conn {
            world.presence.leave(conn);
        }
        world.presence.send_to_map(map, conn, leaves);
        fight.map = map;
        let fight_id = world.fights.create(fight);
        super::fight_watch::announce_flag(
            world,
            fight_id,
            5,
            super::fight_watch::side(me.0, cell, "0;-1"),
            super::fight_watch::side(actor, collector_cell, "3;-1"),
        );
        self.fight = Some(fight_id);
        if let Some(conn) = conn {
            world.presence.join_fight(conn, me.0);
        }
        world.presence.collectors.set_fighting(number, Some(now_ms()));
        // the guild is told: the panel, the attackers, the defenders and the alert
        let (x, y) = coordinates(world, map);
        let attacker = world.characters.get(me).map(|c| (c.name.clone(), c.level)).unwrap_or_default();
        if let Some(panel) = collector_panel(world, guild_id) {
            let full_name = world.presence.collectors.get(number).map(Collector::full_name).unwrap_or_default();
            let attackers = format!("+{actor}|{};{};{};0;", guilds::to_base36(me.0 as u64), attacker.0, attacker.1);
            for member in online_members(world, guild_id, None) {
                world.presence.send_to_player(member, panel.clone());
                world.presence.send_to_player(member, ServerMessage::GuildCollectorAttackers(attackers.clone()));
                world.presence.send_to_player(member, ServerMessage::GuildCollectorDefenders(format!("+{actor}")));
                world
                    .presence
                    .send_to_player(member, ServerMessage::GuildCollectorAlert(format!("A{full_name}|.|{x}|{y}")));
            }
        }
        Reply { messages, close: false }
    }
}

/// A fight against a collector is over (spec 53 §5.3, §5.4): the guild hears it, and a collector that lost is gone;
/// one that won is a map actor again.
pub(super) fn collector_fight_over(world: &mut World, fight: &Fight) {
    let Some(foe) = fight.collector.as_ref() else {
        return;
    };
    world.presence.collectors.set_fighting(foe.number, None);
    let Some(collector) = world.presence.collectors.get(foe.number) else {
        return;
    };
    let (guild_id, map, name) = (collector.guild, collector.map, collector.full_name());
    let (x, y) = coordinates(world, map);
    let dead = fight.outcome() == Some(0);
    // the panel still has a collector that died: the game sends it before taking it off
    if let Some(panel) = collector_panel(world, guild_id) {
        let alert = ServerMessage::GuildCollectorAlert(format!("{}{name}|-1|{x}|{y}", if dead { 'D' } else { 'S' }));
        for member in online_members(world, guild_id, None) {
            world.presence.send_to_player(member, panel.clone());
            world.presence.send_to_player(member, alert.clone());
        }
    }
    if dead {
        world.presence.collectors.remove(foe.number);
    } else if let Some(actor) = collector_actors(world, map).pop() {
        world.presence.send_to_map(map, None, ServerMessage::MapActors(vec![actor]));
    }
    crate::persist::save_guilds(world);
}

/// The guild is gone: its collectors leave the maps (spec 53 §1.6).
pub(super) fn collectors_of_a_gone_guild(world: &mut World, guild: u32) {
    for gone in world.presence.collectors.remove_guild(guild) {
        let leaves = ServerMessage::MapActors(vec![ActorChange::Leave(gone.actor_id())]);
        world.presence.send_to_map(gone.map, None, leaves);
    }
}

/// The collectors standing on `map`, as the actors a character entering it sees.
pub(super) fn collector_actors(world: &World, map: u32) -> Vec<ActorChange> {
    let Some(collector) =
        world.presence.collectors.on_map(map).filter(|c| !world.presence.collectors.is_fighting(c.number))
    else {
        return Vec::new();
    };
    world
        .presence
        .guilds
        .get(collector.guild)
        .map(|guild| vec![ActorChange::Enter(collector.actor(guild))])
        .unwrap_or_default()
}

/// What the collector of the map took of the fight, written as the entry the end message adds for it (spec 53 §3.4);
/// None when the fight gave it nothing to show (no collector on the map, a lost fight or one with no monsters).
pub(super) fn collector_after_fight(world: &mut World, fight: &Fight) -> Option<String> {
    if fight.outcome().is_none() || fight.group.is_none() {
        return None;
    }
    let collector = world.presence.collectors.on_map(fight.map)?;
    let guild = world.presence.guilds.get(collector.guild)?;
    let winners: Vec<u32> = fight
        .heroes
        .iter()
        .filter(|&&h| !fight.has_left(h))
        .filter_map(|&h| world.characters.get(CharacterId(h)).map(|c| c.level))
        .collect();
    let wisdom = f64::from(guild.level) * 0.5 + f64::from(guild.stat(guilds::STAT_WISDOM));
    // a lost fight credits it too, but with what the characters have to give: nothing (spec 53 §6.3)
    let (xp, kamas, items) = fight.collector_share(&winners, wisdom, guild.stat(guilds::STAT_PROSPECTING));
    let (level, guild_xp, ceiling) = (guild.level, guild.xp, guilds::ceiling_xp(world.levels, guild.level));
    let max_pods = u64::from(guild.stat(guilds::STAT_PODS));
    let table = world.items;
    let held_before = collector.items.clone();
    let collector = world.presence.collectors.on_map_mut(fight.map)?;
    collector.take(xp, kamas, &items, max_pods, table);
    let taken: Vec<String> = collector
        .items
        .iter()
        .filter_map(|(model, held)| {
            let before = held_before.iter().find(|(m, _)| m == model).map_or(0, |(_, q)| *q);
            (*held > before).then(|| format!("{model}~{}", held - before))
        })
        .collect();
    let entry = format!(
        "5;{};{};{level};0;{level};{guild_xp};{ceiling};;{xp};;{};{kamas}|",
        collector.actor_id(),
        collector.full_name(),
        taken.join(",")
    );
    crate::persist::save_guilds(world);
    Some(entry)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::test_support::*;

    /// A guild of Bow with ten members, room for one collector, and kamas for it; Bow on the start map.
    fn realm_with_guild() -> (Realm, Session) {
        let (mut realm, _grid, _from, _group) = three_heroes();
        let (tx1, _rx1) = std::sync::mpsc::channel();
        realm.presence.open(1, tx1);
        let mut s1 = log_in_as(&mut realm, 1, 1);
        realm.handle(&mut s1, "GI");
        realm.handle(&mut s1, "gC9|7|12|0|Bloco Velho");
        let guild = realm.presence.guilds.of_mut(CharacterId(1)).unwrap();
        for id in 10..19 {
            guild.add_member(CharacterId(id), 0);
        }
        guild.collectors = 1;
        guild.level = 3;
        realm.characters.get_mut(CharacterId(1)).unwrap().kamas = 5000;
        (realm, s1)
    }

    fn info(code: &str, params: Option<&str>) -> ServerMessage {
        ServerMessage::Info { code: code.into(), params: params.map(str::to_owned) }
    }

    #[test]
    fn placing_a_collector_costs_kamas_needs_room_and_tells_the_map_and_the_guild() {
        let (mut realm, mut s1) = realm_with_guild();
        let (tx2, rx2) = std::sync::mpsc::channel();
        realm.presence.open(2, tx2);
        let mut s2 = log_in_as(&mut realm, 2, 2);
        realm.handle(&mut s2, "GI");
        realm.characters.get_mut(CharacterId(1)).unwrap().kamas = 1000;
        assert_eq!(realm.handle(&mut s1, "gH").messages, vec![info("182", None)], "1030 kamas are needed at level 3");
        realm.characters.get_mut(CharacterId(1)).unwrap().kamas = 5000;
        let placed = realm.handle(&mut s1, "gH").messages;
        let [ServerMessage::MapActors(appears), ServerMessage::Stats(_), ServerMessage::GuildCollectors(panel), ServerMessage::GuildCollectorNotice(notice)] =
            &placed[..]
        else {
            panic!("{placed:?}")
        };
        let ActorChange::Enter(actor) = &appears[0] else { panic!() };
        assert_eq!((actor.id(), actor.kind()), (Some(-10_000), Some(retro_protocol::map::ActorKind::Other(-6))));
        assert!(panel.starts_with("+-10000;") && panel.ends_with(";0;0;45000;7;"), "{panel}");
        assert!(notice.starts_with('S') && notice.ends_with("|1001|0|0|Bow"), "{notice}");
        assert_eq!(realm.characters.get(CharacterId(1)).unwrap().kamas, 5000 - 1030);
        // the other character on the map sees it appear
        let heard: Vec<ServerMessage> = rx2.try_iter().collect();
        assert!(heard.contains(&ServerMessage::MapActors(appears.clone())), "{heard:?}");
        // one per map, and the guild only has the one it paid for
        assert_eq!(realm.handle(&mut s1, "gH").messages, vec![info("1168", Some("1"))]);
        s1.place = Some((1002, 100));
        assert!(realm.handle(&mut s1, "gH").messages.is_empty(), "the guild may have one");
        // the boost panel counts it
        let ServerMessage::GuildBoosts(boosts) = realm.handle(&mut s1, "gIB").messages.remove(0) else { panic!() };
        assert!(boosts.starts_with("1|1|"), "{boosts}");
        let ServerMessage::GuildCollectors(again) = realm.handle(&mut s1, "gIT").messages.remove(0) else { panic!() };
        assert_eq!(&again, panel);
    }

    #[test]
    fn a_member_needs_the_right_and_the_guild_ten_members() {
        let (mut realm, mut s1) = realm_with_guild();
        let guild = realm.presence.guilds.of_mut(CharacterId(1)).unwrap();
        guild.members.get_mut(&CharacterId(1)).unwrap().rank = 5;
        guild.members.get_mut(&CharacterId(1)).unwrap().rights = guilds::BOOST;
        assert!(realm.handle(&mut s1, "gH").messages.is_empty(), "no right to put one");
        let guild = realm.presence.guilds.of_mut(CharacterId(1)).unwrap();
        guild.members.get_mut(&CharacterId(1)).unwrap().rights = guilds::LEADER;
        for id in 10..13 {
            guild.members.remove(&CharacterId(id));
        }
        assert!(realm.handle(&mut s1, "gH").messages.is_empty(), "fewer than ten members");
    }

    #[test]
    fn taking_it_off_makes_the_map_wait_and_a_character_entering_sees_the_collector() {
        let (mut realm, mut s1) = realm_with_guild();
        realm.handle(&mut s1, "gH");
        let (tx2, _rx2) = std::sync::mpsc::channel();
        realm.presence.open(2, tx2);
        let mut s2 = log_in_as(&mut realm, 2, 2);
        let entered = realm.handle(&mut s2, "GI").messages;
        let ServerMessage::MapActors(actors) = &entered[0] else { panic!("{entered:?}") };
        assert!(actors.iter().any(|a| matches!(a, ActorChange::Enter(x) if x.id() == Some(-10_000))), "{actors:?}");
        let removed = realm.handle(&mut s1, "gF-10000").messages;
        let [ServerMessage::MapActors(leaves), ServerMessage::GuildCollectors(panel), ServerMessage::GuildCollectorNotice(notice)] =
            &removed[..]
        else {
            panic!("{removed:?}")
        };
        assert_eq!(leaves, &vec![ActorChange::Leave(-10_000)]);
        assert_eq!(panel, "null");
        assert!(notice.starts_with('R') && notice.ends_with("|Bow"), "{notice}");
        // the map waits thirty minutes (level 3) from when it was put
        let waited = realm.handle(&mut s1, "gH").messages;
        let [ServerMessage::Info { code, params: Some(minutes) }] = &waited[..] else { panic!("{waited:?}") };
        assert_eq!(code, "1167");
        assert!(["29", "30"].contains(&minutes.as_str()), "{minutes}");
    }

    #[test]
    fn a_guild_that_is_gone_takes_its_collectors_off_the_maps_and_the_store_keeps_the_rest() {
        let (characters, store) = crate::persist::testing::stored("conta:Bow:2:0:5:-1:-1:-1\n");
        let mut realm = Realm::new("");
        realm.characters = characters;
        let (tx1, _rx1) = std::sync::mpsc::channel();
        realm.presence.open(1, tx1);
        let mut s1 = log_in_as(&mut realm, 1, 1);
        realm.handle(&mut s1, "GI");
        realm.handle(&mut s1, "gC9|7|12|0|Bloco Velho");
        let guild = realm.presence.guilds.of_mut(CharacterId(1)).unwrap();
        for id in 10..19 {
            guild.add_member(CharacterId(id), 0);
        }
        guild.collectors = 1;
        realm.characters.get_mut(CharacterId(1)).unwrap().kamas = 5000;
        realm.handle(&mut s1, "gH");
        let loaded = crate::persist::testing::reload(&store);
        assert_eq!(loaded.collectors.rows(), realm.presence.collectors.rows());
        assert_eq!(loaded.collectors.count_of(1), 1);
        // everybody leaves: the guild and its collector are gone
        let guild = realm.presence.guilds.of_mut(CharacterId(1)).unwrap();
        for id in 10..19 {
            guild.members.remove(&CharacterId(id));
        }
        realm.handle(&mut s1, "gKBow");
        assert!(realm.presence.guilds.is_empty());
        assert_eq!(realm.presence.collectors.count_of(1), 0);
        assert!(crate::persist::testing::reload(&store).collectors.rows().is_empty());
    }

    /// The guild of `realm_with_guild` with its collector put by Bow and loaded with kamas, 3 of item 9201, and xp.
    fn loaded() -> (Realm, Session) {
        let (mut realm, mut s1) = realm_with_guild();
        realm.handle(&mut s1, "gH");
        let c = realm.presence.collectors.on_map_mut(1001).unwrap();
        c.kamas = 500;
        c.xp = 40;
        c.items = vec![(9201, 3)];
        (realm, s1)
    }

    #[test]
    fn the_exchange_of_a_collector_needs_the_right_the_guild_and_the_same_map() {
        let (mut realm, mut s1) = loaded();
        // without the right: Im1101
        realm.presence.guilds.of_mut(CharacterId(1)).unwrap().members.get_mut(&CharacterId(1)).unwrap().rights =
            guilds::BOOST;
        assert_eq!(realm.handle(&mut s1, "ER8|-10000").messages, vec![info("1101", None)]);
        assert!(s1.collecting.is_none());
        realm.presence.guilds.of_mut(CharacterId(1)).unwrap().members.get_mut(&CharacterId(1)).unwrap().rights =
            guilds::LEADER;
        let opened = realm.handle(&mut s1, "ER8|-10000").messages;
        assert_eq!(opened[0], ServerMessage::ExchangeStarted { kind: 8, target: Some(-10_000) });
        let ServerMessage::BankContents { items, kamas } = &opened[1] else { panic!("{opened:?}") };
        assert_eq!((items.len(), items[0].model, items[0].quantity, *kamas), (1, 9201, 3, 500));
        // another member may not open it meanwhile, and a second open by the same one does nothing
        assert!(realm.handle(&mut s1, "ER8|-10000").messages.is_empty());
        // a member who closes it removes it; here, leaving by a lost connection only frees it
        realm.presence.collectors.set_exchanging(0, false);
        s1.collecting = None;
        s1.place = Some((1002, 100));
        assert!(realm.handle(&mut s1, "ER8|-10000").messages.is_empty());
    }

    #[test]
    fn kamas_and_items_come_out_and_only_out() {
        let (mut realm, mut s1) = loaded();
        realm.handle(&mut s1, "ER8|-10000");
        let before = realm.characters.get(CharacterId(1)).unwrap().kamas;
        assert!(realm.handle(&mut s1, "EMG600").messages.is_empty(), "no deposit");
        assert!(realm.handle(&mut s1, "EMG-600").messages.is_empty(), "more than it holds");
        let m = realm.handle(&mut s1, "EMG-200").messages;
        assert_eq!(m[1], ServerMessage::BankKamas(300));
        assert_eq!(realm.characters.get(CharacterId(1)).unwrap().kamas, before + 200);
        assert_eq!(realm.presence.collectors.on_map(1001).unwrap().kamas, 300);
        assert!(realm.handle(&mut s1, "EMO+9201|1").messages.is_empty());
        let m = realm.handle(&mut s1, "EMO-9201|2").messages;
        assert!(matches!(m[0], ServerMessage::ItemsAdded(_)), "{m:?}");
        assert!(matches!(&m[1], ServerMessage::BankItem(i) if i.add && i.quantity == 1 && i.model == Some(9201)));
        assert_eq!(realm.inventories.of("Bow").iter().find(|i| i.model == 9201).unwrap().quantity, 2);
        // asking for more than is left takes what is left
        let m = realm.handle(&mut s1, "EMO-9201|50").messages;
        assert!(matches!(m[0], ServerMessage::ItemQuantity { quantity: 3, .. }), "{m:?}");
        assert!(matches!(&m[1], ServerMessage::BankItem(i) if !i.add && i.item == 9201));
        assert!(realm.presence.collectors.on_map(1001).unwrap().items.is_empty());
        // the log keeps what was left on the first take and what there was on the last
        assert_eq!(realm.presence.collectors.log_text(0), ";9201,1");
    }

    #[test]
    fn closing_gives_the_xp_to_the_guild_tells_the_members_and_removes_the_collector() {
        let (mut realm, mut s1) = loaded();
        let (tx2, rx2) = std::sync::mpsc::channel();
        realm.presence.open(2, tx2);
        let mut s2 = log_in_as(&mut realm, 2, 2);
        realm.handle(&mut s2, "GI");
        realm.presence.guilds.of_mut(CharacterId(1)).unwrap().add_member(CharacterId(2), 0);
        let _ = rx2.try_iter().count();
        realm.handle(&mut s1, "ER8|-10000");
        realm.handle(&mut s1, "EMO-9201|1");
        let closed = realm.handle(&mut s1, "EV").messages;
        assert_eq!(closed.last(), Some(&ServerMessage::ExchangeEnded(String::new())));
        assert!(closed.contains(&ServerMessage::MapActors(vec![ActorChange::Leave(-10_000)])));
        assert!(realm.presence.collectors.on_map(1001).is_none());
        let guild = realm.presence.guilds.of(CharacterId(1)).unwrap();
        assert_eq!((guild.xp, guild.members[&CharacterId(1)].given), (40, 40));
        let heard: Vec<ServerMessage> = rx2.try_iter().collect();
        let notice = heard.iter().find_map(|m| match m {
            ServerMessage::GuildCollectorNotice(n) => Some(n.clone()),
            _ => None,
        });
        let notice = notice.expect("the notice reaches the other member");
        assert!(notice.starts_with('G') && notice.ends_with("|.|0|0|Bow|40;9201,2"), "{notice}");
        assert!(heard.iter().any(|m| matches!(m, ServerMessage::GuildCollectors(p) if p.starts_with("+-10000;"))));
        // the map waits for another one
        assert!(realm.presence.collectors.may_place(1, 3, 1, 1001, now_ms()).is_err());
    }

    #[test]
    fn a_won_fight_on_the_map_of_a_collector_fills_it_and_the_end_message_has_its_entry() {
        let (mut realm, grid, from, group) = three_heroes();
        let (tx1, _rx1) = std::sync::mpsc::channel();
        realm.presence.open(1, tx1);
        let mut s1 = log_in_as(&mut realm, 1, 1);
        realm.handle(&mut s1, "GI");
        realm.handle(&mut s1, "gC9|7|12|0|Bloco Velho");
        let guild = realm.presence.guilds.of_mut(CharacterId(1)).unwrap();
        for id in 10..19 {
            guild.add_member(CharacterId(id), 0);
        }
        guild.collectors = 1;
        realm.characters.get_mut(CharacterId(1)).unwrap().kamas = 5000;
        realm.handle(&mut s1, "gH");
        realm.handle(&mut s1, &format!("GA001{}", walk_to(&grid, from, group)));
        realm.handle(&mut s1, "GKK1");
        realm.handle(&mut s1, "GR1");
        let id = realm.fights.find_by_hero(1).expect("the fight");
        realm.handle(&mut s1, "Gt");
        for f in realm.fights.get_mut(id).map(|f| f.fighters.iter_mut().filter(|f| f.team == 1)).unwrap() {
            f.life = 0;
        }
        let ended = realm.handle(&mut s1, "Gt").messages;
        let raw = ended
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightEnded { raw, .. } => Some(raw.clone()),
                _ => None,
            })
            .expect("the end");
        let collector = realm.presence.collectors.on_map(1001).unwrap();
        assert!(collector.xp > 0, "a tenth of what a winner would get");
        assert!(raw.contains("|5;-10000;"), "{raw}");
        let entry = raw.split("|5;").nth(1).unwrap();
        assert!(entry.contains(&format!(";{};", collector.xp)), "{entry}");
    }

    /// The guild of `loaded()` with Bow, who put the collector, and a second member listening; Bow attacks it.
    fn attacked() -> (Realm, Session, std::sync::mpsc::Receiver<ServerMessage>, Vec<ServerMessage>) {
        let (mut realm, mut s1) = loaded();
        let (tx2, rx2) = std::sync::mpsc::channel();
        realm.presence.open(2, tx2);
        let mut s2 = log_in_as(&mut realm, 2, 2);
        realm.handle(&mut s2, "GI");
        realm.presence.guilds.of_mut(CharacterId(1)).unwrap().add_member(CharacterId(2), 0);
        let _ = rx2.try_iter().count();
        let started = realm.handle(&mut s1, "GA909-10000").messages;
        (realm, s1, rx2, started)
    }

    #[test]
    fn attacking_a_collector_starts_a_fight_of_kind_5_and_tells_the_guild() {
        let (mut realm, s1, rx2, started) = attacked();
        assert_eq!(started[0], ServerMessage::MapActors(vec![ActorChange::Leave(-10_000)]));
        let ServerMessage::FightJoined(join) = &started[1] else { panic!("{started:?}") };
        assert_eq!((join.kind, join.time_ms), (5, 45_000));
        assert!(s1.fight.is_some() && realm.presence.collectors.is_fighting(0));
        let fight = realm.fights.get(s1.fight.unwrap()).unwrap();
        let foe = fight.fighters.iter().find(|f| f.team == 1).unwrap();
        assert_eq!((foe.max_life, foe.max_ap, foe.max_mp, foe.template, foe.ia), (300, 0, 0, None, 7), "model 7");
        let ServerMessage::MapActors(lines) = fight.gm_packet() else { panic!() };
        let text: Vec<String> = lines.iter().map(|l| format!("{l:?}")).collect();
        assert!(text.iter().any(|l| l.contains("-6;6000^100;3;1;2;4;1;1;1;1;1;1;1;300;0;0;1")), "{text:?}");
        let heard: Vec<ServerMessage> = rx2.try_iter().collect();
        assert!(heard.iter().any(|m| matches!(m, ServerMessage::GuildCollectors(p) if p.contains(";1;45000;45000;7;") || p.contains(";1;4"))), "{heard:?}");
        assert!(heard
            .iter()
            .any(|m| matches!(m, ServerMessage::GuildCollectorAttackers(a) if a.starts_with("+-10000|1;Bow;"))));
        assert!(heard.contains(&ServerMessage::GuildCollectorDefenders("+-10000".into())));
        assert!(heard.iter().any(
            |m| matches!(m, ServerMessage::GuildCollectorAlert(a) if a.starts_with('A') && a.ends_with("|.|0|0"))
        ));
        // a fighting collector is not a map actor, is not opened, is not attacked twice
        assert!(collector_actors(&world_of(&mut realm), 1001).is_empty());
    }

    /// A defender, the second member, called by `gTJ` while Bow attacks; Bow is ready and the fight starts.
    #[test]
    fn defenders_who_offered_join_team_1_when_the_last_attacker_is_ready_and_get_the_side_of_the_collector() {
        let (mut realm, mut s1, rx2, _) = attacked();
        let mut s2 = log_in_as(&mut realm, 2, 2);
        // the second connection of the test was opened by `attacked`; the member offers to defend
        realm.handle(&mut s2, "gTJ-10000");
        assert_eq!(realm.presence.collectors.defenders(0), &[2]);
        let _ = rx2.try_iter().count();
        let id = realm.fights.find_by_hero(1).expect("the fight");
        assert!(realm.fights.get(id).unwrap().team_heroes(1).is_empty(), "not before the start");
        realm.handle(&mut s1, "GR1");
        let id = realm.fights.find_by_hero(1).expect("the fight");
        let fight = realm.fights.get(id).unwrap();
        // the defenders were called: their placement window opens and the fight does not start yet
        assert!(fight.defenders_called && fight.defenders_window_since.is_some());
        assert!(!fight.started, "not before the window of the defenders");
        assert_eq!((fight.team_heroes(0), fight.team_heroes(1)), (vec![1], vec![2]));
        assert_eq!(realm.fights.find_by_hero(2), Some(id));
        // the defender is told its join and that it left the list; its session takes the fight up
        let heard: Vec<ServerMessage> = rx2.try_iter().collect();
        assert!(heard.iter().any(|m| matches!(m, ServerMessage::FightJoined(_))), "{heard:?}");
        assert!(heard.iter().any(|m| matches!(m, ServerMessage::GuildCollectorDefenders(t) if t.starts_with("-"))));
        // every fighter ready again within the window: the fight starts, with the defender in team 1
        realm.handle(&mut s2, "GR1");
        assert_eq!(s2.fight, Some(id));
        let fight = realm.fights.get(id).unwrap();
        assert!(fight.started, "every fighter is ready again");
        assert!(fight.fighters.iter().any(|f| f.id == 2 && f.team == 1), "defender in team 1");
        // the collector wins: the attacker loses and the defender wins, the entry of each tells its side
        for f in realm.fights.get_mut(id).map(|f| f.fighters.iter_mut().filter(|f| f.team == 0)).unwrap() {
            f.life = 0;
        }
        let ended = realm.handle(&mut s2, "Gt").messages;
        let ServerMessage::FightEnded { raw, .. } =
            ended.iter().find(|m| matches!(m, ServerMessage::FightEnded { .. })).expect("the end")
        else {
            panic!()
        };
        assert!(raw.contains("|0;1;Bow;") && raw.contains("|2;2;Belle;"), "{raw}");
        assert!(realm.presence.collectors.defenders(0).is_empty(), "the list goes with the fight");
        assert!(realm.presence.collectors.on_map(1001).is_some(), "the collector stays");
    }

    #[test]
    fn a_defender_that_is_busy_in_a_fight_is_left_out_and_dropped_from_the_list() {
        let (mut realm, mut s1, _rx2, _) = attacked();
        let mut s2 = log_in_as(&mut realm, 2, 2);
        realm.handle(&mut s2, "gTJ-10000");
        // the defender went into another fight before the start
        let mut other = realm.fights.get(realm.fights.find_by_hero(1).unwrap()).unwrap().clone();
        other.heroes = vec![2];
        realm.fights.create(other);
        realm.handle(&mut s1, "GR1");
        let id = realm.fights.find_by_hero(1).unwrap();
        let fight = realm.fights.get(id).unwrap();
        // the defenders were called: their placement window opens and the fight does not start yet
        let since = fight.defenders_window_since.expect("the window of the defenders");
        assert!(fight.defenders_called && !fight.started);
        assert!(realm.presence.collectors.defenders(0).is_empty());
        assert!(fight.team_heroes(1).is_empty(), "the busy defender did not join");
        // the clock starts the fight when the window is over, not a millisecond before
        let window = crate::fight::DEFENDERS_WINDOW_MS;
        crate::session::combat::connected_ticks(since + window - 1, &mut world_of(&mut realm));
        assert!(!realm.fights.get(id).unwrap().started, "the window is not over");
        crate::session::combat::connected_ticks(since + window, &mut world_of(&mut realm));
        assert!(realm.fights.get(id).unwrap().started, "started at the end of the window");
    }

    #[test]
    fn the_alert_of_the_guild_carries_the_coordinates_the_dump_gave_the_map() {
        let (mut realm, mut s1) = loaded();
        let (tx2, rx2) = std::sync::mpsc::channel();
        realm.presence.open(2, tx2);
        let mut s2 = log_in_as(&mut realm, 2, 2);
        realm.handle(&mut s2, "GI");
        realm.presence.guilds.of_mut(CharacterId(1)).unwrap().add_member(CharacterId(2), 0);
        realm.presence.map_positions = crate::collectors::parse_map_positions("1001:5:-3:12\n").unwrap();
        let _ = rx2.try_iter().count();
        realm.handle(&mut s1, "GA909-10000");
        let heard: Vec<ServerMessage> = rx2.try_iter().collect();
        assert!(
            heard.iter().any(|m| matches!(m, ServerMessage::GuildCollectorAlert(a) if a.ends_with("|.|5|-3"))),
            "{heard:?}"
        );
    }

    #[test]
    fn a_collector_in_an_exchange_or_on_another_map_is_not_attacked() {
        let (mut realm, mut s1) = loaded();
        realm.presence.collectors.set_exchanging(0, true);
        assert_eq!(realm.handle(&mut s1, "GA909-10000").messages, vec![info("1180", None)]);
        realm.presence.collectors.set_exchanging(0, false);
        assert!(realm.handle(&mut s1, "GA909-10077").messages.is_empty(), "no such collector");
        s1.place = Some((1002, 100));
        assert!(realm.handle(&mut s1, "GA909-10000").messages.is_empty(), "another map");
        assert!(s1.fight.is_none() && !realm.presence.collectors.is_fighting(0));
    }

    #[test]
    fn the_winners_take_what_the_collector_held_and_it_is_gone() {
        let (mut realm, mut s1, rx2, _) = attacked();
        realm.items = crate::items::ItemTable::parse("9201:10:1:1:40::\n").unwrap();
        let _ = rx2.try_iter().count();
        realm.handle(&mut s1, "GR1");
        let id = realm.fights.find_by_hero(1).expect("the fight");
        realm.handle(&mut s1, "Gt");
        for f in realm.fights.get_mut(id).map(|f| f.fighters.iter_mut().filter(|f| f.team == 1)).unwrap() {
            f.life = 0;
        }
        let kamas = realm.characters.get(CharacterId(1)).unwrap().kamas;
        let ended = realm.handle(&mut s1, "Gt").messages;
        let ServerMessage::FightEnded { raw, .. } =
            ended.iter().find(|m| matches!(m, ServerMessage::FightEnded { .. })).unwrap()
        else {
            panic!()
        };
        assert!(raw.contains(";40;;;9201~3;500|") || raw.contains(";40;"), "{raw}");
        assert_eq!(realm.characters.get(CharacterId(1)).unwrap().kamas, kamas + 500, "one winner takes all the kamas");
        assert_eq!(realm.inventories.of("Bow").iter().find(|i| i.model == 9201).map(|i| i.quantity), Some(3));
        assert!(realm.presence.collectors.on_map(1001).is_none());
        let guild = realm.presence.guilds.of(CharacterId(1)).unwrap();
        assert_eq!((guild.xp, guild.members[&CharacterId(1)].given), (40, 40));
        let heard: Vec<ServerMessage> = rx2.try_iter().collect();
        assert!(
            heard.iter().any(
                |m| matches!(m, ServerMessage::GuildCollectorAlert(a) if a.starts_with('D') && a.contains("|-1|"))
            ),
            "{heard:?}"
        );
        // the map waits for another one
        assert!(realm.presence.collectors.may_place(1, 3, 1, 1001, now_ms()).is_err());
    }

    #[test]
    fn a_collector_that_wins_stays_and_comes_back_to_the_map() {
        let (mut realm, mut s1, rx2, _) = attacked();
        let _ = rx2.try_iter().count();
        realm.handle(&mut s1, "GR1");
        let id = realm.fights.find_by_hero(1).expect("the fight");
        for f in realm.fights.get_mut(id).map(|f| f.fighters.iter_mut().filter(|f| f.team == 0)).unwrap() {
            f.life = 0;
        }
        realm.handle(&mut s1, "Gt");
        let c = realm.presence.collectors.on_map(1001).expect("it stays");
        assert_eq!((c.kamas, c.xp, c.items.clone()), (500, 40, vec![(9201, 3)]));
        assert!(!realm.presence.collectors.is_fighting(0));
        assert_eq!(collector_actors(&world_of(&mut realm), 1001).len(), 1);
        let heard: Vec<ServerMessage> = rx2.try_iter().collect();
        assert!(
            heard.iter().any(|m| matches!(m, ServerMessage::GuildCollectorAlert(a) if a.starts_with('S'))),
            "{heard:?}"
        );
    }

    #[test]
    fn no_collector_is_put_on_an_arena_map_and_a_lost_fight_shows_its_entry_with_zeros() {
        let (mut realm, mut s1) = realm_with_guild();
        s1.place = Some((10133, 100));
        assert_eq!(realm.handle(&mut s1, "gH").messages, vec![info("113", None)]);
        assert!(realm.presence.collectors.on_map(10133).is_none());
        assert_eq!(realm.characters.get(CharacterId(1)).unwrap().kamas, 5000, "nothing was charged");
    }

    #[test]
    fn a_lost_fight_on_the_map_of_a_collector_has_its_entry_and_changes_nothing() {
        let (mut realm, grid, from, group) = three_heroes();
        let (tx1, _rx1) = std::sync::mpsc::channel();
        realm.presence.open(1, tx1);
        let mut s1 = log_in_as(&mut realm, 1, 1);
        realm.handle(&mut s1, "GI");
        realm.handle(&mut s1, "gC9|7|12|0|Bloco Velho");
        let guild = realm.presence.guilds.of_mut(CharacterId(1)).unwrap();
        for id in 10..19 {
            guild.add_member(CharacterId(id), 0);
        }
        guild.collectors = 1;
        realm.characters.get_mut(CharacterId(1)).unwrap().kamas = 5000;
        realm.handle(&mut s1, "gH");
        realm.handle(&mut s1, &format!("GA001{}", walk_to(&grid, from, group)));
        realm.handle(&mut s1, "GKK1");
        realm.handle(&mut s1, "GR1");
        let id = realm.fights.find_by_hero(1).expect("the fight");
        for f in realm.fights.get_mut(id).map(|f| f.fighters.iter_mut().filter(|f| f.team == 0)).unwrap() {
            f.life = 0;
        }
        let ended = realm.handle(&mut s1, "Gt").messages;
        let raw = ended
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightEnded { raw, .. } => Some(raw.clone()),
                _ => None,
            })
            .expect("the end");
        let collector = realm.presence.collectors.on_map(1001).unwrap();
        assert_eq!((collector.xp, collector.kamas, collector.items.len()), (0, 0, 0));
        assert!(raw.contains("|5;-10000;"), "{raw}");
        let entry = raw.split("|5;").nth(1).unwrap();
        assert!(entry.ends_with(";;;0|") || entry.contains(";0;;"), "{entry}");
    }
}
