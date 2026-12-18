//! The mount of the character in the session (spec 52 §2): riding, the share of the experience, the name, the
//! description and the release. The rules are in `crate::mounts`; this part keeps the state and the packets.

use super::login::{sheet, worn_bonus};
use super::*;
use crate::mounts::{self, Ride};
use retro_protocol::inventory::slot;

pub(super) fn text(world: &mut World, owner: &str) -> Option<String> {
    let now = super::pet::now(world);
    world.inventories.mounts_mut().equipped_of_mut(owner).map(|m| m.packet(now))
}

/// The look the character shows on its mount, None on foot (the mount field of its actor).
pub(super) fn rider_look(world: &World, owner: &str) -> Option<String> {
    let mounts = world.inventories.mounts();
    if !mounts.is_riding(owner) {
        return None;
    }
    let colors = world.characters.named(owner)?.colors;
    Some(mounts.equipped_of(owner)?.rider_look(&colors))
}

/// The map is told the character got on or off its mount (`GM|~`).
fn show_ride(world: &mut World, owner: &str) {
    let Some(id) = world.characters.named(owner).map(|c| c.id) else { return };
    let look = rider_look(world, owner);
    world.presence.show_mount(id, look.as_deref());
}

/// The messages after the state of the character changed: the sheet again.
fn sheet_message(world: &World, owner: &str) -> Option<ServerMessage> {
    let c = world.characters.named(owner)?;
    Some(ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories, world.items))))
}

/// Gets the character off its mount (the pet is worn, the character died or became a ghost): the messages of the
/// change, none when the character was on foot or the mount is too tired to be left by the rules of §2.5.
pub(super) fn dismount(world: &mut World, owner: &str) -> Vec<ServerMessage> {
    if !world.inventories.mounts().is_riding(owner) {
        return Vec::new();
    }
    let Some(mount) = world.inventories.mounts_mut().equipped_of_mut(owner) else { return Vec::new() };
    let Ride::Changed { riding, .. } = mount.toggle(true) else { return Vec::new() };
    world.inventories.mounts_mut().set_riding(owner, riding);
    show_ride(world, owner);
    let mut out = Vec::new();
    out.extend(text(world, owner).map(ServerMessage::MountEquipped));
    out.push(ServerMessage::MountRiding(riding));
    out.extend(sheet_message(world, owner));
    out
}

/// The experience of a won fight of a character on its mount (spec 52 §2.6): the mount gets its part and the character
/// the rest. Returns the experience left to the character and the messages for it.
pub(super) fn mount_after_fight(world: &mut World, owner: &str, level: u32, xp: u64) -> (u64, Vec<ServerMessage>) {
    if xp == 0 || !world.inventories.mounts().is_riding(owner) {
        return (xp, Vec::new());
    }
    let share = world.characters.named(owner).map_or(0, |c| c.mount_share);
    let Some(mount) = world.inventories.mounts_mut().equipped_of_mut(owner) else { return (xp, Vec::new()) };
    let (given, left) = mounts::fight_share(xp, share, level, mount.level);
    mount.add_xp(given);
    (left, text(world, owner).map(ServerMessage::MountEquipped).into_iter().collect())
}

impl Session {
    /// The messages the game sends when the character is chosen, before its sheet: the equipped mount, then the
    /// percent of the experience (spec 52 §4).
    pub(super) fn mount_on_login(&self, world: &mut World, owner: &str) -> Vec<ServerMessage> {
        let mut out: Vec<ServerMessage> = text(world, owner).map(ServerMessage::MountEquipped).into_iter().collect();
        out.push(ServerMessage::MountExperienceShare(world.characters.named(owner).map_or(0, |c| c.mount_share)));
        out
    }

    fn mount_owner(&self, world: &World) -> Option<(CharacterId, String, u32, bool)> {
        let cid = self.selected?;
        let c = world.characters.get(cid)?;
        Some((cid, c.name.clone(), c.level, c.energy <= 0))
    }

    /// `Rr`: rides or gets off (spec 52 §2.5).
    pub(super) fn mount_ride(&mut self, world: &mut World) -> Reply {
        let Some((_, owner, level, ghost)) = self.mount_owner(world) else { return Reply::default() };
        let reply = |messages: Vec<ServerMessage>| Reply { messages, close: false };
        let riding = world.inventories.mounts().is_riding(&owner);
        if level < mounts::RIDE_LEVEL || ghost || self.fight.is_some() {
            return Reply::default();
        }
        let Some(mount) = world.inventories.mounts_mut().equipped_of_mut(&owner) else { return Reply::default() };
        match mount.toggle(riding) {
            Ride::NotMountable => reply(vec![ServerMessage::MountError]),
            Ride::Tired => reply(vec![ServerMessage::Info { code: "1113".into(), params: None }]),
            Ride::Changed { riding: now, exhausted } => {
                world.inventories.mounts_mut().set_riding(&owner, now);
                let mut out = Vec::new();
                // the pet goes to the bag when the character mounts
                if now {
                    for pet in world.inventories.worn_at(&owner, slot::PET) {
                        world.inventories.set_position(&owner, pet, None);
                        out.push(ServerMessage::ItemMoved { id: pet, position: None });
                    }
                }
                if exhausted {
                    out.push(ServerMessage::Info { code: "1114".into(), params: None });
                } else {
                    show_ride(world, &owner);
                    out.extend(text(world, &owner).map(ServerMessage::MountEquipped));
                    out.push(ServerMessage::MountRiding(now));
                    out.extend(sheet_message(world, &owner));
                }
                crate::persist::save(world);
                reply(out)
            }
        }
    }

    /// `Rx<n>`: the share of the experience (0 to 90), kept on the character with or without a mount (spec 52 §4).
    pub(super) fn mount_share(&mut self, percent: u32, world: &mut World) -> Reply {
        let Some((cid, _, _, _)) = self.mount_owner(world) else { return Reply::default() };
        let share = percent.min(mounts::MAX_SHARE);
        if let Some(c) = world.characters.get_mut(cid) {
            c.mount_share = share;
        }
        crate::persist::save(world);
        Reply { messages: vec![ServerMessage::MountExperienceShare(share)], close: false }
    }

    /// `Rn<name>`: names the equipped mount.
    pub(super) fn mount_rename(&mut self, name: &str, world: &mut World) -> Reply {
        let Some((_, owner, _, _)) = self.mount_owner(world) else { return Reply::default() };
        let Some(mount) = world.inventories.mounts_mut().equipped_of_mut(&owner) else { return Reply::default() };
        mount.name = name.to_owned();
        crate::persist::save(world);
        Reply { messages: vec![ServerMessage::MountName(name.to_owned())], close: false }
    }

    /// `Rd<mount>`: the description of a mount.
    pub(super) fn mount_describe(&mut self, id: u32, world: &mut World) -> Reply {
        if id == 0 || self.selected.is_none() {
            return Reply::default();
        }
        let now = super::pet::now(world);
        let Some(mount) = world.inventories.mounts_mut().get_mut(id) else { return Reply::default() };
        Reply { messages: vec![ServerMessage::MountDescription(mount.packet(now))], close: false }
    }

    /// `Rf`: sets the equipped mount free.
    pub(super) fn mount_release(&mut self, world: &mut World) -> Reply {
        let Some((_, owner, _, _)) = self.mount_owner(world) else { return Reply::default() };
        let Some(id) = world.inventories.mounts().equipped_of(&owner).map(|m| m.id) else { return Reply::default() };
        let mut out = dismount(world, &owner);
        world.inventories.mounts_mut().set_riding(&owner, false);
        out.push(ServerMessage::MountOff);
        world.inventories.mounts_mut().remove(id);
        crate::persist::save(world);
        Reply { messages: out, close: false }
    }

    /// `Rc`: castrates the equipped mount.
    pub(super) fn mount_castrate(&mut self, world: &mut World) -> Reply {
        let Some((_, owner, _, _)) = self.mount_owner(world) else { return Reply::default() };
        let Some(mount) = world.inventories.mounts_mut().equipped_of_mut(&owner) else {
            return Reply { messages: vec![ServerMessage::MountError], close: false };
        };
        mount.reproduction = -1;
        crate::persist::save(world);
        Reply { messages: text(world, &owner).map(ServerMessage::MountEquipped).into_iter().collect(), close: false }
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::*;
    use super::*;
    use crate::mounts::Mount;

    /// A realm with Bow at level 60 and an equipped, grown mount (color 10: vitality equal to the level) with 100 energy.
    fn riding_realm() -> (Realm, Session) {
        let mut realm = Realm::new("conta:Bow:2:0:60:-1:-1:-1\n");
        let mut mount = Mount::new(1, "Bow", 10, 0, false);
        mount.maturity = mount.max_maturity();
        mount.energy = 100;
        mount.level = 40;
        mount.equipped = true;
        realm.inventories.mounts_mut().insert(mount);
        let s = enter(&mut realm);
        (realm, s)
    }

    #[test]
    fn riding_costs_energy_adds_the_characteristics_and_getting_off_takes_them_away() {
        let (mut realm, mut s) = riding_realm();
        let on = realm.handle(&mut s, "Rr").messages;
        assert!(matches!(&on[0], ServerMessage::MountEquipped(text) if text.contains(":96,")), "{on:?}");
        assert_eq!(on[1], ServerMessage::MountRiding(true));
        let riding_sheet = sheet_of(&on);
        assert_eq!(realm.inventories.mounts().equipped_of("Bow").unwrap().energy, 96);
        assert!(realm.inventories.mounts().is_riding("Bow"));
        let off = realm.handle(&mut s, "Rr").messages;
        assert_eq!(off[1], ServerMessage::MountRiding(false));
        assert_ne!(sheet_of(&off), riding_sheet, "the mount's vitality is gone");
        assert!(!realm.inventories.mounts().is_riding("Bow"));
        assert_eq!(realm.inventories.mounts().equipped_of("Bow").unwrap().energy, 96, "getting off costs nothing");
    }

    #[test]
    fn riding_is_refused_below_level_sixty_without_a_mount_when_not_mountable_and_when_tired() {
        let (mut realm, mut s) = riding_realm();
        realm.inventories.mounts_mut().equipped_of_mut("Bow").unwrap().energy = 3;
        assert_eq!(
            realm.handle(&mut s, "Rr").messages,
            vec![ServerMessage::Info { code: "1113".into(), params: None }]
        );
        realm.inventories.mounts_mut().equipped_of_mut("Bow").unwrap().energy = 100;
        realm.inventories.mounts_mut().equipped_of_mut("Bow").unwrap().savage = true;
        assert_eq!(realm.handle(&mut s, "Rr").messages, vec![ServerMessage::MountError]);
        realm.inventories.mounts_mut().remove(1);
        assert!(realm.handle(&mut s, "Rr").messages.is_empty(), "no mount");
        let mut young = Realm::new("conta:Bow:2:0:59:-1:-1:-1\n");
        let mut mount = Mount::new(1, "Bow", 10, 0, false);
        mount.maturity = mount.max_maturity();
        mount.energy = 100;
        mount.equipped = true;
        young.inventories.mounts_mut().insert(mount);
        let mut s = enter(&mut young);
        assert!(young.handle(&mut s, "Rr").messages.is_empty(), "level 59");
    }

    #[test]
    fn the_last_energy_changes_the_state_and_says_so_without_the_packets_of_riding() {
        let (mut realm, mut s) = riding_realm();
        realm.inventories.mounts_mut().equipped_of_mut("Bow").unwrap().energy = 4;
        let out = realm.handle(&mut s, "Rr").messages;
        assert_eq!(out, vec![ServerMessage::Info { code: "1114".into(), params: None }]);
        assert!(realm.inventories.mounts().is_riding("Bow"));
        assert_eq!(realm.inventories.mounts().equipped_of("Bow").unwrap().energy, 0);
    }

    #[test]
    fn the_share_the_name_the_description_the_castration_and_the_release_answer_as_the_game_does() {
        let (mut realm, mut s) = riding_realm();
        assert_eq!(realm.handle(&mut s, "Rx35").messages, vec![ServerMessage::MountExperienceShare(35)]);
        assert_eq!(realm.handle(&mut s, "Rx500").messages, vec![ServerMessage::MountExperienceShare(90)]);
        assert_eq!(realm.characters.named("Bow").unwrap().mount_share, 90, "kept on the character (spec 52 §4)");
        assert_eq!(realm.handle(&mut s, "RnTrotter").messages, vec![ServerMessage::MountName("Trotter".into())]);
        let described = realm.handle(&mut s, "Rd1").messages;
        assert!(
            matches!(&described[0], ServerMessage::MountDescription(t) if t.starts_with("1:10:") && t.contains(":Trotter:"))
        );
        assert!(realm.handle(&mut s, "Rd0").messages.is_empty() && realm.handle(&mut s, "Rd77").messages.is_empty());
        let cut = realm.handle(&mut s, "Rc").messages;
        assert!(matches!(&cut[0], ServerMessage::MountEquipped(t) if t.ends_with(":-1,20:")), "{cut:?}");
        // riding, then setting it free: gets off first, then no mount
        realm.handle(&mut s, "Rr");
        let freed = realm.handle(&mut s, "Rf").messages;
        assert!(freed.contains(&ServerMessage::MountRiding(false)), "{freed:?}");
        assert_eq!(freed.last(), Some(&ServerMessage::MountOff));
        assert!(realm.inventories.mounts().is_empty() && !realm.inventories.mounts().is_riding("Bow"));
        assert_eq!(realm.handle(&mut s, "Rc").messages, vec![ServerMessage::MountError], "no mount, no castration");
        assert!(realm.handle(&mut s, "RnX").messages.is_empty());
    }

    #[test]
    fn riding_sends_the_pet_to_the_bag_and_wearing_a_pet_gets_off_the_mount() {
        let (mut realm, mut s) = riding_realm();
        realm.items = crate::items::ItemTable::parse("7000:18:1:1:0:8:\n").unwrap();
        let pet = realm.inventories.give("Bow", 7000, 1, "");
        realm.inventories.set_position("Bow", pet, Some(8));
        let on = realm.handle(&mut s, "Rr").messages;
        assert_eq!(on[0], ServerMessage::ItemMoved { id: pet, position: None }, "{on:?}");
        assert_eq!(realm.inventories.of("Bow")[0].position, None);
        let worn = realm.handle(&mut s, &format!("OM{pet}|8")).messages;
        assert!(worn.contains(&ServerMessage::MountRiding(false)), "{worn:?}");
        assert!(worn.contains(&ServerMessage::ItemMoved { id: pet, position: Some(8) }));
        assert!(!realm.inventories.mounts().is_riding("Bow"));
    }

    #[test]
    fn a_mount_is_kept_with_the_player_state_and_comes_back_without_riding() {
        use crate::persist::{load, save_parts};
        let (mut characters, store) = crate::persist::testing::stored("conta:Bow:2:0:60:-1:-1:-1\n");
        let mut inventories = crate::inventories::Inventories::default();
        let mut mount = Mount::new(4, "Bow", 3, 1, true);
        mount.name = "Rex".into();
        mount.equipped = true;
        inventories.mounts_mut().insert(mount.clone());
        inventories.mounts_mut().set_riding("Bow", true);
        let (places, jobs, banks, known) = (
            crate::session::Places::default(),
            crate::gather::JobBook::default(),
            crate::bank::BankKamas::default(),
            crate::zaaps::KnownZaaps::default(),
        );
        characters.get_mut(CharacterId(1)).unwrap().mount_share = 20;
        let changes = save_parts(
            &characters,
            &places,
            &jobs,
            &inventories,
            &banks,
            &known,
            &crate::quests::QuestBooks::default(),
        )
        .unwrap();
        assert_eq!(changes.mounts, 1);
        let loaded = load(store).unwrap();
        assert_eq!(loaded.characters.named("Bow").unwrap().mount_share, 20);
        assert_eq!(loaded.inventories.mounts().get(4), Some(&mount));
        assert!(!loaded.inventories.mounts().is_riding("Bow"));
    }

    #[test]
    fn the_percent_stays_on_the_character_without_a_mount_and_across_mounts_and_is_sent_at_the_choice() {
        let mut realm = Realm::new("conta:Bow:2:0:60:-1:-1:-1\n");
        let mut s = enter(&mut realm);
        assert_eq!(realm.handle(&mut s, "Rx40").messages, vec![ServerMessage::MountExperienceShare(40)]);
        assert_eq!(realm.characters.named("Bow").unwrap().mount_share, 40, "no mount needed");
        let mut mount = Mount::new(1, "Bow", 10, 0, false);
        mount.equipped = true;
        realm.inventories.mounts_mut().insert(mount);
        assert_eq!(realm.characters.named("Bow").unwrap().mount_share, 40, "a new mount does not change it");
        realm.handle(&mut s, "Rf");
        assert_eq!(realm.characters.named("Bow").unwrap().mount_share, 40, "setting the mount free keeps it");
        // choosing the character: no mount, then the percent, then the sheet of the choice
        let mut on_foot = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut on_foot, &format!("AT{ticket}"));
        let out = realm.handle(&mut on_foot, "AS1").messages;
        assert!(
            matches!(
                &out[..],
                [
                    ServerMessage::MountExperienceShare(40),
                    ServerMessage::SelectedCharacter(_),
                    ServerMessage::ChatChannels { .. },
                    ServerMessage::Pods { .. },
                    ServerMessage::Spells(_),
                    ServerMessage::LifeRegenInterval(2000)
                ]
            ),
            "{out:?}"
        );
        // with a mount the packet of the mount comes first
        let mut mount = Mount::new(2, "Bow", 10, 0, false);
        mount.equipped = true;
        realm.inventories.mounts_mut().insert(mount);
        let mut with = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut with, &format!("AT{ticket}"));
        let out = realm.handle(&mut with, "AS1").messages;
        assert!(
            matches!(
                &out[..],
                [
                    ServerMessage::MountEquipped(_),
                    ServerMessage::MountExperienceShare(40),
                    ServerMessage::SelectedCharacter(_),
                    ServerMessage::ChatChannels { .. },
                    ServerMessage::Pods { .. },
                    ServerMessage::Spells(_),
                    ServerMessage::LifeRegenInterval(2000)
                ]
            ),
            "{out:?}"
        );
    }

    /// The experience Bow wins in the fight against the group, with its mount (riding or not) at level 1.
    fn won_xp(riding: bool, share: u32) -> (u64, u64) {
        let (mut realm, grid, from, group) = group_realm();
        realm.levels =
            crate::experience::Levels::parse("1:0\n2:10\n3:20\n4:30\n5:40\n6:50\n7:60\n8:70\n9:80\n10:90\n").unwrap();
        let mut mount = Mount::new(1, "Bow", 10, 0, false);
        mount.equipped = true;
        realm.characters.get_mut(CharacterId(1)).unwrap().mount_share = share;
        realm.inventories.mounts_mut().insert(mount);
        realm.inventories.mounts_mut().set_riding("Bow", riding);
        let (tx1, _rx1) = std::sync::mpsc::channel();
        realm.presence.open(1, tx1);
        let mut s1 = log_in(&mut realm, 1);
        realm.handle(&mut s1, "GI");
        realm.handle(&mut s1, &format!("GA001{}", walk_to(&grid, from, group)));
        realm.handle(&mut s1, "GKK1");
        realm.handle(&mut s1, "GR1");
        realm.handle(&mut s1, "Gt");
        let fight = realm.fights.get_mut(s1.fight.expect("the fight goes on")).expect("the fight goes on");
        let me = fight.heroes[0];
        let mine = fight.cell_of(me);
        let monster_cell = grid.neighbor(mine, 1, true);
        for f in fight.fighters.iter_mut().filter(|f| f.team == 1) {
            f.life = 0;
        }
        let target = fight.fighters.iter_mut().find(|f| f.team == 1).expect("a monster");
        target.cell = monster_cell;
        target.life = 10;
        let won = realm.handle(&mut s1, &format!("GA3007;{monster_cell}")).messages;
        let raw = won
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightEnded { raw, .. } => Some(raw.clone()),
                _ => None,
            })
            .expect("the end");
        let end = retro_protocol::fight::read_fight_end(&raw).expect("the end reads back");
        (end.entries[0].xp_won as u64, realm.inventories.mounts().get(1).unwrap().exp)
    }

    #[test]
    fn a_won_fight_on_the_mount_gives_it_a_part_of_the_experience_and_takes_the_share_from_the_character() {
        let (plain, mount_plain) = won_xp(false, 50);
        assert!(plain > 0);
        assert_eq!(mount_plain, 0, "on foot the mount gets nothing");
        let (kept, mount_xp) = won_xp(true, 50);
        let (expected_mount, expected_left) = crate::mounts::fight_share(plain, 50, 5, 1);
        assert_eq!((kept, mount_xp), (expected_left, expected_mount));
        assert!(kept < plain);
        // 0 percent: the character keeps all of it and the mount still gets its 20 per cent part
        let (kept0, mount0) = won_xp(true, 0);
        assert_eq!(kept0, plain);
        assert_eq!(mount0, crate::mounts::fight_share(plain, 0, 5, 1).0);
    }

    #[test]
    fn riding_shows_the_mount_to_the_others_on_the_map_and_the_entry_of_a_rider_shows_it() {
        let mut realm = Realm::new("conta:Bow:2:0:60:-1:-1:-1\nconta:Breeze:2:0:5:-1:-1:-1\n");
        let mut mount = Mount::new(1, "Bow", 10, 0, false);
        mount.maturity = mount.max_maturity();
        mount.energy = 100;
        mount.level = 40;
        mount.equipped = true;
        mount.capacities = vec![9];
        realm.inventories.mounts_mut().insert(mount);
        let (tx1, rx1) = std::sync::mpsc::channel();
        realm.presence.open(1, tx1);
        let (tx2, rx2) = std::sync::mpsc::channel();
        realm.presence.open(2, tx2);
        let mut bow = trader(&mut realm, 1, 1);
        let _breeze = trader(&mut realm, 2, 2);
        heard(&rx1);
        heard(&rx2);
        realm.handle(&mut bow, "Rr");
        let seen = |rx: &std::sync::mpsc::Receiver<ServerMessage>| {
            heard(rx).into_iter().find_map(|m| match m {
                ServerMessage::MapActors(changes) => changes.into_iter().find_map(|c| match c {
                    retro_protocol::map::ActorChange::Change(a) if a.id() == Some(1) => {
                        Some(a.mount().map(str::to_owned))
                    }
                    _ => None,
                }),
                _ => None,
            })
        };
        assert_eq!(seen(&rx2), Some(Some("10,-1,-1,-1".to_owned())), "the mount color, then the colors of the rider");
        assert_eq!(seen(&rx1), Some(Some("10,-1,-1,-1".to_owned())), "the rider sees it too");
        // entering the map again while riding shows the mount in the actors sent
        let entry = realm.handle(&mut bow, "GI").messages;
        let ServerMessage::MapActors(changes) = &entry[0] else { panic!("{entry:?}") };
        let rider = changes.iter().find_map(|c| match c {
            retro_protocol::map::ActorChange::Enter(a) if a.id() == Some(1) => Some(a.mount().map(str::to_owned)),
            _ => None,
        });
        assert_eq!(rider, Some(Some("10,-1,-1,-1".to_owned())));
        realm.handle(&mut bow, "Rr");
        assert_eq!(seen(&rx2), Some(None), "on foot the mount field is empty");
    }
}

#[cfg(test)]
mod paddock_tests {
    use super::super::test_support::*;
    use super::*;

    #[test]
    fn entering_a_map_with_a_paddock_gets_its_notice_and_a_map_without_one_gets_none() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        let map = realm.start.0;
        let mut s = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut s, &format!("AT{ticket}"));
        realm.handle(&mut s, "AS1");
        realm.handle(&mut s, "GC1");
        let plain = realm.handle(&mut s, "GI").messages;
        assert!(!plain.iter().any(|m| matches!(m, ServerMessage::PaddockNotice(_))));
        let mut again = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        again.paddocks = crate::paddocks::Paddocks::parse(&format!("{map}:50:20:800000:60:70:10;20:5\n")).unwrap();
        let mut s = Session::new(SERVER);
        let ticket = again.ticket("conta", SERVER);
        again.handle(&mut s, &format!("AT{ticket}"));
        again.handle(&mut s, "AS1");
        again.handle(&mut s, "GC1");
        let entered = again.handle(&mut s, "GI").messages;
        assert!(entered.contains(&ServerMessage::PaddockNotice("0;800000;20;5;;".into())), "{entered:?}");
    }
}
