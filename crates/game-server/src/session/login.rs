//! Ticket, character list, creation and deletion, entering the game, the sheet and the death state of a character.

use super::*;
use crate::conditions;
use crate::items;
use retro_protocol::inventory;

pub(super) fn summary(c: &Character, server: ServerId) -> CharacterSummary {
    CharacterSummary {
        id: c.id,
        name: c.name.clone(),
        level: c.level,
        sprite: figure(c),
        colors: c.colors,
        equipment: String::new(),
        merchant: false,
        server,
        rest: vec!["0".into()],
    }
}

pub(super) fn selected(c: &Character, inventories: &Inventories) -> SelectedCharacter {
    SelectedCharacter {
        id: c.id,
        name: c.name.clone(),
        level: c.level,
        breed: i32::from(c.breed.0),
        gender: c.gender,
        sprite: figure(c),
        colors: c.colors,
        inventory: CarriedItem::write_list(&inventories.of(&c.name)),
    }
}

/// `SL`: the spells the character knows when it enters the game, at level 1 (the starting spells of its class, with
/// their places on the bar). Empty without a spell folder.
pub(super) fn learned(world: &World, c: &Character) -> ServerMessage {
    let spells = c
        .known_spells(&world.spells.classes)
        .iter()
        .map(|s| LearnedSpell { id: s.spell, level: s.level, position: format!("{:x}", s.place) })
        .collect();
    ServerMessage::Spells(spells)
}

/// `SL` after a level-up that teaches class spells (the game sends the whole list again, with the new ones at place
/// 126); None when the levels from `before` teach nothing.
pub(super) fn learned_on_level_up(world: &World, id: CharacterId, before: u32) -> Option<ServerMessage> {
    let c = world.characters.get(id)?;
    let news = world.spells.classes.learned_between(c.breed.0, before, c.level);
    (!news.is_empty()).then(|| learned(world, c))
}

/// The figure of a character on the map: its class and sex, but a ghost (energy 0) has the ghost figure and a dead one
/// (energy `energy::DEAD`) the class with a 3 in place of the sex (spec 41 §23).
pub(super) fn figure(c: &Character) -> SpriteId {
    match c.energy {
        0 => SpriteId(GHOST_FIGURE),
        energy::DEAD => SpriteId(u32::from(c.breed.0) * 10 + 3),
        _ => SpriteId(u32::from(c.breed.0) * 10 + u32::from(c.gender)),
    }
}

/// What a character wears that the map shows, as the game orders it: weapon, hat, cloak, pet, shield. The look of an
/// object is its model, or the model of the object a mimibiote put on it (spec 48 §12b).
pub(super) fn worn_looks(owner: &str, inventories: &Inventories) -> [Option<u32>; 5] {
    let mut looks = [None; 5];
    for item in inventories.of(owner) {
        let slot = match item.position {
            Some(inventory::slot::WEAPON) => 0,
            Some(inventory::slot::HAT) => 1,
            Some(inventory::slot::CAPE) => 2,
            Some(inventory::slot::PET) => 3,
            Some(inventory::slot::SHIELD) => 4,
            _ => continue,
        };
        looks[slot] = Some(crate::mimibiotes::look_of(&item.effects).map_or(item.model, |(_, model)| model));
    }
    looks
}

/// The worn objects of `owner` are told to the map (`Oa`) and kept in the actor the entries show.
pub(super) fn show_worn(world: &mut World, id: CharacterId) {
    let Some(name) = world.characters.get(id).map(|c| c.name.clone()) else { return };
    let text = retro_protocol::map::write_accessories(&worn_looks(&name, world.inventories));
    world.presence.wear(id, &text);
}

/// The walking speed field of a ghost (energy 0): slower than a living character, which has 0.
pub const GHOST_SPEED: i32 = -40;

/// The body of a character as the others on its map see it: its figure, at its cell, with what it wears.
pub(super) fn body(c: &Character, cell: i32, looks: &[Option<u32>]) -> Actor {
    let mut actor = Actor::character(
        c.id.0,
        &c.name,
        c.breed.0,
        c.gender,
        CellId(cell as u16),
        ENTRY_DIRECTION,
        figure(c),
        c.colors,
        looks,
    );
    let standing = &c.standing;
    actor.set_alignment(i64::from(standing.side), i64::from(standing.shown_grade()), standing.shown_dishonor());
    if c.energy == 0 {
        actor.set_speed(GHOST_SPEED);
    }
    actor
}

/// The packets of a character that the game kills by energy (spec 41 §23): the orientation is blocked and its death
/// packet comes; the others on its map see its figure change, except the connection of the character.
pub(super) fn death_messages(world: &World, hero: i64, map: u32, cell: i32) -> Vec<ServerMessage> {
    if let Some(c) = world.characters.get(CharacterId(hero)) {
        let change =
            ServerMessage::MapActors(vec![ActorChange::Change(body(c, cell, &worn_looks(&c.name, world.inventories)))]);
        world.presence.send_to_map(map, world.presence.fight_conn(hero), change);
    }
    vec![ServerMessage::AccountRights("3K".into()), ServerMessage::Dead]
}

/// The packets that tell a character its state when it enters its map (spec 41 §23): the dead one gets the death packets,
/// the ghost the orientation block.
pub(super) fn state_messages(c: &Character) -> Vec<ServerMessage> {
    match c.energy {
        0 => vec![ServerMessage::AccountRights("6bk".into())],
        energy::DEAD => vec![ServerMessage::AccountRights("3K".into()), ServerMessage::Dead],
        _ => Vec::new(),
    }
}

/// What the objects worn by the character add to its sheet: the characteristic effects of each one worn, and the bonus of
/// each set once, by the number of its pieces worn (spec 48 §4).
pub(super) fn worn_bonus(c: &Character, inventories: &Inventories, items: &ItemTable) -> Bonus {
    let mut bonus = Bonus::default();
    let worn: Vec<_> = inventories.of(&c.name).into_iter().filter(|i| i.worn()).collect();
    let mut counted: Vec<u32> = Vec::new();
    for item in &worn {
        bonus += Bonus::of_effects(&item.effects);
        // the weapon worn: the strike reads the sheet of its model and the damage lines of the object
        if item.position == Some(slot::WEAPON) {
            let weapon = items.get(item.model).and_then(|m| {
                m.weapon
                    .map(|sheet| crate::fight::Weapon::of_item(m.kind, &sheet, &item.effects).with_model(item.model))
            });
            bonus += Bonus { weapon, ..Bonus::default() };
        }
        let set = items.get(item.model).map_or(0, |m| m.set);
        if set != 0 && !counted.contains(&set) {
            counted.push(set);
            let pieces = worn.iter().filter(|o| items.get(o.model).is_some_and(|m| m.set == set)).count();
            if let Some(found) = items.sets().get(set) {
                bonus += Bonus::of_pairs(found.bonus(pieces));
            }
        }
    }
    // the class pieces worn on the rings, belt, boots, hat and cape change the character's spells; a spell takes the first
    // change it is given, the pieces read by position. The game reads the text of the model (the object's own text has the
    // value rolled away), spec 50 T227
    for position in slot::RING_LEFT..=slot::CAPE {
        for item in worn.iter().filter(|i| i.position == Some(position)) {
            let mods = items.get(item.model).map_or_else(Vec::new, |m| Bonus::class_mods_of(&m.effects));
            bonus += Bonus { class_mods: mods, ..Bonus::default() };
        }
    }
    // the mount the character rides adds its characteristics (spec 52 §2.5)
    if inventories.mounts().is_riding(&c.name) {
        if let Some(mount) = inventories.mounts().equipped_of(&c.name) {
            let pairs = crate::mounts::stats(mount.color, mount.level);
            bonus += Bonus::of_pairs(&pairs);
        }
    }
    bonus
}

/// The set window (`OS`, spec 48 §7) of one set: the worn models of the set and the bonus of their number, or the
/// removal when none is worn. `None` for a set the table does not know.
pub(super) fn set_window(owner: &str, set: u32, inventories: &Inventories, items: &ItemTable) -> Option<ServerMessage> {
    let found = items.sets().get(set)?;
    let worn: Vec<u32> = inventories.of(owner).into_iter().filter(|i| i.worn()).map(|i| i.model).collect();
    let pieces: Vec<u32> = found.models.iter().copied().filter(|m| worn.contains(m)).collect();
    if pieces.is_empty() {
        return Some(ServerMessage::ItemSet { set, worn: None });
    }
    // the bonus counts the worn objects of the set, as the sheet does
    let count = worn.iter().filter(|m| items.get(**m).is_some_and(|m| m.set == set)).count();
    let mut merged: Vec<(u32, i64)> = Vec::new();
    for (effect, value) in found.bonus(count) {
        match merged.iter_mut().find(|(e, _)| e == effect) {
            Some(entry) => entry.1 += value,
            None => merged.push((*effect, *value)),
        }
    }
    merged.sort_unstable_by_key(|(effect, _)| *effect);
    let effects: Vec<String> =
        merged.iter().map(|(effect, value)| format!("{effect:x}#{:x}#0#0", *value as i32)).collect();
    Some(ServerMessage::ItemSet { set, worn: Some((pieces, effects.join(","))) })
}

/// The `OS` of every set with a piece worn, in the order of the set numbers (sent when the game is entered).
pub(super) fn set_windows(owner: &str, inventories: &Inventories, items: &ItemTable) -> Vec<ServerMessage> {
    items
        .sets()
        .numbers()
        .into_iter()
        .filter_map(|set| set_window(owner, set, inventories, items))
        .filter(|m| matches!(m, ServerMessage::ItemSet { worn: Some(_), .. }))
        .collect()
}

/// What the conditions of the items ask about the character (spec 48 §3).
pub(super) fn facts_of(
    c: &Character,
    worn: &Bonus,
    inventories: &Inventories,
    quests: &crate::quests::QuestBooks,
    jobs: &crate::gather::JobBook,
) -> conditions::Facts {
    let owned = inventories.of(&c.name);
    let (quests_open, quests_done) = quests.states(c.id);
    let quest_steps = quests.open_steps(c.id);
    conditions::Facts {
        level: i64::from(c.level),
        kamas: i64::try_from(c.kamas).unwrap_or(i64::MAX),
        class: i64::from(c.breed.0),
        gender: i64::from(c.gender),
        total: worn.traits,
        jobs: c.jobs.iter().map(|(job, _)| *job).collect(),
        job_levels: jobs.levels(c.id.0),
        owned: owned.iter().map(|i| i.model).collect(),
        quests_open,
        quests_done,
        quest_steps,
    }
}

/// The sheet (`As`) sent when the character enters the map, fights or wears and takes objects: life, action and movement
/// points, its kamas, and the equipment part of each stat.
pub(super) fn sheet(c: &Character, worn: &Bonus) -> Stats {
    let hero = hero_of(c, worn);
    let kamas = i64::try_from(c.kamas).unwrap_or(i64::MAX);
    if let Some(m) = super::combat::morph_stats(c) {
        // the sheet of a full morph: its own points and characteristics, no object counted (strength, vitality, wisdom,
        // chance, agility, intelligence)
        return Stats::minimal((hero.life, hero.max_life), hero.ap, hero.mp, kamas)
            .with_energy(c.energy, energy::MAX_ENERGY)
            .with_points(i64::from(c.capital), i64::from(c.spell_points))
            .with_alignment(&c.standing.sheet())
            .with_base_traits(&[m.strength, m.vitality, m.wisdom, m.chance, m.agility, m.intelligence]);
    }
    Stats::minimal((hero.life, hero.max_life), base_ap(c), START_MP, kamas)
        .with_energy(c.energy, energy::MAX_ENERGY)
        .with_equipment(&worn.equipment())
        // the sheet shows the initiative of the game's formula and the prospecting with a tenth of the chance added (the
        // fights use the prospecting without it)
        .with_initiative_and_prospecting(hero.stats.effect(174), hero.prospecting + hero.stats.effect(123).max(0) / 10)
        .with_points(i64::from(c.capital), i64::from(c.spell_points))
        .with_alignment(&c.standing.sheet())
        .with_base_traits(&c.base_traits.map(i64::from))
}

/// `Ow<used>|<max>`: the weight the character carries (the weight of each model times its quantity, `itens.txt`) and
/// its maximum with the strength the worn objects give.
pub(super) fn pods_of(c: &Character, items: &ItemTable, inventories: &Inventories) -> ServerMessage {
    let used = inventories
        .of(&c.name)
        .iter()
        .map(|i| items.get(i.model).map_or(0, |m| i64::from(m.weight)) * i64::from(i.quantity))
        .sum();
    let strength = worn_bonus(c, inventories, items).traits[0];
    let max = (POD_BASE + 5 * strength).max(POD_BASE) + POD_EXTRA;
    ServerMessage::Pods { used, max }
}

impl Session {
    /// `AB<stat>` (spec 17 §1, spec 42 §3): spends characteristic points on a base stat and answers a new sheet. Vitality
    /// costs one point for one (two for the class 11, spec 41 §3d). The other stats follow the tiers of `custos-capital.txt` (spec 46
    /// §6.21): the cost and the gain of the tier of the stat's base value; without the table, or without the points, or in
    /// a fight, nothing comes back.
    pub(super) fn boost_stat(&mut self, stat: retro_protocol::inventory::BaseStat, world: &mut World) -> Reply {
        let (Some(id), Some(_)) = (self.selected, self.place) else {
            return Reply::default();
        };
        let Some(c) = world.characters.get_mut(id) else {
            return Reply::default();
        };
        let gain = crate::breeds::vitality_gain(c.breed.0);
        if self.fight.is_some() {
            return Reply::default();
        }
        if stat != retro_protocol::inventory::BaseStat::Vitality {
            let slot = usize::from(stat.number() - 10);
            let Some((cost, gain)) = world.boost_costs.step(u32::from(c.breed.0), stat.number(), c.base_traits[slot])
            else {
                return Reply::default();
            };
            if c.capital < cost {
                return Reply::default();
            }
            c.capital -= cost;
            c.base_traits[slot] += gain;
            let c = &*c;
            let worn = worn_bonus(c, world.inventories, world.items);
            return Reply { messages: vec![ServerMessage::Stats(sheet(c, &worn))], close: false };
        }
        if c.capital < crate::formulas::VITALITY_COST {
            return Reply::default();
        }
        c.capital -= crate::formulas::VITALITY_COST;
        c.vitality += gain as u32;
        // the life now rises with the life at most, as the game's boost does
        c.life = c.life.map(|life| life + gain);
        let c = &*c;
        let worn = worn_bonus(c, world.inventories, world.items);
        Reply { messages: vec![ServerMessage::Stats(sheet(c, &worn))], close: false }
    }

    /// `SB<spell>` (spec 17 §1, spec 41 §4l): raises a known spell one level for as many spell points as its level (at most
    /// level 6) and answers `SUK<spell>~<level>` and a new sheet; `SUE` when it is not known, is at the top or the points
    /// fall short or the character level is below the one the next grade asks for (`feiticos-nivel.txt`). Nothing in a
    /// fight.
    pub(super) fn boost_spell(&mut self, spell: u32, world: &mut World) -> Reply {
        let (Some(id), Some(_)) = (self.selected, self.place) else {
            return Reply::default();
        };
        let refused = Reply { messages: vec![ServerMessage::SpellUpgradeRefused], close: false };
        let Some(c) = world.characters.get_mut(id) else {
            return Reply::default();
        };
        if self.fight.is_some() {
            return Reply::default();
        }
        let known = c.known_spells(&world.spells.classes);
        let Some(level) = known.iter().find(|k| k.spell == spell).map(|k| k.level) else {
            return refused;
        };
        if level >= 6
            || c.spell_points < u32::from(level)
            || c.level < world.spells.table.required_level(spell, level + 1)
        {
            return refused;
        }
        c.spell_points -= u32::from(level);
        c.spell_levels.retain(|(s, _)| *s != spell);
        c.spell_levels.push((spell, level + 1));
        let c = &*c;
        let worn = worn_bonus(c, world.inventories, world.items);
        Reply {
            messages: vec![
                ServerMessage::SpellUpgraded { spell, level: level + 1 },
                ServerMessage::Stats(sheet(c, &worn)),
            ],
            close: false,
        }
    }

    /// The list of the account's characters, the answer to `AL` and to a creation or deletion.
    pub(super) fn list(&self, characters: &Characters, account: &str) -> ServerMessage {
        ServerMessage::CharacterList {
            subscription_ms: 0,
            characters: characters.of_account(account).map(|c| summary(c, self.server)).collect(),
        }
    }

    /// A line of the account that does not read: a creation or a deletion gets its refusal (the client waits for one),
    /// anything else gets no answer.
    pub(super) fn unread(&self, line: &str) -> Reply {
        if self.account.is_none() {
            return Reply::default();
        }
        if line.starts_with("AA") {
            return Reply { messages: vec![ServerMessage::CreationRefused(CreationRefusal::Failed)], close: false };
        }
        if line.starts_with("AD") {
            return Reply { messages: vec![ServerMessage::DeletionRefused], close: false };
        }
        Reply::default()
    }

    /// `AA`: adds the character to the account and answers `AAK` with the list; a refusal is `AAE` with its reason.
    /// Refused as a general failure once a character is chosen: the creation belongs to the list before the choice.
    pub(super) fn create(
        &mut self,
        account: &str,
        name: &str,
        breed: BreedId,
        gender: Gender,
        colors: [Color; 3],
        world: &mut World,
    ) -> Reply {
        if self.selected.is_some() {
            return Reply { messages: vec![ServerMessage::CreationRefused(CreationRefusal::Failed)], close: false };
        }
        match world.characters.create(account, name, breed, gender, colors) {
            Ok(_) => Reply {
                messages: vec![ServerMessage::CreationAccepted, self.list(world.characters, account)],
                close: false,
            },
            Err(reason) => Reply { messages: vec![ServerMessage::CreationRefused(reason)], close: false },
        }
    }

    /// `AD<id>|<answer>`: removes the character and answers with the list; `ADE` when it cannot be removed. The answer
    /// is read from level 20: the character goes only when it equals the answer the account keeps (spec 41 §3). Refused once a
    /// character is chosen, and while the character is in the game on another connection. Ids are permanent: no other
    /// character, job, zaap or object changes.
    pub(super) fn delete(&mut self, account: &str, id: CharacterId, answer: &str, world: &mut World) -> Reply {
        let name = world.characters.get(id).map(|c| c.name.clone());
        // the answer to the secret question, as the account keeps it (the client sends the spaces as `%20`)
        let answered = world
            .characters
            .account_secrets(account)
            .is_some_and(|(kept, _)| !kept.is_empty() && answer == kept.replace(' ', "%20"));
        if self.selected.is_some()
            || world.presence.is_playing(id)
            || !world.characters.delete_answered(account, id, world.places, answered)
        {
            return Reply { messages: vec![ServerMessage::DeletionRefused], close: false };
        }
        // what the deleted character had goes with it; nothing of the others is renumbered (ids are permanent)
        world.known_zaaps.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
        world.gathering.jobs.forget(id.0);
        if let Some(name) = name {
            world.inventories.remove_owner(&name);
        }
        Reply { messages: vec![self.list(world.characters, account)], close: false }
    }

    /// `Od<object>|<quantity>` (the client's destruction): takes `quantity` of an object of the bag out of the character's
    /// list (the object goes when none is left). Refused (`OdE`) when the object is not the character's, is worn, the
    /// quantity is 0, or the character is in a fight. Answers with `OR` or `OQ`, then the sheet and the pods.
    pub(super) fn destroy_item(&mut self, id: u32, quantity: u32, world: &mut World) -> Reply {
        let refused = Reply { messages: vec![ServerMessage::ItemDestroyRefused], close: false };
        let Some(cid) = self.selected else {
            return refused;
        };
        let Some(owner) = world.characters.get(cid).map(|c| c.name.clone()) else {
            return refused;
        };
        if self.fight.is_some() || quantity == 0 {
            return refused;
        }
        let Some(object) = world.inventories.of(&owner).into_iter().find(|i| i.id == id) else {
            return refused;
        };
        if object.position.is_some() {
            return refused;
        }
        let Some(left) = world.inventories.take(&owner, id, quantity) else {
            return refused;
        };
        let mut messages = vec![if left == 0 {
            ServerMessage::ItemRemoved(id)
        } else {
            ServerMessage::ItemQuantity { id, quantity: left }
        }];
        if let Some(c) = world.characters.get(cid) {
            messages.push(ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories, world.items))));
            messages.push(pods_of(c, world.items, world.inventories));
        }
        crate::persist::save(world);
        Reply { messages, close: false }
    }

    /// `OU<object>` (the client's use of a consumable on itself): the life effect (110) of a bag object gives the character
    /// that many life points (at most up to its life at most), one object is spent, and the server answers with the object
    /// change, the sheet and the notice `Im01;<points>`. Nothing is answered, and nothing is spent, when the object is not in
    /// the bag, has no life effect, the character is in a fight, or its life is already full (as the game does).
    pub(super) fn use_item(&mut self, id: u32, world: &mut World) -> Reply {
        let (Some(cid), None) = (self.selected, self.fight) else { return Reply::default() };
        let Some(owner) = world.characters.get(cid).map(|c| c.name.clone()) else { return Reply::default() };
        let Some(object) = world.inventories.of(&owner).into_iter().find(|i| i.id == id && i.position.is_none()) else {
            return Reply::default();
        };
        let sets_prism = world
            .presence
            .catalog
            .object_actions
            .get(&object.model)
            .is_some_and(|actions| actions.iter().any(|a| a.kind == super::prism::PLACE_ACTION));
        if sets_prism {
            return self.prism_place(id, object.model, world);
        }
        let recalls = world
            .presence
            .catalog
            .object_actions
            .get(&object.model)
            .is_some_and(|actions| actions.iter().any(|a| a.kind == super::prism::RECALL_ACTION));
        if recalls {
            return self.prism_recall(id, world);
        }
        // an object with rows in the table of object actions does what they say (`acoes-objeto.txt`)
        if let Some(reply) = self.object_action(id, object.model, world) {
            return reply;
        }
        // an effect: `<code>#<min>#<max>#...` (hex); a fixed value when the maximum is 0, else a roll between them
        let effect = |code: i64| {
            object.effects.split(',').find_map(|e| {
                let mut f = e.split('#');
                (i64::from_str_radix(f.next()?, 16).ok()? == code).then_some(())?;
                let min = i64::from_str_radix(f.next()?, 16).ok()?;
                Some((min, f.next().and_then(|m| i64::from_str_radix(m, 16).ok()).unwrap_or(0)))
            })
        };
        if let Some((min, max)) = effect(139) {
            return self.use_energy_item(cid, id, (min, max), world);
        }
        let Some((min, max)) = effect(110) else {
            return Reply::default();
        };
        let Some(max_life) =
            world.characters.get(cid).map(|c| hero_of(c, &worn_bonus(c, world.inventories, world.items)).max_life)
        else {
            return Reply::default();
        };
        world.characters.regain_life(cid, max_life, world.clock_ms);
        let life = world.characters.get(cid).map_or(max_life, |c| c.life.unwrap_or(max_life).min(max_life));
        if life >= max_life {
            return Reply::default();
        }
        let mut rng = crate::item_roll::ItemRng::seeded(world.clock_ms ^ u64::from(id));
        let roll = if max > min { rng.range(min, max) } else { min };
        let points = roll.min(max_life - life);
        world.characters.set_life(cid, life + points);
        let Some(left) = world.inventories.take(&owner, id, 1) else { return Reply::default() };
        let mut messages = vec![if left == 0 {
            ServerMessage::ItemRemoved(id)
        } else {
            ServerMessage::ItemQuantity { id, quantity: left }
        }];
        if let Some(c) = world.characters.get(cid) {
            messages.push(ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories, world.items))));
            messages.push(pods_of(c, world.items, world.inventories));
        }
        messages.push(ServerMessage::Info { code: "01".into(), params: Some(points.to_string()) });
        crate::persist::save(world);
        Reply { messages, close: false }
    }

    /// The energy effect (139) of a consumable (spec 41 §15, item 7): the energy rises by the value of the effect, at most
    /// to the maximum, one object is spent, and the server answers with the object change, the sheet and `Im07;<value>`.
    /// Nothing is answered, and nothing is spent, when the energy is already full.
    fn use_energy_item(&mut self, cid: CharacterId, id: u32, (min, max): (i64, i64), world: &mut World) -> Reply {
        let Some((owner, energy)) = world.characters.get(cid).map(|c| (c.name.clone(), c.energy)) else {
            return Reply::default();
        };
        if energy == energy::MAX_ENERGY {
            return Reply::default();
        }
        let mut rng = crate::item_roll::ItemRng::seeded(world.clock_ms ^ u64::from(id));
        let value = if max > min { rng.range(min, max) } else { min };
        let Some(left) = world.inventories.take(&owner, id, 1) else { return Reply::default() };
        world.characters.set_energy(cid, energy::raised(energy, value));
        let mut messages = vec![if left == 0 {
            ServerMessage::ItemRemoved(id)
        } else {
            ServerMessage::ItemQuantity { id, quantity: left }
        }];
        if let Some(c) = world.characters.get(cid) {
            messages.push(ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories, world.items))));
            messages.push(pods_of(c, world.items, world.inventories));
        }
        messages.push(ServerMessage::Info { code: "07".into(), params: Some(value.to_string()) });
        crate::persist::save(world);
        Reply { messages, close: false }
    }

    /// `OM<object>|<position>` (the client's move): wears the object at the position, or takes it to the bag (-1). The
    /// rules are those of spec 48 §2, in the order the game checks them: the type takes the position (else nothing is
    /// answered), the conditions of the model hold (else `Im119|44;<model>`), a weapon and a shield do not go together
    /// when the weapon takes two hands (the piece worn is taken off and `Im119|44` says so), the level is enough (else
    /// `OAEL`), and no second object of the same model is worn when the model is of a set or a dofus (nothing is
    /// answered). What wore the position before goes to the bag, and the server says so with its own `OM`. A started
    /// fight and an open trade leave the request unanswered; the placement phase still allows the move. The quantity
    /// of the client is not used: a worn object is one object. The objects are written to their file.
    pub(super) fn move_item(&mut self, id: u32, position: i32, world: &mut World) -> Reply {
        let Some(c) = self.selected.and_then(|s| world.characters.get(s)) else {
            return Reply::default();
        };
        let (owner, level) = (c.name.clone(), c.level);
        let facts = facts_of(
            c,
            &worn_bonus(c, world.inventories, world.items),
            world.inventories,
            world.quest_books,
            &world.gathering.jobs,
        );
        let Some(current) = world.inventories.of(&owner).into_iter().find(|i| i.id == id) else {
            return Reply::default();
        };
        if position == i32::from(inventory::slot::PET) && self.fight.is_none() {
            if let Some(reply) = self.feed_pet(&current, world, pet::now(world)) {
                return reply;
            }
        }
        let wanted: Option<u8> = match position {
            -1 => None,
            p => match u8::try_from(p) {
                Ok(p) => Some(p),
                Err(_) => return Reply::default(),
            },
        };
        // Placement still allows the move. A started fight, and an open trade, do not (spec 48 §2).
        let started = self.fight.and_then(|id| world.fights.get(id)).is_some_and(|fight| fight.started);
        let trading = self.link.is_some_and(|conn| world.presence.trades.is_open(conn));
        let model = world.items.get(current.model);
        if started || trading || (wanted.is_some() && model.is_none_or(|m| !m.positions.contains(&wanted.unwrap_or(0))))
        {
            return Reply::default();
        }
        let refuse = |messages: Vec<ServerMessage>| Reply { messages, close: false };
        let info = |params: Option<String>| ServerMessage::Info { code: "119|44".into(), params };
        if model.is_some_and(|m| !conditions::holds(&m.conditions, &facts)) {
            return refuse(vec![info(Some(current.model.to_string()))]);
        }
        if let Some(model) = model {
            let two_handed_of = |worn: u32| {
                world
                    .inventories
                    .of(&owner)
                    .iter()
                    .find(|i| i.id == worn)
                    .and_then(|i| world.items.get(i.model))
                    .is_some_and(|m| m.two_handed)
            };
            let take_off = |world: &mut World, worn: u32| {
                world.inventories.set_position(&owner, worn, None);
                let mut messages = vec![ServerMessage::ItemMoved { id: worn, position: None }];
                if let Some(c) = self.selected.and_then(|s| world.characters.get(s)) {
                    messages.push(ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories, world.items))));
                    messages.push(pods_of(c, world.items, world.inventories));
                }
                messages.push(info(None));
                messages
            };
            let weapon = world.inventories.worn_at(&owner, inventory::slot::WEAPON).first().copied();
            let shield = world.inventories.worn_at(&owner, inventory::slot::SHIELD).first().copied();
            if wanted == Some(inventory::slot::SHIELD) {
                if let Some(weapon) = weapon.filter(|w| two_handed_of(*w)) {
                    let messages = take_off(world, weapon);
                    return refuse(messages);
                }
            } else if wanted == Some(inventory::slot::WEAPON) && model.two_handed {
                if let Some(shield) = shield {
                    let messages = take_off(world, shield);
                    return refuse(messages);
                }
            }
            if model.level > level {
                return refuse(vec![ServerMessage::Unknown("OAEL".into())]);
            }
            let one_of_a_kind = model.set != 0 || model.kind == items::DOFUS_TYPE;
            if wanted.is_some()
                && one_of_a_kind
                && world.inventories.of(&owner).iter().any(|i| i.worn() && i.model == current.model)
            {
                return Reply::default();
            }
        }
        let mut messages = Vec::new();
        if wanted == Some(inventory::slot::PET) {
            messages.extend(mount::dismount(world, &owner));
        }
        if let Some(p) = wanted {
            for other in world.inventories.worn_at(&owner, p).into_iter().filter(|other| *other != id) {
                let other_model = world.inventories.of(&owner).iter().find(|i| i.id == other).map(|i| i.model);
                world.inventories.set_position(&owner, other, None);
                messages.push(ServerMessage::ItemMoved { id: other, position: None });
                let other_set = other_model.and_then(|m| world.items.get(m)).map_or(0, |m| m.set);
                messages.extend(set_window(&owner, other_set, world.inventories, world.items));
            }
        }
        world.inventories.set_position(&owner, id, wanted);
        messages.push(ServerMessage::ItemMoved { id, position: wanted });
        if let Some(c) = self.selected.and_then(|s| world.characters.get(s)) {
            messages.push(ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories, world.items))));
            messages.push(pods_of(c, world.items, world.inventories));
        }
        let set = world.items.get(current.model).map_or(0, |m| m.set);
        messages.extend(set_window(&owner, set, world.inventories, world.items));
        crate::persist::save(world);
        if self.fight.is_none() {
            if let Some(id) = self.selected {
                show_worn(world, id);
            }
        }
        Reply { messages, close: false }
    }

    /// `GC1`: the game is created for the chosen character; the answer names the map with its date and key. The place
    /// is the one of its last walk, else the line's, else the start. A map that is not in the pack gets no answer.
    pub(super) fn create_game(&mut self, world: &World) -> Reply {
        let Some(id) = self.selected else {
            return Reply::default();
        };
        let Some(c) = world.characters.get(id) else {
            return Reply::default();
        };
        let stored = world.places.lock().unwrap_or_else(|p| p.into_inner()).get(&id).copied();
        let (map, cell) = stored.or(c.place).unwrap_or_else(|| world.start_of(id));
        let Some(entry) = world.maps.get(map) else {
            return Reply::default();
        };
        self.place = Some((map, cell));
        self.direction = ENTRY_DIRECTION;
        self.grid = world.maps.grid(map);
        self.pending = None;
        let mut messages = vec![
            ServerMessage::GameCreated { state: 1, name: c.name.clone() },
            ServerMessage::MapData {
                map: MapId(map),
                data: MapDate(entry.date.clone()),
                key: MapKey(entry.key.clone()),
            },
        ];
        messages.append(&mut self.pet_notices);
        messages.extend(self.guild_welcome(world));
        Reply { messages, close: false }
    }

    /// `F`: a dead character (energy `-1`) asks to become a ghost, and so does a ghost again (spec 41 §23). With energy left
    /// the request is ignored. The ghost gets its figure and the orientation block; the others on the map see the figure.
    pub(super) fn release(&mut self, world: &mut World) -> Reply {
        let (Some(id), Some((_, cell))) = (self.selected, self.place) else {
            return Reply::default();
        };
        if world.characters.get(id).is_none_or(|c| c.energy > 0) {
            return Reply::default();
        }
        world.characters.set_energy(id, 0);
        self.state_changed(id, cell, world)
    }

    /// The character `id` is a ghost, and the state of it goes to its connection and to the others on its map.
    pub(super) fn state_changed(&mut self, id: CharacterId, cell: i32, world: &World) -> Reply {
        let Some(c) = world.characters.get(id) else {
            return Reply::default();
        };
        // a ghost is told where the phoenix statues are, and the one that is back is told there are none
        let statues = if c.energy == 0 { energy::PHOENIX_LIST } else { "" };
        let messages = vec![
            ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories, world.items))),
            ServerMessage::PhoenixList(statues.to_owned()),
            ServerMessage::AccountRights("6bk".into()),
        ];
        if let Some(conn) = self.link {
            world.presence.send_to_others(
                conn,
                ServerMessage::MapActors(vec![ActorChange::Change(body(
                    c,
                    cell,
                    &worn_looks(&c.name, world.inventories),
                ))]),
            );
        }
        Reply { messages, close: false }
    }

    /// The phoenix statue brings a ghost back (spec 41 §23): its energy goes to the revive value and its life to one, and
    /// its figure is the one of a living character. Nothing for a character that is not a ghost.
    pub(super) fn resurrect(&mut self, id: CharacterId, world: &mut World) -> Reply {
        let Some((_, cell)) = self.place else {
            return Reply::default();
        };
        if world.characters.get(id).is_none_or(|c| c.energy != 0) {
            return Reply::default();
        }
        world.characters.set_energy(id, REVIVE_ENERGY);
        world.characters.set_life(id, 1);
        world.characters.start_regen(id, world.clock_ms);
        self.state_changed(id, cell, world)
    }

    /// The sit emote (spec 41 §15b): the character sits, or stands when it already sits. What the old way earned is
    /// counted first; the character gets `ILF` with the points when there are some, then `ILS` with the new interval.
    pub(super) fn sit(&mut self, world: &mut World) -> Reply {
        let (Some(me), None) = (self.selected, self.fight) else { return Reply::default() };
        let Some(max) =
            world.characters.get(me).map(|c| hero_of(c, &worn_bonus(c, world.inventories, world.items)).max_life)
        else {
            return Reply::default();
        };
        let sitting = !world.characters.regen_of(me).is_some_and(|r| r.sitting);
        let Some((gained, interval)) = world.characters.set_sitting(me, sitting, max, world.clock_ms) else {
            return Reply::default();
        };
        let mut messages = Vec::new();
        if gained >= 1 {
            messages.push(ServerMessage::LifeRegained(u32::try_from(gained).unwrap_or(u32::MAX)));
        }
        messages.push(ServerMessage::LifeRegenInterval(u32::try_from(interval).unwrap_or(u32::MAX)));
        let echo = ServerMessage::EmoteUsed { actor: me.0, emote: u32::from(sitting) };
        // spec 41 §15b: the emote echo `eUK<id>|<emote>` also goes to the others on the map
        if let Some(conn) = self.link {
            world.presence.send_to_others(conn, echo.clone());
        }
        messages.push(echo);
        Reply { messages, close: false }
    }

    /// The ticket works once: it is taken out of the store whatever the answer. It must be for this server.
    pub(super) fn ticket(&mut self, text: &str, tickets: &mut TicketStore) -> Reply {
        let refused = Reply { messages: vec![ServerMessage::TicketRefused], close: true };
        if self.account.is_some() {
            return refused;
        }
        match tickets.take(text) {
            Some(grant) if grant.server == self.server => {
                self.account = Some(grant.account);
                Reply { messages: vec![ServerMessage::TicketAccepted("0".into())], close: false }
            }
            _ => refused,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::effect;
    use crate::session::test_support::*;

    use retro_protocol::ids::{BreedId, Color};

    #[test]
    fn greeting_is_game_hello() {
        assert_eq!(Session::new(SERVER).greeting(), ServerMessage::GameHello);
    }

    #[test]
    fn a_worn_object_and_a_quantity_of_none_are_not_sold() {
        let (mut realm, mut s) = shop_realm(0);
        realm.handle(&mut s, "ER0|-1");
        let id = realm.inventories.give("Bow", 9101, 1, "");
        realm.inventories.set_position("Bow", id, Some(1));
        assert_eq!(realm.handle(&mut s, &format!("ES{id}|1")).messages, vec![ServerMessage::SellRefused], "worn");
        realm.inventories.set_position("Bow", id, None);
        assert_eq!(realm.handle(&mut s, &format!("ES{id}|0")).messages, vec![ServerMessage::SellRefused], "none");
        assert_eq!(realm.characters.named("Bow").unwrap().kamas, 0);
    }

    #[test]
    fn entering_the_game_sends_the_starting_spells_of_the_class_at_level_1_with_their_places() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        // invented spells: class 2 (Bow) starts with 9001 on place 1 and 9002 on place 2; class 3 has 9003
        let classes = crate::spells::ClassSpells::parse("2:9001:1:1\n2:9002:1:2\n3:9003:1:1\n").unwrap();
        realm.spells = crate::spells::Spells { table: crate::spells::SpellTable::default(), classes };
        let mut s = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut s, &format!("AT{ticket}"));
        let entered = realm.handle(&mut s, "AS1").messages;
        let [_, _, ServerMessage::ChatChannels { .. }, ServerMessage::Pods { .. }, ServerMessage::Spells(known), ServerMessage::LifeRegenInterval(2000)] =
            &entered[..]
        else {
            panic!("{entered:?}")
        };
        let got: Vec<(u32, u8, &str)> = known.iter().map(|k| (k.id, k.level, k.position.as_str())).collect();
        assert_eq!(got, vec![(9001, 1, "1"), (9002, 1, "2")]);
    }

    #[test]
    fn figure_and_list_follow_class_and_gender() {
        // our rule, as the client draws it: class times ten, plus one for the female
        let male = Character {
            id: CharacterId(1),
            account: "conta".into(),
            name: "Bow".into(),
            breed: BreedId(9),
            gender: 0,
            level: 1,
            colors: [Color(Some(1)), Color(Some(2)), Color::NONE],
            place: None,
            life: None,
            xp: None,
            kamas: 0,
            capital: 0,
            spell_points: 0,
            vitality: 0,
            base_traits: [0; 6],
            spell_levels: Vec::new(),
            energy: energy::MAX_ENERGY,
            save_point: None,
            group: -1,
            mount_share: 0,
            standing: Default::default(),
            full_morph: None,
            jobs: Vec::new(),
        };
        let female = Character { gender: 1, ..male.clone() };
        assert_eq!(figure(&male), SpriteId(90));
        assert_eq!(figure(&female), SpriteId(91));
        let listed = summary(&female, SERVER);
        assert_eq!((listed.sprite, listed.colors[0]), (SpriteId(91), Color(Some(1))));
        assert_eq!(selected(&female, &Inventories::default()).sprite, SpriteId(91));
    }

    #[test]
    fn a_ghost_walks_slower_than_a_living_character() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        let id = realm.characters.named("Bow").unwrap().id;
        let speed = |realm: &Realm| {
            let c = realm.characters.get(id).unwrap();
            let fields = body(c, 100, &[None; 5]).fields;
            fields[fields.len() - 4].clone()
        };
        assert_eq!(speed(&realm), "0");
        realm.characters.set_energy(id, 0);
        assert_eq!(speed(&realm), "-40");
        realm.characters.set_energy(id, REVIVE_ENERGY);
        assert_eq!(speed(&realm), "0");
    }

    #[test]
    fn destroying_takes_the_quantity_and_refuses_worn_or_strangers_and_pods_follow_weight_and_strength() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\nconta:Rookie:2:0:2:-1:-1:-1\n");
        realm.items = ItemTable::parse(&format!("{ITEMS}9005:16:1:2:10:6:{:x}#3#0#0#0\n", effect::STRENGTH)).unwrap();
        let potion = realm.inventories.give("Bow", 9002, 5, "");
        let hat = realm.inventories.give("Bow", 9001, 1, "");
        let belt = realm.inventories.give("Bow", 9005, 1, &format!("{:x}#3#0#0#0", effect::STRENGTH));
        let other = realm.inventories.give("Rookie", 9002, 1, "");
        let mut s = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut s, &format!("AT{ticket}"));
        realm.handle(&mut s, "AS1");
        let said = |realm: &mut Realm, s: &mut Session, line: &str| {
            realm
                .handle(s, line)
                .messages
                .into_iter()
                .filter(|m| !matches!(m, ServerMessage::Stats(_)))
                .collect::<Vec<_>>()
        };
        // weights: the hat 2, the belt 2, the potion 5; five potions and the two others weigh 29 at the start
        assert_eq!(
            said(&mut realm, &mut s, &format!("Od{potion}|2")),
            vec![ServerMessage::ItemQuantity { id: potion, quantity: 3 }, ServerMessage::Pods { used: 19, max: 10000 }],
            "two of five potions go, the rest stays and the weight drops by ten"
        );
        assert_eq!(
            said(&mut realm, &mut s, &format!("Od{potion}|9")),
            vec![ServerMessage::ItemRemoved(potion), ServerMessage::Pods { used: 4, max: 10000 }],
            "more than there is takes them all: the object goes"
        );
        assert!(
            said(&mut realm, &mut s, &format!("OM{belt}|6")).contains(&ServerMessage::Pods { used: 4, max: 10015 }),
            "the belt gives 3 strength: 5 pods each, on the 1000 and the 9000 of the game"
        );
        assert_eq!(said(&mut realm, &mut s, &format!("Od{belt}|1")), vec![ServerMessage::ItemDestroyRefused], "worn");
        assert_eq!(
            said(&mut realm, &mut s, &format!("Od{other}|1")),
            vec![ServerMessage::ItemDestroyRefused],
            "not Bow's"
        );
        assert_eq!(
            said(&mut realm, &mut s, &format!("Od{hat}|0")),
            vec![ServerMessage::ItemDestroyRefused],
            "no quantity"
        );
        assert_eq!(said(&mut realm, &mut s, "Od999|1"), vec![ServerMessage::ItemDestroyRefused], "no such object");
        assert_eq!(realm.inventories.of("Bow").len(), 2, "the hat and the belt stay");
    }

    #[test]
    fn worn_objects_change_the_sheet_and_the_new_sheet_follows_each_move() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        let hat_model = 9004;
        realm.items = ItemTable::parse(&format!(
            "9004:16:1:2:10:6:{:x}#14#0#0#0,{:x}#3#0#0#0,{:x}#2#0#0#0,{:x}#3#0#0#0\n",
            effect::LIFE,
            effect::AP,
            effect::STRENGTH,
            effect::VITALITY
        ))
        .unwrap();
        let hat = realm.inventories.give(
            "Bow",
            hat_model,
            1,
            &format!(
                "{:x}#14#0#0#0,{:x}#3#0#0#0,{:x}#2#0#0#0,{:x}#3#0#0#0",
                effect::LIFE,
                effect::AP,
                effect::STRENGTH,
                effect::VITALITY
            ),
        );
        let mut s = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut s, &format!("AT{ticket}"));
        realm.handle(&mut s, "AS1");
        let sheet_of = |messages: &[ServerMessage]| -> Stats {
            let found: Vec<&Stats> = messages
                .iter()
                .filter_map(|m| match m {
                    ServerMessage::Stats(st) => Some(st),
                    _ => None,
                })
                .collect();
            assert_eq!(found.len(), 1, "one As after OM: {messages:?}");
            found[0].clone()
        };
        let base_life = 50 + 5 * (5 - 1);
        let wear = realm.handle(&mut s, &format!("OM{hat}|6")).messages;
        assert!(matches!(wear.first(), Some(ServerMessage::ItemMoved { .. })), "the move comes first: {wear:?}");
        let worn = sheet_of(&wear);
        assert_eq!(worn.life().map(|(_, max)| max), Some(base_life + 20 + 3), "life and vitality of the hat");
        assert_eq!(worn.ap().map(|a| a.value()), Some(START_AP + 3));
        assert_eq!(worn.traits()[0].equipment, 2, "strength is the first trait");
        let off = realm.handle(&mut s, &format!("OM{hat}|-1")).messages;
        let bare = sheet_of(&off);
        assert_eq!(bare.life().map(|(_, max)| max), Some(base_life));
        assert_eq!(bare.ap().map(|a| a.value()), Some(START_AP));
        assert_eq!(bare.traits()[0].value(), 0);
    }

    #[test]
    fn the_174_reward_item_8536_is_worn_on_position_3_and_leaves_the_sheet_unchanged() {
        // Spec 31 §3: the data-pack line of model 8536 is `8536:10:1:1:1:3:e1#1#0#0#0d0+1` (type 10, level 1,
        // position 3 = belt). Spec 48 §1: only the listed characteristic effects change the sheet, and the id
        // 0xe1 (225) is not one of them; so wearing it is accepted but adds nothing to the sheet.
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        realm.items = ItemTable::parse("8536:10:1:1:1:3:e1#1#0#0#0d0+1\n").unwrap();
        let reward = realm.inventories.give("Bow", 8536, 1, "e1#1#0#0#0d0+1");
        let mut s = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut s, &format!("AT{ticket}"));
        realm.handle(&mut s, "AS1");
        let sheets = |messages: &[ServerMessage]| -> Vec<Stats> {
            messages
                .iter()
                .filter_map(|m| match m {
                    ServerMessage::Stats(st) => Some(st.clone()),
                    _ => None,
                })
                .collect()
        };
        let wear = realm.handle(&mut s, &format!("OM{reward}|3")).messages;
        assert!(matches!(wear.first(), Some(ServerMessage::ItemMoved { .. })), "the move comes first: {wear:?}");
        let worn = sheets(&wear);
        assert_eq!(worn.len(), 1, "one As after OM: {wear:?}");
        let off = sheets(&realm.handle(&mut s, &format!("OM{reward}|-1")).messages);
        assert_eq!(off.len(), 1, "one As after taking it off");
        assert_eq!(worn[0], off[0], "effect 0xe1 is not a sheet characteristic (spec 48 §1): the sheet is the same");
    }

    #[test]
    fn selection_lists_the_objects_and_wearing_follows_the_type_and_the_level() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\nconta:Rookie:2:0:2:-1:-1:-1\n");
        realm.items = ItemTable::parse(ITEMS).unwrap();
        let hat = realm.inventories.give("Bow", 9001, 1, "1f#0#0#0");
        let sword = realm.inventories.give("Bow", 9002, 1, "");
        let novice_sword = realm.inventories.give("Rookie", 9002, 1, "");
        let mut s = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut s, &format!("AT{ticket}"));
        let ask = realm.handle(&mut s, "AS1").messages;
        let [ServerMessage::MountExperienceShare(0), ServerMessage::SelectedCharacter(chosen), ServerMessage::ChatChannels { .. }, ServerMessage::Pods { .. }, ServerMessage::Spells(_), ServerMessage::LifeRegenInterval(2000)] =
            &ask[..]
        else {
            panic!("expected ASK, got {ask:?}")
        };
        assert_eq!(chosen.inventory, CarriedItem::write_list(&realm.inventories.of("Bow")));
        assert_eq!(chosen.inventory.matches(';').count(), 2);

        // The sheet that follows a move is checked in the next test; here only the item messages count.
        let moved = |realm: &mut Realm, s: &mut Session, line: &str| {
            realm
                .handle(s, line)
                .messages
                .into_iter()
                .filter(|m| !matches!(m, ServerMessage::Stats(_) | ServerMessage::Pods { .. }))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            moved(&mut realm, &mut s, &format!("OM{hat}|6")),
            vec![ServerMessage::ItemMoved { id: hat, position: Some(6) }],
            "a hat is worn on the hat place"
        );
        assert_eq!(
            moved(&mut realm, &mut s, &format!("OM{hat}|1")),
            Vec::<ServerMessage>::new(),
            "a hat is not a weapon: the game answers nothing"
        );
        assert_eq!(
            moved(&mut realm, &mut s, &format!("OM{sword}|6")),
            Vec::<ServerMessage>::new(),
            "a sword is not a hat: the game answers nothing, the sword stays in the bag"
        );
        assert_eq!(
            moved(&mut realm, &mut s, &format!("OM{sword}|1")),
            vec![ServerMessage::ItemMoved { id: sword, position: Some(1) }]
        );
        let second_hat = realm.inventories.give("Bow", 9001, 1, "");
        assert_eq!(
            moved(&mut realm, &mut s, &format!("OM{second_hat}|6")),
            vec![
                ServerMessage::ItemMoved { id: hat, position: None },
                ServerMessage::ItemMoved { id: second_hat, position: Some(6) },
            ],
            "the hat that wore the place goes to the bag, and the server says so"
        );
        assert_eq!(
            moved(&mut realm, &mut s, &format!("OM{second_hat}|-1")),
            vec![ServerMessage::ItemMoved { id: second_hat, position: None }]
        );
        assert!(realm.handle(&mut s, "OM999|1").messages.is_empty(), "an object of another character is unknown here");
        assert!(
            realm.handle(&mut s, &format!("OM{hat}|99")).messages.is_empty(),
            "a position the type does not take is refused"
        );

        let mut novice = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut novice, &format!("AT{ticket}"));
        realm.handle(&mut novice, "AS2");
        assert_eq!(
            realm.handle(&mut novice, &format!("OM{novice_sword}|1")).messages,
            vec![ServerMessage::Unknown("OAEL".into())],
            "level 2 is too low for the level 3 sword: the game says OAEL"
        );
    }

    /// Invented models for the equip rules: a hat with conditions, two swords (one of two hands), a shield, a set ring.
    const RULE_ITEMS: &str =
        "9101:16:1:1:1:6:1f#0#0#0\n9102:6:1:1:1:1:\n9103:6:1:1:1:1:\n9104:82:1:1:1:15:\n9105:9:1:1:1:2,4:\n";
    const RULES: &str = "9101:0:0:PL>9|PO=9105\n9103:0:1:\n9105:7:0:\n";

    fn rule_realm() -> (Realm, Session) {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        realm.items = ItemTable::parse(RULE_ITEMS).unwrap().with_rules(RULES).unwrap();
        let mut s = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut s, &format!("AT{ticket}"));
        realm.handle(&mut s, "AS1");
        (realm, s)
    }

    fn item_messages(realm: &mut Realm, s: &mut Session, line: &str) -> Vec<ServerMessage> {
        realm
            .handle(s, line)
            .messages
            .into_iter()
            .filter(|m| !matches!(m, ServerMessage::Stats(_) | ServerMessage::Pods { .. }))
            .collect()
    }

    #[test]
    fn the_conditions_of_the_model_refuse_wearing_with_the_games_message() {
        let (mut realm, mut s) = rule_realm();
        let hat = realm.inventories.give("Bow", 9101, 1, "");
        let info = ServerMessage::Info { code: "119|44".into(), params: Some("9101".into()) };
        assert_eq!(
            item_messages(&mut realm, &mut s, &format!("OM{hat}|6")),
            vec![info.clone()],
            "level 5 is not above 9"
        );
        assert!(realm.inventories.worn_at("Bow", 6).is_empty());
        realm.inventories.give("Bow", 9105, 1, "");
        let moved = item_messages(&mut realm, &mut s, &format!("OM{hat}|6"));
        assert_eq!(
            moved,
            vec![ServerMessage::ItemMoved { id: hat, position: Some(6) }],
            "owning the ring satisfies it"
        );
    }

    #[test]
    fn a_two_handed_weapon_and_a_shield_do_not_go_together() {
        let (mut realm, mut s) = rule_realm();
        let one = realm.inventories.give("Bow", 9102, 1, "");
        let two = realm.inventories.give("Bow", 9103, 1, "");
        let shield = realm.inventories.give("Bow", 9104, 1, "");
        let info = ServerMessage::Info { code: "119|44".into(), params: None };
        item_messages(&mut realm, &mut s, &format!("OM{one}|1"));
        item_messages(&mut realm, &mut s, &format!("OM{shield}|15"));
        assert_eq!(
            item_messages(&mut realm, &mut s, &format!("OM{two}|1")),
            vec![ServerMessage::ItemMoved { id: shield, position: None }, info.clone()],
            "the shield is taken off and the new weapon is not worn"
        );
        assert_eq!(realm.inventories.worn_at("Bow", 1), vec![one]);
        item_messages(&mut realm, &mut s, &format!("OM{two}|1"));
        assert_eq!(realm.inventories.worn_at("Bow", 1), vec![two]);
        assert_eq!(
            item_messages(&mut realm, &mut s, &format!("OM{shield}|15")),
            vec![ServerMessage::ItemMoved { id: two, position: None }, info],
            "the two-handed weapon is taken off and the shield is not worn"
        );
    }

    #[test]
    fn two_objects_of_a_set_model_are_not_worn_together() {
        let (mut realm, mut s) = rule_realm();
        let first = realm.inventories.give("Bow", 9105, 1, "");
        let second = realm.inventories.give("Bow", 9105, 1, "");
        assert_eq!(item_messages(&mut realm, &mut s, &format!("OM{first}|2")).len(), 1);
        assert!(item_messages(&mut realm, &mut s, &format!("OM{second}|4")).is_empty(), "silently ignored");
        assert_eq!(realm.inventories.worn_at("Bow", 4), Vec::<u32>::new());
        let plain_a = realm.inventories.give("Bow", 9102, 1, "");
        let plain_b = realm.inventories.give("Bow", 9102, 1, "");
        item_messages(&mut realm, &mut s, &format!("OM{plain_a}|1"));
        assert_eq!(item_messages(&mut realm, &mut s, &format!("OM{plain_b}|1")).len(), 2, "a model without set swaps");
    }

    #[test]
    fn the_bonus_of_a_set_counts_its_worn_pieces_once_and_reaches_the_sheet_and_the_fights() {
        let (mut realm, mut s) = rule_realm();
        // set 7 has the ring (9105) and the hat (9101, level 1 here): two pieces give strength 5 and 10 life, three
        // pieces would give another group; a negative value takes away
        realm.items = ItemTable::parse(RULE_ITEMS)
            .unwrap()
            .with_rules("9101:7:0:\n9105:7:0:\n")
            .unwrap()
            .with_sets(crate::sets::ItemSets::parse("7:9101,9105:118:5,110:10;118:7,119:-3\n").unwrap());
        let hat = realm.inventories.give("Bow", 9101, 1, "");
        let ring = realm.inventories.give("Bow", 9105, 1, "");
        let strength = |realm: &Realm| {
            let c = realm.characters.named("Bow").unwrap();
            let bonus = worn_bonus(c, &realm.inventories, &realm.items);
            (bonus.traits[0], bonus.life, bonus.stats.get(118))
        };
        item_messages(&mut realm, &mut s, &format!("OM{hat}|6"));
        assert_eq!(strength(&realm), (0, 0, 0), "one piece gives no set bonus");
        let wear = realm.handle(&mut s, &format!("OM{ring}|2")).messages;
        assert_eq!(strength(&realm), (5, 10, 5), "two pieces: the first group, in the sheet and in the fights");
        let sheet = wear.iter().find_map(|m| if let ServerMessage::Stats(st) = m { Some(st.clone()) } else { None });
        assert_eq!(sheet.unwrap().traits()[0].equipment, 5, "the sheet shows it after wearing");
        let hero = hero_of(
            realm.characters.named("Bow").unwrap(),
            &worn_bonus(realm.characters.named("Bow").unwrap(), &realm.inventories, &realm.items),
        );
        assert_eq!(hero.stats.get(118), 5);
        item_messages(&mut realm, &mut s, &format!("OM{ring}|-1"));
        assert_eq!(strength(&realm), (0, 0, 0), "taking a piece off takes the bonus off");
    }

    #[test]
    fn the_set_window_follows_the_pieces_worn() {
        let (mut realm, mut s) = rule_realm();
        realm.items = ItemTable::parse(RULE_ITEMS)
            .unwrap()
            .with_rules("9101:7:0:\n9105:7:0:\n")
            .unwrap()
            .with_sets(crate::sets::ItemSets::parse("7:9101,9105:118:5,110:10;118:7,119:-3\n").unwrap());
        let hat = realm.inventories.give("Bow", 9101, 1, "");
        let ring = realm.inventories.give("Bow", 9105, 1, "");
        let windows = |messages: Vec<ServerMessage>| -> Vec<ServerMessage> {
            messages.into_iter().filter(|m| matches!(m, ServerMessage::ItemSet { .. })).collect()
        };
        assert!(set_windows("Bow", &realm.inventories, &realm.items).is_empty(), "nothing worn, nothing sent");
        let one = windows(realm.handle(&mut s, &format!("OM{hat}|6")).messages);
        assert_eq!(one, vec![ServerMessage::ItemSet { set: 7, worn: Some((vec![9101], String::new())) }]);
        let two = windows(realm.handle(&mut s, &format!("OM{ring}|2")).messages);
        assert_eq!(
            two,
            vec![ServerMessage::ItemSet { set: 7, worn: Some((vec![9101, 9105], "6e#a#0#0,76#5#0#0".into())) }]
        );
        assert_eq!(set_windows("Bow", &realm.inventories, &realm.items), two, "entering the game sends the same");
        let off = windows(realm.handle(&mut s, &format!("OM{hat}|-1")).messages);
        assert_eq!(off, vec![ServerMessage::ItemSet { set: 7, worn: Some((vec![9105], String::new())) }]);
        let last = windows(realm.handle(&mut s, &format!("OM{ring}|-1")).messages);
        assert_eq!(last, vec![ServerMessage::ItemSet { set: 7, worn: None }]);
        assert!(set_windows("Bow", &realm.inventories, &realm.items).is_empty());
    }

    #[test]
    fn a_negative_set_value_is_subtracted() {
        let bonus = Bonus::of_pairs(&[(119, -3), (111, 1)]);
        assert_eq!((bonus.traits[4], bonus.ap), (-3, 1));
    }

    /// Spec 48 §2: placement still wears and removes; a started fight and an open trade change nothing.
    #[test]
    fn placement_still_wears_and_a_started_fight_or_an_open_trade_does_not() {
        let (mut realm, grid, from, group) = group_realm();
        realm.items = ItemTable::parse(ITEMS).unwrap();
        let hat = realm.inventories.give("Bow", 9001, 1, "");
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut s = log_in(&mut realm, 1);
        realm.handle(&mut s, "GI");
        realm.handle(&mut s, &format!("GA001{}", walk_to(&grid, from, group)));
        let joined = realm.handle(&mut s, "GKK1").messages;
        assert!(joined.iter().any(|m| matches!(m, ServerMessage::FightJoined(_))), "{joined:?}");
        let fight = s.fight.expect("placement");
        assert!(!realm.fights.get(fight).expect("the fight").started);
        let worn = realm.handle(&mut s, &format!("OM{hat}|6")).messages;
        assert!(
            worn.iter().any(|m| matches!(m, ServerMessage::ItemMoved { id, position: Some(6) } if *id == hat)),
            "{worn:?}"
        );
        realm.handle(&mut s, "GR1");
        assert!(realm.fights.get(fight).expect("the fight").started);
        assert!(realm.handle(&mut s, &format!("OM{hat}|-1")).messages.is_empty(), "a started fight answers nothing");
        assert!(realm.inventories.of("Bow").iter().any(|i| i.id == hat && i.position == Some(6)));

        let (mut realm, mut a, mut b, _rx_a, _rx_b) = two_traders(0);
        realm.items = ItemTable::parse(ITEMS).unwrap();
        let hat = realm.inventories.give("Bow", 9001, 1, "");
        invited(&mut realm, &mut a, &mut b);
        assert!(realm.handle(&mut a, &format!("OM{hat}|6")).messages.is_empty(), "an open trade answers nothing");
        assert!(realm.inventories.of("Bow").iter().any(|i| i.id == hat && i.position.is_none()));
        realm.handle(&mut a, "EV");
        let worn = realm.handle(&mut a, &format!("OM{hat}|6")).messages;
        assert!(
            worn.iter().any(|m| matches!(m, ServerMessage::ItemMoved { id, position: Some(6) } if *id == hat)),
            "after the trade the same move works: {worn:?}"
        );
    }

    #[test]
    fn ticket_then_list_shows_only_the_accounts_characters() {
        let mut realm =
            Realm::new("conta:Bow:2:0:5:-1:-1:-1\nconta:Breeze:4:1:1:255:-1:-1\noutra:Stranger:1:0:1:-1:-1:-1\n");
        let mut s = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        assert_eq!(
            realm.handle(&mut s, &format!("AT{ticket}")),
            Reply { messages: vec![ServerMessage::TicketAccepted("0".into())], close: false }
        );
        assert_eq!(realm.handle(&mut s, "AV").messages, vec![ServerMessage::RegionalVersion("0".into())]);
        let list = realm.handle(&mut s, "AL").messages;
        let [ServerMessage::CharacterList { characters: names, .. }] = &list[..] else {
            panic!("expected the list, got {list:?}");
        };
        let names: Vec<&str> = names.iter().map(|x| x.name.as_str()).collect();
        assert_eq!(names, ["Bow", "Breeze"]);
    }

    #[test]
    fn choice_of_own_character_is_accepted_and_of_another_is_refused() {
        let mut realm =
            Realm::new("conta:Bow:2:0:5:-1:-1:-1\nconta:Breeze:4:1:1:255:-1:-1\noutra:Stranger:1:0:1:-1:-1:-1\n");
        let mut s = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut s, &format!("AT{ticket}"));
        let ok = realm.handle(&mut s, "AS2").messages;
        let [ServerMessage::MountExperienceShare(0), ServerMessage::SelectedCharacter(sel), ServerMessage::ChatChannels { .. }, ServerMessage::Pods { .. }, ServerMessage::Spells(_), ServerMessage::LifeRegenInterval(2000)] =
            &ok[..]
        else {
            panic!("expected ASK, got {ok:?}")
        };
        assert_eq!((sel.id, sel.name.as_str(), sel.breed, sel.level), (CharacterId(2), "Breeze", 4, 1));
        assert_eq!(realm.handle(&mut s, "AS3").messages, vec![ServerMessage::SelectionRefused]);
        assert_eq!(realm.handle(&mut s, "AS99").messages, vec![ServerMessage::SelectionRefused]);
    }

    #[test]
    fn unknown_ticket_is_refused_and_closes() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        let mut s = Session::new(SERVER);
        let reply = realm.handle(&mut s, &format!("AT{}", "x".repeat(32)));
        assert_eq!(reply, Reply { messages: vec![ServerMessage::TicketRefused], close: true });
        assert_eq!(realm.handle(&mut s, "AL"), Reply::default());
    }

    #[test]
    fn used_ticket_is_refused() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        let ticket = realm.ticket("conta", SERVER);
        let mut first = Session::new(SERVER);
        assert!(!realm.handle(&mut first, &format!("AT{ticket}")).close);
        let mut second = Session::new(SERVER);
        assert!(realm.handle(&mut second, &format!("AT{ticket}")).close);
        assert_eq!(realm.store.pending(), 0);
    }

    #[test]
    fn ticket_of_another_server_is_refused_and_spent() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        let ticket = realm.ticket("conta", ServerId(602));
        let mut s = Session::new(SERVER);
        assert!(realm.handle(&mut s, &format!("AT{ticket}")).close);
        assert_eq!(realm.store.pending(), 0);
    }

    #[test]
    fn second_ticket_on_the_same_connection_is_refused() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        let first = realm.ticket("conta", SERVER);
        let second = realm.ticket("outra", SERVER);
        let mut s = Session::new(SERVER);
        realm.handle(&mut s, &format!("AT{first}"));
        assert!(realm.handle(&mut s, &format!("AT{second}")).close);
    }

    #[test]
    fn creation_is_accepted_then_the_list_follows() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\nouta:Breeze:4:1:1:-1:-1:-1\n");
        let mut s = Session::new(SERVER);
        assert!(realm.handle(&mut s, &create_line("Nome", 1)).messages.is_empty(), "nothing before the ticket");
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut s, &format!("AT{ticket}"));
        let reply = realm.handle(&mut s, &create_line("Nome", 1));
        let [ServerMessage::CreationAccepted, list] = &reply.messages[..] else { panic!("{reply:?}") };
        assert_eq!(names(std::slice::from_ref(list)), ["Bow", "Nome"]);
        assert_eq!(realm.characters.get(CharacterId(3)).unwrap().account, "conta");
        // the new character is in the list the client asks for next
        let again = realm.handle(&mut s, "AL");
        assert_eq!(names(&again.messages), ["Bow", "Nome"]);
    }

    #[test]
    fn creation_is_refused_once_a_character_is_chosen() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        let mut s = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut s, &format!("AT{ticket}"));
        realm.handle(&mut s, "AS1");
        assert_eq!(
            realm.handle(&mut s, &create_line("Nome", 1)).messages,
            [ServerMessage::CreationRefused(CreationRefusal::Failed)]
        );
        assert_eq!(realm.characters.of_account("conta").count(), 1);
    }

    #[test]
    fn boosting_vitality_spends_one_capital_point_and_raises_the_life() {
        let (mut realm, ..) = walking();
        let mut s = enter(&mut realm);
        let id = s.selected.expect("a chosen character");
        // spec 42 §3: the points of level 2 are 5 characteristic points; spec 17 §1: `AB11` spends them on vitality
        realm.characters.get_mut(id).expect("Bow").level = 2;
        realm.characters.get_mut(id).expect("Bow").grant_level_points(1);
        let max_life_of = |m: &[ServerMessage]| -> (i64, Option<i64>, Option<i64>) {
            let found = m.iter().find_map(|m| match m {
                ServerMessage::Stats(st) => Some(st.clone()),
                _ => None,
            });
            let st = found.expect("a new sheet");
            (st.life().expect("life").1, st.capital(), st.spell_points())
        };
        let before = realm.characters.get(id).expect("Bow").capital;
        assert_eq!(before, 5, "spec 42 §3: five points a level");
        let base = 50 + 5;
        let first = realm.handle(&mut s, "AB11").messages;
        // spec 42 §3: one capital point buys one vitality point, and the life at most follows it
        assert_eq!(max_life_of(&first), (base + 1, Some(4), Some(1)), "{first:?}");
        for _ in 0..4 {
            realm.handle(&mut s, "AB11");
        }
        assert_eq!(realm.characters.get(id).expect("Bow").capital, 0);
        let again = realm.handle(&mut s, "AB11").messages;
        assert!(again.is_empty(), "no points, no answer: {again:?}");
        let c = realm.characters.get(id).expect("Bow");
        assert_eq!(hero_of(c, &Bonus::default()).max_life, base + 5, "five vitality points of capital");
        let other = realm.handle(&mut s, "AB10").messages;
        assert!(other.is_empty(), "only vitality is spent for now: {other:?}");
    }

    /// The `As` sheet answered to a boost: its capital and the base part of the characteristic at group `group`.
    fn capital_and_base(m: &[ServerMessage], group: usize) -> (Option<i64>, i64) {
        let [ServerMessage::Stats(st)] = m else { panic!("{m:?}") };
        (st.capital(), st.traits()[group].base)
    }

    #[test]
    fn boosting_intelligence_follows_the_cost_tiers_of_the_class() {
        let (mut realm, ..) = walking();
        let mut s = enter(&mut realm);
        let id = s.selected.expect("a chosen character");
        let breed = realm.characters.get(id).expect("Bow").breed.0;
        // one point each up to 2, then two points each from 2 on (the tier starts at the base value)
        realm.boost_costs = crate::boost::BoostCosts::parse(&format!("{breed}:15:0,1,1;2,2,1\n")).unwrap();
        realm.characters.get_mut(id).expect("Bow").capital = 6;
        let first = realm.handle(&mut s, "AB15").messages;
        assert_eq!(capital_and_base(&first, 5), (Some(5), 1));
        let second = realm.handle(&mut s, "AB15").messages;
        assert_eq!(capital_and_base(&second, 5), (Some(4), 2), "the base is 1: still the first tier");
        let third = realm.handle(&mut s, "AB15").messages;
        assert_eq!(capital_and_base(&third, 5), (Some(2), 3), "the base is 2: the second tier takes two");
        let c = realm.characters.get(id).expect("Bow");
        assert_eq!((c.capital, c.base_traits[5]), (2, 3));
    }

    #[test]
    fn a_boost_that_costs_more_than_the_capital_is_ignored() {
        let (mut realm, ..) = walking();
        let mut s = enter(&mut realm);
        let id = s.selected.expect("a chosen character");
        let breed = realm.characters.get(id).expect("Bow").breed.0;
        realm.boost_costs = crate::boost::BoostCosts::parse(&format!("{breed}:12:0,3,1\n")).unwrap();
        realm.characters.get_mut(id).expect("Bow").capital = 2;
        assert!(realm.handle(&mut s, "AB12").messages.is_empty(), "wisdom costs 3");
        let c = realm.characters.get(id).expect("Bow");
        assert_eq!((c.capital, c.base_traits[2]), (2, 0), "nothing spent, nothing raised");
        realm.characters.get_mut(id).expect("Bow").capital = 3;
        let paid = realm.handle(&mut s, "AB12").messages;
        assert_eq!(capital_and_base(&paid, 2), (Some(0), 1));
        assert!(realm.handle(&mut s, "AB10").messages.is_empty(), "no line for strength");
    }

    #[test]
    fn boosting_spell_143_to_level_two_spends_one_point_and_uses_the_new_line() {
        let (mut realm, ..) = walking();
        // spec 41 §4l: the two lines of `feiticos.txt` for spell 143, and `8:143:1:1` of `feiticos-classe.txt`
        realm.spells = crate::spells::Spells {
            table: crate::spells::SpellTable::parse("143:1:4:1:1:1:100,1,2|5,1,-1\n143:2:4:1:1:1:100,2,3|5,2,-1\n")
                .unwrap(),
            classes: crate::spells::ClassSpells::parse("2:143:1:1\n").unwrap(),
        };
        let mut s = enter(&mut realm);
        let id = s.selected.expect("a chosen character");
        // spec 42 §3: level 2 gives one spell point; spec 17 §1: level 1 to 2 costs 1 point
        realm.characters.get_mut(id).expect("Bow").level = 2;
        realm.characters.get_mut(id).expect("Bow").grant_level_points(1);
        let refused = realm.handle(&mut s, "SB9999").messages;
        assert_eq!(refused, vec![ServerMessage::SpellUpgradeRefused], "an unknown spell");
        let done = realm.handle(&mut s, "SB143").messages;
        let [ServerMessage::SpellUpgraded { spell: 143, level: 2 }, ServerMessage::Stats(st)] = &done[..] else {
            panic!("{done:?}")
        };
        assert_eq!(st.spell_points(), Some(0), "the point is spent");
        let c = realm.characters.get(id).expect("Bow");
        let known = c.known_spells(&realm.spells.classes);
        assert_eq!(known[0].level, 2);
        // the line of level 2 gives 2 to 3 of damage (the `100` effect), not the 1 to 2 of level 1
        let line = realm.spells.table.level(143, known[0].level).expect("the level 2 line");
        assert_eq!((line.effects[0].id, line.effects[0].min, line.effects[0].max), (100, 2, 3));
        let again = realm.handle(&mut s, "SB143").messages;
        assert_eq!(again, vec![ServerMessage::SpellUpgradeRefused], "level 2 to 3 costs 2 points and none are left");
    }

    #[test]
    fn boosting_a_spell_waits_for_the_character_level_the_next_grade_asks_for() {
        let (mut realm, ..) = walking();
        realm.spells = crate::spells::Spells {
            table: crate::spells::SpellTable::parse(
                "143:1:4:1:1:1:100,1,2\n143:2:4:1:1:1:100,2,3\n143:3:4:1:1:1:100,3,4\n",
            )
            .unwrap()
            .with_required_levels("143:1:1\n143:2:1\n143:3:5\n")
            .unwrap(),
            classes: crate::spells::ClassSpells::parse("2:143:1:1\n").unwrap(),
        };
        let mut s = enter(&mut realm);
        let id = s.selected.expect("a chosen character");
        let c = realm.characters.get_mut(id).expect("Bow");
        c.level = 4;
        c.spell_points = 10;
        assert!(matches!(
            &realm.handle(&mut s, "SB143").messages[..],
            [ServerMessage::SpellUpgraded { level: 2, .. }, _]
        ));
        assert_eq!(
            realm.handle(&mut s, "SB143").messages,
            vec![ServerMessage::SpellUpgradeRefused],
            "level 4 is below 5"
        );
        assert_eq!(realm.characters.get(id).expect("Bow").spell_points, 9, "a refusal spends nothing");
        realm.characters.get_mut(id).expect("Bow").level = 5;
        assert!(matches!(
            &realm.handle(&mut s, "SB143").messages[..],
            [ServerMessage::SpellUpgraded { level: 3, .. }, _]
        ));
    }

    #[test]
    fn every_breed_boosts_its_spells_one_grade_at_a_time_and_learns_the_new_ones_on_the_way_up() {
        // (breed, starting spell, spell learned at level 3), from `feiticos-classe.txt`
        const BREEDS: [(u16, u32, u32); 12] = [
            (1, 3, 4),
            (2, 34, 26),
            (3, 51, 49),
            (4, 61, 66),
            (5, 82, 84),
            (6, 102, 109),
            (7, 125, 124),
            (8, 143, 144),
            (9, 161, 163),
            (10, 183, 198),
            (11, 432, 444),
            (12, 686, 689),
        ];
        let (mut realm, ..) = walking();
        let mut s = enter(&mut realm);
        let id = s.selected.expect("a chosen character");
        // six grades per spell, each with its own cost in AP, range and damage
        let grades =
            |spell: u32| (1..=6).map(move |g| format!("{spell}:{g}:{}:{g}:{}:1:100,{g},{}\n", g + 1, g + 2, g + 3));
        let table: String = BREEDS.iter().flat_map(|&(_, a, b)| grades(a).chain(grades(b))).collect();
        let classes: String =
            BREEDS.iter().map(|&(breed, a, b)| format!("{breed}:{a}:1:1\n{breed}:{b}:1:126:3\n")).collect();
        realm.spells = crate::spells::Spells {
            table: crate::spells::SpellTable::parse(&table).unwrap(),
            classes: crate::spells::ClassSpells::parse(&classes).unwrap(),
        };
        for (breed, starting, learned_later) in BREEDS {
            let c = realm.characters.get_mut(id).expect("Bow");
            c.breed = BreedId(breed);
            c.spell_levels.clear();
            c.level = 2;
            c.spell_points = 15;
            let known: Vec<_> = realm.characters.get(id).unwrap().known_spells(&realm.spells.classes);
            assert_eq!(known.iter().map(|k| k.spell).collect::<Vec<_>>(), vec![starting], "breed {breed} at level 2");
            assert_eq!(
                realm.handle(&mut s, &format!("SB{learned_later}")).messages,
                vec![ServerMessage::SpellUpgradeRefused]
            );
            // the third level teaches the second spell, on the first free place of the bar, and the list goes out again
            realm.characters.get_mut(id).expect("Bow").level = 3;
            let Some(ServerMessage::Spells(list)) = learned_on_level_up(&test_support::world_of(&mut realm), id, 2)
            else {
                panic!("breed {breed}")
            };
            let place = |spell| list.iter().find(|l| l.id == spell).map(|l| (l.level, l.position.clone()));
            assert_eq!(place(starting), Some((1, "1".to_owned())));
            assert_eq!(place(learned_later), Some((1, "2".to_owned())), "breed {breed}");
            assert!(
                learned_on_level_up(&test_support::world_of(&mut realm), id, 3).is_none(),
                "nothing more at level 4"
            );
            for spell in [starting, learned_later] {
                let mut left = 15;
                for grade in 2..=6u8 {
                    let done = realm.handle(&mut s, &format!("SB{spell}")).messages;
                    left -= u32::from(grade) - 1;
                    let [ServerMessage::SpellUpgraded { spell: sp, level }, ServerMessage::Stats(st)] = &done[..]
                    else {
                        panic!("breed {breed} spell {spell} grade {grade}: {done:?}")
                    };
                    assert_eq!((*sp, *level), (spell, grade));
                    // the cost is the level the spell had, and the points come from the level-ups
                    assert_eq!(st.spell_points(), Some(i64::from(left)), "breed {breed} spell {spell}");
                    let known = realm.characters.get(id).unwrap().known_spells(&realm.spells.classes);
                    let k = known.iter().find(|k| k.spell == spell).expect("known");
                    assert_eq!(k.level, grade);
                    // the cast uses the line of that grade: AP, range and damage
                    let line = realm.spells.table.level(spell, k.level).expect("the line of the grade");
                    let g = u32::from(grade);
                    assert_eq!((line.ap, line.min_range, line.max_range), (i64::from(g + 1), g as i32, g as i32 + 2));
                    assert_eq!((line.effects[0].min, line.effects[0].max), (i64::from(g), i64::from(g + 3)));
                }
                assert_eq!(
                    realm.handle(&mut s, &format!("SB{spell}")).messages,
                    vec![ServerMessage::SpellUpgradeRefused]
                );
                realm.characters.get_mut(id).expect("Bow").spell_points = 15;
            }
        }
    }

    #[test]
    fn the_sit_emote_echo_reaches_the_others_on_the_map() {
        // spec 41 §15b: `eUK<id>|1` when the character sits, also told to the others on the map
        let (mut realm, _grid, _from, _group) = three_heroes();
        let (tx_a, _rx_a) = std::sync::mpsc::channel();
        let (tx_b, rx_b) = std::sync::mpsc::channel();
        realm.presence.open(1, tx_a);
        realm.presence.open(2, tx_b);
        let mut a = log_in_as(&mut realm, 1, 1);
        let mut b = log_in_as(&mut realm, 2, 2);
        realm.handle(&mut a, "GI");
        realm.handle(&mut b, "GI");
        while rx_b.try_recv().is_ok() {}
        let id = a.selected.expect("a chosen character");
        let sat = realm.handle(&mut a, "eU1").messages;
        assert!(sat.contains(&ServerMessage::EmoteUsed { actor: id.0, emote: 1 }));
        let heard: Vec<_> = rx_b.try_iter().collect();
        assert_eq!(heard, vec![ServerMessage::EmoteUsed { actor: id.0, emote: 1 }]);
    }

    #[test]
    fn life_comes_back_with_the_clock_one_point_per_two_seconds_standing_and_per_second_sitting() {
        // spec 41 §15b: 1 life point every 2000 ms standing, every 1000 ms sitting (`eU1` sits and stands up)
        let (mut realm, _grid, _from, _group) = three_heroes();
        let mut s = log_in_as(&mut realm, 1, 1);
        let id = s.selected.expect("a chosen character");
        // the life of a level-5 character at most is 50 + 5 * 4; it starts with 1, as after a revive
        let max = 70;
        realm.clock_ms = 100_000;
        realm.characters.set_life(id, 1);
        realm.characters.start_regen(id, realm.clock_ms);
        let life = |realm: &Realm| realm.characters.get(id).and_then(|c| c.life);
        // 4 s standing: 2 points, told with ILF when the character sits (ILS with the new interval)
        realm.clock_ms += 4_000;
        let sat = realm.handle(&mut s, "eU1").messages;
        assert_eq!(
            sat,
            vec![
                ServerMessage::LifeRegained(2),
                ServerMessage::LifeRegenInterval(1000),
                ServerMessage::EmoteUsed { actor: id.0, emote: 1 }
            ]
        );
        assert_eq!(life(&realm), Some(3));
        // 5 s sitting: 5 points, and the interval goes back to 2000 when it stands up
        realm.clock_ms += 5_000;
        let stood = realm.handle(&mut s, "eU1").messages;
        assert_eq!(stood[0], ServerMessage::LifeRegained(5));
        assert_eq!(stood[1], ServerMessage::LifeRegenInterval(2000));
        assert_eq!(life(&realm), Some(8));
        // an odd 3 s standing gives 1 point and loses the 1 s over (the count starts again at each reading)
        realm.clock_ms += 3_000;
        realm.handle(&mut s, "eU1");
        assert_eq!(life(&realm), Some(9));
        realm.clock_ms += 500;
        realm.handle(&mut s, "eU1");
        assert_eq!(life(&realm), Some(9), "500 ms sitting is not a point");
        // never above the life at most
        realm.clock_ms += 10_000_000;
        realm.handle(&mut s, "eU1");
        assert_eq!(life(&realm), Some(max));
    }

    #[test]
    fn a_bread_gives_its_life_points_and_is_spent_but_a_full_life_keeps_it() {
        // `OU<object>`: the life effect (110) of a bag object, at most up to the life at most; one object is spent
        let (mut realm, _grid, _from, _group) = three_heroes();
        let mut s = log_in_as(&mut realm, 1, 1);
        let id = s.selected.expect("a chosen character");
        let name = realm.characters.get(id).expect("the character").name.clone();
        let bread = realm.inventories.give(&name, 9002, 2, &format!("{:x}#a#0#0#0d0+10", 110));
        let said = |realm: &mut Realm, s: &mut Session| realm.handle(s, &format!("OU{bread}")).messages;
        assert!(said(&mut realm, &mut s).is_empty(), "a full life keeps the bread");
        assert_eq!(realm.inventories.of(&name).iter().map(|i| i.quantity).sum::<u32>(), 2);
        realm.characters.set_life(id, 5);
        realm.characters.start_regen(id, realm.clock_ms);
        let first = said(&mut realm, &mut s);
        assert_eq!(first[0], ServerMessage::ItemQuantity { id: bread, quantity: 1 });
        assert_eq!(first.last(), Some(&ServerMessage::Info { code: "01".into(), params: Some("10".into()) }));
        assert_eq!(realm.characters.get(id).and_then(|c| c.life), Some(15));
        realm.characters.set_life(id, 68);
        let second = said(&mut realm, &mut s);
        assert_eq!(second[0], ServerMessage::ItemRemoved(bread));
        assert_eq!(
            second.last(),
            Some(&ServerMessage::Info { code: "01".into(), params: Some("2".into()) }),
            "up to the most"
        );
    }

    #[test]
    fn the_hero_line_carries_the_record_and_leaves_the_unknown_parts_at_zero() {
        let c = Character {
            id: CharacterId(7),
            account: "a".into(),
            name: "Breeze".into(),
            breed: BreedId(3),
            gender: 1,
            level: 12,
            colors: [Color(Some(0xab)), Color(None), Color(Some(0x10))],
            place: None,
            life: Some(40),
            xp: None,
            kamas: 0,
            capital: 0,
            spell_points: 0,
            vitality: 0,
            base_traits: [0; 6],
            spell_levels: Vec::new(),
            energy: energy::MAX_ENERGY,
            save_point: None,
            group: -1,
            mount_share: 0,
            standing: Default::default(),
            full_morph: None,
            jobs: Vec::new(),
        };
        let worn = Bonus::default();
        let line = hero_of(&c, &worn).line;
        assert_eq!(line.name, "Breeze");
        assert_eq!(line.class, 3);
        assert_eq!(line.figure, 31, "the breed times ten plus the gender, as the map's figure");
        assert_eq!((line.size, line.sex, line.level), (100, 1, 12));
        assert_eq!((line.alignment, line.grade, line.show_wings, line.dishonoured), (0, 0, false, false));
        assert_eq!(line.colors, [Some(0xab), None, Some(0x10)]);
        assert_eq!(line.life, 40, "the life left after the last fight");
        assert_eq!(line.stuff, "");
        assert_eq!(line.stats, [0; 9], "only the worn objects give characteristics");
    }
}
