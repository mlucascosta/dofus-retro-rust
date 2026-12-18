//! The mount stable and the mount certificate in the session (spec 52 §5): opening the stable, and the moves between the
//! certificate, the stable and the equipped place. The state of a mount is in `crate::mounts`.

use super::mount::{dismount, text};
use super::*;
use crate::mount_colors::CERTIFICATES;
use crate::mounts;

/// The item type of a mount certificate.
const CERTIFICATE_TYPE: u32 = 97;
/// The effects of a certificate: the number of the mount, the name of the owner, the name of the mount.
const EFFECT_MOUNT: &str = "3e3";
const EFFECT_OWNER: &str = "3e4";
const EFFECT_NAME: &str = "3e5";
/// The paddock the stable of the dialog action belongs to (spec 52 §5.3), and the one for the map 10332.
const DEFAULT_PADDOCK: u32 = 8743;
const OTHER_PADDOCK: u32 = 8848;
const OTHER_PADDOCK_MAP: u32 = 10332;

/// The dishonor from which the game turns a character away from the pen.
const PEN_DISHONOR_LIMIT: u32 = 5;

/// The text of the effects of the certificate of a mount (spec 52 §5.2).
pub(crate) fn certificate_effects(owner: &str, mount: &mounts::Mount) -> String {
    format!(
        "{EFFECT_OWNER}####{owner},{EFFECT_NAME}####{},{EFFECT_MOUNT}#{:x}###0d0+{}",
        mount.name, mount.id, mount.id
    )
}

/// The model a certificate of the color has, and the color of a certificate model.
pub(crate) fn certificate_color(model: u32) -> Option<u32> {
    CERTIFICATES.iter().find(|(_, m)| *m == model).map(|(color, _)| *color)
}

/// A certificate won (a fight drop): a new mount of the color of the model at its best, owned by `owner`, and the
/// certificate that carries it, in the bag as a new object of its own. None when the model is not a certificate.
pub(crate) fn win_certificate(world: &mut World, owner: &str, model: u32) -> Option<u32> {
    let color = certificate_color(model)?;
    let id = world.inventories.mounts().next_id();
    let mut mount = mounts::Mount::new(id, owner, color, u8::try_from(world.clock_ms % 2).unwrap_or(0), false);
    mount.to_max();
    let effects = certificate_effects(owner, &mount);
    world.inventories.mounts_mut().insert(mount);
    Some(world.inventories.add(owner, model, 1, &effects))
}

/// The number of the mount a certificate carries (its effect `3e3`), if the text has one.
pub(crate) fn certificate_mount(effects: &str) -> Option<u32> {
    effects.split(',').find_map(|e| {
        let mut fields = e.split('#');
        (fields.next() == Some(EFFECT_MOUNT)).then(|| u32::from_str_radix(fields.next()?, 16).ok()).flatten()
    })
}

/// The paddock of the stable the dialog action opens (spec 52 §5.3): fixed by the map the character stands on.
fn action_paddock(map: u32) -> u32 {
    if map == OTHER_PADDOCK_MAP {
        OTHER_PADDOCK
    } else {
        DEFAULT_PADDOCK
    }
}

fn entry(mount: &mut mounts::Mount, now: i64) -> ServerMessage {
    let kind = if mount.size == 50 { '~' } else { '+' };
    ServerMessage::StableEntry { kind, text: mount.packet(now) }
}

impl Session {
    /// The paddock whose stable a move works on: the one of the map of the character, or the fixed one (spec 52 §5.4).
    pub(super) fn stable_paddock(&self, world: &World) -> Option<u32> {
        let map = self.place?.0;
        if world.paddocks.get(map).is_some() {
            return Some(map);
        }
        Some(action_paddock(map)).filter(|p| world.paddocks.get(*p).is_some())
    }

    /// Opens the stable (the dialog action): `ECK16` with the mounts of the character, then the young ones.
    pub(super) fn stable_open(&mut self, world: &mut World) -> Vec<ServerMessage> {
        let Some(name) = self.selected.and_then(|id| world.characters.get(id)).map(|c| c.name.clone()) else {
            return Vec::new();
        };
        // the game turns a very dishonored character away from the pen (`Im183`)
        if self
            .selected
            .and_then(|id| world.characters.get(id))
            .is_some_and(|c| c.standing.dishonor >= PEN_DISHONOR_LIMIT)
        {
            return vec![super::dialog::im_message("183", None)];
        }
        let Some(map) = self.place.map(|(m, _)| action_paddock(m)).filter(|p| world.paddocks.get(*p).is_some()) else {
            return Vec::new();
        };
        let now = super::pet::now(world);
        let births = self.park_births(world, map, &name);
        let ids: Vec<u32> = world.inventories.mounts().stabled(&name, map).iter().map(|m| m.id).collect();
        let pen: Vec<u32> = world.inventories.mounts().raised(&name, map).iter().map(|m| m.id).collect();
        let raising: Vec<String> = pen
            .into_iter()
            .filter_map(|id| world.inventories.mounts_mut().get_mut(id).map(|m| m.packet(now)))
            .collect();
        let mut grown = Vec::new();
        let mut young = Vec::new();
        for id in ids {
            if let Some(m) = world.inventories.mounts_mut().get_mut(id) {
                let packet = m.packet(now);
                if m.size == 50 {
                    young.push(packet);
                } else {
                    grown.push(packet);
                }
            }
        }
        self.stable = true;
        let mut out = vec![ServerMessage::StableOpened(format!("{}~{}", grown.join(";"), raising.join(";")))];
        out.extend(births);
        out.extend(young.into_iter().map(|text| ServerMessage::StableEntry { kind: '~', text }));
        out
    }

    /// `Er<action><number>`: the moves of a mount (spec 52 §5.4).
    pub(super) fn stable_move(&mut self, action: char, number: u32, world: &mut World) -> Reply {
        if !self.stable {
            return Reply::default();
        }
        let (Some(cid), Some(map)) = (self.selected, self.stable_paddock(world)) else { return Reply::default() };
        let Some(owner) = world.characters.get(cid).map(|c| c.name.clone()) else { return Reply::default() };
        let now = super::pet::now(world);
        let info = |code: &str| ServerMessage::Info { code: code.into(), params: None };
        let full = world.inventories.mounts().stabled(&owner, map).len() >= mounts::STABLE_SIZE;
        let mut out = Vec::new();
        match action {
            'C' => {
                let Some(item) = world.inventories.of(&owner).into_iter().find(|i| i.id == number) else {
                    return Reply::default();
                };
                if full {
                    return Reply { messages: vec![info("1105")], close: false };
                }
                let Some(id) =
                    certificate_mount(&item.effects).filter(|id| world.inventories.mounts().in_certificate(*id))
                else {
                    return Reply::default();
                };
                world.inventories.take(&owner, item.id, item.quantity);
                out.push(ServerMessage::ItemRemoved(item.id));
                if let Some(m) = world.inventories.mounts_mut().get_mut(id) {
                    m.owner = owner.clone();
                    m.stable = Some(map);
                    out.push(entry(m, now));
                }
            }
            'c' => {
                let Some(m) = world
                    .inventories
                    .mounts_mut()
                    .get_mut(number)
                    .filter(|m| m.owner == owner && m.stable == Some(map) && !m.raising)
                else {
                    return Reply::default();
                };
                let Some((_, model)) = CERTIFICATES.iter().find(|(color, _)| *color == m.color) else {
                    return Reply::default();
                };
                let (model, effects) = (*model, certificate_effects(&owner, m));
                m.stable = None;
                let object = world.inventories.add(&owner, model, 1, &effects);
                if let Some(item) = world.inventories.of(&owner).into_iter().find(|i| i.id == object) {
                    out.push(ServerMessage::ItemsAdded(vec![item]));
                }
                out.push(ServerMessage::StableEntry { kind: '-', text: number.to_string() });
            }
            'g' => {
                let in_stable = world
                    .inventories
                    .mounts()
                    .get(number)
                    .is_some_and(|m| m.owner == owner && m.stable == Some(map) && !m.raising);
                if !in_stable {
                    return Reply { messages: vec![info("1104")], close: false };
                }
                if world.inventories.mounts().equipped_of(&owner).is_some() {
                    return Reply { messages: vec![ServerMessage::Nothing], close: false };
                }
                if let Some(m) = world.inventories.mounts_mut().get_mut(number) {
                    m.stable = None;
                    m.equipped = true;
                }
                out.extend(text(world, &owner).map(ServerMessage::MountEquipped));
                out.push(ServerMessage::StableEntry { kind: '-', text: number.to_string() });
                out.push(ServerMessage::MountExperienceShare(world.characters.get(cid).map_or(0, |c| c.mount_share)));
            }
            'p' => {
                if world.inventories.mounts().equipped_of(&owner).map(|m| m.id) != Some(number) {
                    return Reply::default();
                }
                if full {
                    return Reply { messages: vec![info("1105")], close: false };
                }
                out.extend(dismount(world, &owner));
                world.inventories.mounts_mut().set_riding(&owner, false);
                if let Some(m) = world.inventories.mounts_mut().get_mut(number) {
                    m.equipped = false;
                    m.stable = Some(map);
                    out.push(entry(m, now));
                }
                out.push(ServerMessage::MountOff);
                out.push(ServerMessage::MountExperienceShare(world.characters.get(cid).map_or(0, |c| c.mount_share)));
            }
            _ => return Reply::default(),
        }
        crate::persist::save(world);
        Reply { messages: out, close: false }
    }

    /// `EV` with the stable open: the exchange ends and the certificates whose mount does not exist leave the bag.
    pub(super) fn stable_leave(&mut self, world: &mut World) -> Reply {
        self.stable = false;
        let mut out = vec![ServerMessage::ExchangeEnded(String::new())];
        let Some(owner) = self.selected.and_then(|id| world.characters.get(id)).map(|c| c.name.clone()) else {
            return Reply { messages: out, close: false };
        };
        let dead: Vec<(u32, u32)> = world
            .inventories
            .of(&owner)
            .into_iter()
            .filter(|i| world.items.get(i.model).is_some_and(|m| m.kind == CERTIFICATE_TYPE))
            .filter(|i| certificate_mount(&i.effects).is_none_or(|id| world.inventories.mounts().get(id).is_none()))
            .map(|i| (i.id, i.quantity))
            .collect();
        for (id, quantity) in dead {
            world.inventories.take(&owner, id, quantity);
            out.push(ServerMessage::ItemRemoved(id));
        }
        crate::persist::save(world);
        Reply { messages: out, close: false }
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::*;
    use super::*;
    use crate::mounts::Mount;

    /// A paddock on the map 8743 (the one of the stable action) and one on the synthetic map of Bow.
    const PADDOCKS: &str = "8743:50:20:800000:60:70:10;20:5\n";

    /// Bow at the teacher, who opens the stable with the answer 9301, with the certificate model 7811 (type 97).
    fn stable_realm() -> (Realm, Session) {
        let (mut realm, s) = teaching();
        realm.dialogs = crate::dialogs::Dialogs::parse("N7004:9201\nQ9201::9301\nR9301:S\n").unwrap();
        realm.paddocks = crate::paddocks::Paddocks::parse(PADDOCKS).unwrap();
        realm.items = crate::items::ItemTable::parse("7811:97:1:1:0::\n9101:10:1:1:40::\n").unwrap();
        (realm, s)
    }

    fn open(realm: &mut Realm, s: &mut Session) -> Vec<ServerMessage> {
        answer_first(realm, s, 9301)
    }

    fn mount(id: u32, size: u32) -> Mount {
        let mut m = Mount::new(id, "Bow", 10, 0, false);
        m.name = format!("Rex{id}");
        m.size = size;
        m
    }

    fn stabled(realm: &mut Realm, id: u32, size: u32) {
        let mut m = mount(id, size);
        m.stable = Some(8743);
        realm.inventories.mounts_mut().insert(m);
    }

    #[test]
    fn a_certificate_won_in_a_fight_carries_a_new_mount_at_its_best() {
        let (mut realm, _s) = stable_realm();
        let before = realm.inventories.mounts().len();
        let mut world = world_of(&mut realm);
        let object = win_certificate(&mut world, "Bow", 7811).unwrap();
        let item = world.inventories.of("Bow").into_iter().find(|i| i.id == object).unwrap();
        let number = certificate_mount(&item.effects).expect("the effects name the mount");
        let mount = world.inventories.mounts().get(number).unwrap();
        assert_eq!((mount.color, mount.owner.as_str(), mount.level), (10, "Bow", mounts::MAX_LEVEL));
        assert_eq!((mount.love, mount.endurance), (10_000, 10_000));
        assert_eq!((mount.energy, mount.maturity), (mount.max_energy(), mount.max_maturity()));
        assert!(world.inventories.mounts().in_certificate(number), "in no stable and not equipped: in the certificate");
        assert_eq!(world.inventories.mounts().len(), before + 1);
        assert_eq!(win_certificate(&mut world, "Bow", 9101), None, "an object that is not a certificate");
        let second = win_certificate(&mut world, "Bow", 7811).unwrap();
        assert_ne!(second, object, "each certificate has its own mount, so its own object");
    }

    #[test]
    fn the_effects_of_a_certificate_carry_the_mount_the_owner_and_the_name_and_read_back() {
        let m = mount(5, 100);
        let effects = certificate_effects("Bow", &m);
        assert_eq!(effects, "3e4####Bow,3e5####Rex5,3e3#5###0d0+5");
        assert_eq!(certificate_mount(&effects), Some(5));
        assert_eq!(certificate_mount("3e3#ff###0d0+255"), Some(255));
        assert_eq!(certificate_mount("3e4####Bow"), None);
        assert_eq!(certificate_mount(""), None);
    }

    #[test]
    fn the_action_opens_the_stable_with_the_mounts_of_the_player_and_the_young_ones_after() {
        let (mut realm, mut s) = stable_realm();
        stabled(&mut realm, 1, 100);
        stabled(&mut realm, 2, 50);
        let mut other = mount(3, 100);
        other.owner = "Belle".into();
        other.stable = Some(8743);
        realm.inventories.mounts_mut().insert(other);
        let out = open(&mut realm, &mut s);
        let first = realm.inventories.mounts_mut().get_mut(1).unwrap().parse(super::super::pet::unix_ms(), -1);
        assert_eq!(out[0], ServerMessage::DialogEnded);
        assert!(
            matches!(&out[1], ServerMessage::StableOpened(t) if t.starts_with("1:10:") && t.ends_with('~') && !t.contains(';')),
            "{out:?}"
        );
        assert!(
            matches!(&out[2], ServerMessage::StableEntry { kind: '~', text } if text.starts_with("2:10:")),
            "{out:?}"
        );
        assert_eq!(out.len(), 3, "the mount of another player is not listed: {out:?}");
        assert!(first.starts_with("1:10:"));
    }

    #[test]
    fn a_character_with_five_dishonor_is_turned_away_from_the_pen() {
        let (mut realm, mut s) = stable_realm();
        let id = realm.characters.named("Bow").unwrap().id;
        realm.characters.get_mut(id).unwrap().standing.dishonor = 4;
        assert!(matches!(open(&mut realm, &mut s)[1], ServerMessage::StableOpened(_)));
        let (mut realm, mut s) = stable_realm();
        realm.characters.get_mut(id).unwrap().standing.dishonor = 5;
        let out = open(&mut realm, &mut s);
        assert_eq!(out, vec![ServerMessage::DialogEnded, super::super::dialog::im_message("183", None)]);
    }

    #[test]
    fn without_the_paddock_nothing_opens_and_the_moves_are_ignored() {
        let (mut realm, mut s) = stable_realm();
        realm.paddocks = crate::paddocks::Paddocks::default();
        stabled(&mut realm, 1, 100);
        assert_eq!(open(&mut realm, &mut s), vec![ServerMessage::DialogEnded]);
        assert!(realm.handle(&mut s, "Erg1").messages.is_empty());
        // with the paddock but before the stable is opened the moves are ignored too
        let (mut realm, mut s) = stable_realm();
        stabled(&mut realm, 1, 100);
        assert!(realm.handle(&mut s, "Erg1").messages.is_empty());
        assert!(realm.inventories.mounts().equipped_of("Bow").is_none());
    }

    #[test]
    fn a_certificate_goes_to_the_stable_and_back_with_the_same_mount() {
        let (mut realm, mut s) = stable_realm();
        let m = mount(7, 100);
        let effects = certificate_effects("Bow", &m);
        realm.inventories.mounts_mut().insert(m);
        let item = realm.inventories.give("Bow", 7811, 1, &effects);
        open(&mut realm, &mut s);
        let out = realm.handle(&mut s, &format!("ErC{item}")).messages;
        assert_eq!(out[0], ServerMessage::ItemRemoved(item));
        assert!(
            matches!(&out[1], ServerMessage::StableEntry { kind: '+', text } if text.starts_with("7:10:")),
            "{out:?}"
        );
        assert!(realm.inventories.of("Bow").iter().all(|i| i.id != item), "the certificate is gone");
        assert_eq!(realm.inventories.mounts().get(7).unwrap().stable, Some(8743));
        assert!(!realm.inventories.mounts().in_certificate(7));
        // back to a certificate
        let back = realm.handle(&mut s, "Erc7").messages;
        let ServerMessage::ItemsAdded(items) = &back[0] else { panic!("{back:?}") };
        assert_eq!((items[0].model, items[0].effects.as_str()), (7811, "3e4####Bow,3e5####Rex7,3e3#7###0d0+7"));
        assert_eq!(back[1], ServerMessage::StableEntry { kind: '-', text: "7".into() });
        assert!(realm.inventories.mounts().in_certificate(7));
        assert_eq!(realm.handle(&mut s, "Erc7").messages, vec![], "no longer in the stable");
    }

    #[test]
    fn a_young_mount_enters_as_young_and_a_certificate_of_nothing_or_of_a_mount_elsewhere_does_nothing() {
        let (mut realm, mut s) = stable_realm();
        let young = mount(8, 50);
        let effects = certificate_effects("Bow", &young);
        realm.inventories.mounts_mut().insert(young);
        let item = realm.inventories.give("Bow", 7811, 1, &effects);
        let ghost = realm.inventories.give("Bow", 7811, 1, "3e3#63###0d0+99");
        let plain = realm.inventories.give("Bow", 9101, 1, "");
        stabled(&mut realm, 9, 100);
        let carried = realm.inventories.give("Bow", 7811, 1, &certificate_effects("Bow", &mount(9, 100)));
        open(&mut realm, &mut s);
        for id in [ghost, plain, carried, 4000] {
            assert!(realm.handle(&mut s, &format!("ErC{id}")).messages.is_empty(), "item {id}");
        }
        let out = realm.handle(&mut s, &format!("ErC{item}")).messages;
        assert!(matches!(&out[1], ServerMessage::StableEntry { kind: '~', .. }), "{out:?}");
    }

    #[test]
    fn a_full_stable_refuses_a_certificate_and_the_equipped_mount() {
        let (mut realm, mut s) = stable_realm();
        for id in 1..=100 {
            stabled(&mut realm, id, 100);
        }
        let m = mount(200, 100);
        let effects = certificate_effects("Bow", &m);
        realm.inventories.mounts_mut().insert(m);
        let item = realm.inventories.give("Bow", 7811, 1, &effects);
        let mut worn = mount(201, 100);
        worn.equipped = true;
        realm.inventories.mounts_mut().insert(worn);
        open(&mut realm, &mut s);
        let info = vec![ServerMessage::Info { code: "1105".into(), params: None }];
        assert_eq!(realm.handle(&mut s, &format!("ErC{item}")).messages, info);
        assert_eq!(realm.handle(&mut s, "Erp201").messages, info);
        assert!(realm.inventories.mounts().equipped_of("Bow").is_some());
        assert!(realm.inventories.of("Bow").iter().any(|i| i.id == item));
        // another player's mounts do not fill this player's stable
        let (mut realm, mut s) = stable_realm();
        for id in 1..=100 {
            let mut m = mount(id, 100);
            m.owner = "Belle".into();
            m.stable = Some(8743);
            realm.inventories.mounts_mut().insert(m);
        }
        let m = mount(200, 100);
        let effects = certificate_effects("Bow", &m);
        realm.inventories.mounts_mut().insert(m);
        let item = realm.inventories.give("Bow", 7811, 1, &effects);
        open(&mut realm, &mut s);
        assert_eq!(realm.handle(&mut s, &format!("ErC{item}")).messages.len(), 2);
    }

    #[test]
    fn a_mount_of_the_stable_is_equipped_only_without_another_one_and_sends_the_packets_of_the_game() {
        let (mut realm, mut s) = stable_realm();
        stabled(&mut realm, 1, 100);
        stabled(&mut realm, 2, 100);
        open(&mut realm, &mut s);
        assert_eq!(
            realm.handle(&mut s, "Erg77").messages,
            vec![ServerMessage::Info { code: "1104".into(), params: None }],
            "not in the stable"
        );
        realm.handle(&mut s, "Rx30");
        let out = realm.handle(&mut s, "Erg1").messages;
        assert!(matches!(&out[0], ServerMessage::MountEquipped(t) if t.starts_with("1:10:")), "{out:?}");
        assert_eq!(out[1], ServerMessage::StableEntry { kind: '-', text: "1".into() });
        assert_eq!(out[2], ServerMessage::MountExperienceShare(30));
        let carried = realm.inventories.mounts().equipped_of("Bow").unwrap();
        assert_eq!((carried.id, carried.stable), (1, None));
        assert_eq!(realm.handle(&mut s, "Erg2").messages, vec![ServerMessage::Nothing], "one mount at a time");
        assert_eq!(realm.inventories.mounts().get(2).unwrap().stable, Some(8743));
        // a mount of someone else is not in this player's stable
        let mut other = mount(3, 100);
        other.owner = "Belle".into();
        other.stable = Some(8743);
        realm.inventories.mounts_mut().insert(other);
        realm.inventories.mounts_mut().get_mut(1).unwrap().equipped = false;
        assert_eq!(
            realm.handle(&mut s, "Erg3").messages,
            vec![ServerMessage::Info { code: "1104".into(), params: None }]
        );
    }

    #[test]
    fn the_equipped_mount_goes_to_the_stable_getting_off_first() {
        let (mut realm, mut s) = stable_realm();
        let mut worn = mount(4, 100);
        worn.equipped = true;
        worn.maturity = worn.max_maturity();
        worn.energy = 100;
        realm.inventories.mounts_mut().insert(worn);
        realm.characters.get_mut(CharacterId(1)).unwrap().level = 60;
        realm.characters.get_mut(CharacterId(1)).unwrap().mount_share = 10;
        open(&mut realm, &mut s);
        realm.handle(&mut s, "Rr");
        assert!(realm.inventories.mounts().is_riding("Bow"));
        assert!(realm.handle(&mut s, "Erp9").messages.is_empty(), "not the equipped one");
        let out = realm.handle(&mut s, "Erp4").messages;
        assert!(matches!(&out[0], ServerMessage::MountEquipped(_)), "gets off first: {out:?}");
        assert_eq!(out[1], ServerMessage::MountRiding(false));
        assert!(out
            .iter()
            .any(|m| matches!(m, ServerMessage::StableEntry { kind: '+', text } if text.starts_with("4:10:"))));
        assert_eq!(&out[out.len() - 2..], [ServerMessage::MountOff, ServerMessage::MountExperienceShare(10)]);
        assert!(!realm.inventories.mounts().is_riding("Bow"));
        let kept = realm.inventories.mounts().get(4).unwrap();
        assert_eq!((kept.equipped, kept.stable), (false, Some(8743)));
        assert!(realm.inventories.mounts().equipped_of("Bow").is_none());
    }

    #[test]
    fn leaving_ends_the_exchange_and_takes_the_certificates_of_no_mount_out_of_the_bag() {
        let (mut realm, mut s) = stable_realm();
        let m = mount(6, 100);
        let alive = realm.inventories.give("Bow", 7811, 1, &certificate_effects("Bow", &m));
        realm.inventories.mounts_mut().insert(m);
        let dead = realm.inventories.give("Bow", 7811, 1, "3e3#63###0d0+99");
        let bare = realm.inventories.give("Bow", 7811, 1, "");
        let plain = realm.inventories.give("Bow", 9101, 1, "");
        open(&mut realm, &mut s);
        let out = realm.handle(&mut s, "EV").messages;
        assert_eq!(out[0], ServerMessage::ExchangeEnded(String::new()));
        let mut gone: Vec<u32> = out[1..]
            .iter()
            .filter_map(|m| if let ServerMessage::ItemRemoved(i) = m { Some(*i) } else { None })
            .collect();
        gone.sort_unstable();
        assert_eq!(gone, vec![dead, bare]);
        let left: Vec<u32> = realm.inventories.of("Bow").iter().map(|i| i.id).collect();
        assert!(left.contains(&alive) && left.contains(&plain) && !left.contains(&dead));
        assert!(realm.handle(&mut s, "Erg1").messages.is_empty(), "the stable is closed");
    }

    #[test]
    fn the_stable_survives_a_save_and_a_load() {
        use crate::persist::{load, save_parts};
        let (characters, store) = crate::persist::testing::stored("conta:Bow:2:0:60:-1:-1:-1\n");
        let mut inventories = crate::inventories::Inventories::default();
        let mut m = mount(4, 100);
        m.stable = Some(8743);
        inventories.mounts_mut().insert(m.clone());
        let (places, jobs, banks, known) = (
            crate::session::Places::default(),
            crate::gather::JobBook::default(),
            crate::bank::BankKamas::default(),
            crate::zaaps::KnownZaaps::default(),
        );
        save_parts(&characters, &places, &jobs, &inventories, &banks, &known, &crate::quests::QuestBooks::default())
            .unwrap();
        assert_eq!(load(store).unwrap().inventories.mounts().get(4), Some(&m));
    }
}
