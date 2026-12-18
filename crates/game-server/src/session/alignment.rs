//! Alignment, honor and conquest packets (spec 41 §28): `GP` (wings), `Cb`, `CB`, `CW`, `CIJ` and `CFJ`, and the changes of
//! side and honor the dialogs, the console and the fights make.

use super::*;
use crate::alignment::{self, HonorChange, Standing, WingsAnswer};
use crate::chat;
use crate::conquest::Conquest;
use crate::session::dialog::im_message;

/// The code of the notice of honor won, lost, and of a grade reached or lost (the amount or the grade follows).
const HONOR_WON: &str = "080";
const HONOR_LOST: &str = "081";
const GRADE_UP: &str = "082";
const GRADE_DOWN: &str = "083";

/// The subarea and the area of a map: the subarea of the positions of the maps and the area of the subarea table, or the
/// area of the map for both when the data has no subarea for it (a stand-in).
pub(super) fn subarea_of(world: &World, map: u32) -> Option<(u32, u32)> {
    let known = world.presence.map_positions.get(&map).map(|p| p.subarea).filter(|s| *s != 0);
    if let Some(subarea) = known {
        let area = world.presence.conquest.area_of(subarea).or_else(|| u32::try_from(chat::area_of(map)).ok())?;
        return Some((subarea, area));
    }
    let area = u32::try_from(chat::area_of(map)).ok()?;
    Some((area, area))
}

/// The notices of a change of honor.
pub(super) fn honor_notices(change: HonorChange, gained: bool) -> Vec<ServerMessage> {
    let mut out = vec![im_message(if gained { HONOR_WON } else { HONOR_LOST }, Some(change.amount.to_string()))];
    if let Some(grade) = change.new_grade {
        out.push(im_message(if gained { GRADE_UP } else { GRADE_DOWN }, Some(grade.to_string())));
    }
    out
}

impl Session {
    /// Tells `target` these messages: in the reply when it is the speaker, else through the presence.
    fn tell(&self, target: CharacterId, messages: Vec<ServerMessage>, world: &World, out: &mut Vec<ServerMessage>) {
        if Some(target) == self.selected {
            out.extend(messages);
        } else {
            for message in messages {
                world.presence.send_to_player(target, message);
            }
        }
    }

    /// The standing of `target` changed: the map sees its new look and the character its new sheet. Returns the sheet.
    pub(super) fn standing_shown(&self, target: CharacterId, world: &mut World) -> Option<ServerMessage> {
        let c = world.characters.get(target)?;
        let st = c.standing;
        let sheet = ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories, world.items)));
        world.presence.show_alignment(target, i64::from(st.side), i64::from(st.shown_grade()), st.shown_dishonor());
        Some(sheet)
    }

    /// The character `target` joins `side` (1 to 3) or leaves its side (0): honor and dishonor start again. It gets `ZC`
    /// and its sheet (and `BN` when it leaves, as the game does); the map sees the wings. A side that is none of those is
    /// refused (false).
    pub(super) fn change_side(
        &mut self,
        target: CharacterId,
        side: u8,
        world: &mut World,
        out: &mut Vec<ServerMessage>,
    ) -> bool {
        if side != alignment::NEUTRAL && !alignment::is_side(side) {
            return false;
        }
        let Some(c) = world.characters.get_mut(target) else {
            return false;
        };
        c.standing = if side == alignment::NEUTRAL { Standing::default() } else { Standing::joined(side) };
        let mut messages = vec![ServerMessage::AlignmentChanged(i32::from(side))];
        messages.extend(self.standing_shown(target, world));
        if side == alignment::NEUTRAL {
            messages.push(ServerMessage::Nothing);
        }
        self.tell(target, messages, world, out);
        true
    }

    /// Honor won (`gained`) or lost by `target`: its notices and its sheet. Nothing for a neutral character or one the
    /// server does not know.
    pub(super) fn change_honor(
        &mut self,
        target: CharacterId,
        amount: u32,
        gained: bool,
        world: &mut World,
        out: &mut Vec<ServerMessage>,
    ) {
        let Some(c) = world.characters.get_mut(target) else {
            return;
        };
        let change = if gained { c.standing.gain_honor(amount) } else { c.standing.lose_honor(amount) };
        let Some(change) = change else {
            return;
        };
        let mut messages = honor_notices(change, gained);
        if change.new_grade.is_some() {
            messages.extend(self.standing_shown(target, world));
        } else if let Some(c) = world.characters.get(target) {
            messages.push(ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories, world.items))));
        }
        self.tell(target, messages, world, out);
    }

    /// `GP<kind>`: the wings. `*` asks what turning them off costs (`GIP`), `+` and `-` turn them on and off (the map sees
    /// the change and the sheet comes again); a neutral character, or a kind the game does not know, gets `BN`.
    pub(super) fn wings(&mut self, kind: char, world: &mut World) -> Reply {
        let Some(id) = self.selected else {
            return Reply::default();
        };
        let Some(c) = world.characters.get_mut(id) else {
            return Reply::default();
        };
        let messages = match c.standing.toggle_wings(kind) {
            WingsAnswer::Refused => vec![ServerMessage::Nothing],
            WingsAnswer::Cost(honor) => vec![ServerMessage::WingsCost(honor)],
            WingsAnswer::Changed => self.standing_shown(id, world).into_iter().collect(),
        };
        Reply { messages, close: false }
    }

    /// The subarea and the area of the map the character stands on. The subarea comes from the positions of the maps (the
    /// dump) and its area from the subarea table; a map the data does not give falls back to the area of the map standing
    /// for both (a stand-in), None when that is not known either.
    pub(super) fn subarea_here(&self, world: &World) -> Option<(u32, u32)> {
        let (map, _) = self.place?;
        subarea_of(world, map)
    }

    fn side_and_grade(&self, world: &World) -> (u8, u8) {
        self.selected.and_then(|id| world.characters.get(id)).map_or((0, 0), |c| (c.standing.side, c.standing.grade()))
    }

    /// `Cb`: the share of the world and of the area of the map that the side of the character holds.
    pub(super) fn conquest_balance(&self, world: &World) -> Reply {
        let (side, _) = self.side_and_grade(world);
        let Some((_, area)) = self.subarea_here(world) else {
            return Reply::default();
        };
        let conquest = &world.presence.conquest;
        let answer = ServerMessage::ConquestBalance {
            world: conquest.balance_world(side),
            area: conquest.balance_area(area, side),
        };
        Reply { messages: vec![answer], close: false }
    }

    /// `CB`: the bonus of the alignment: the world share, the share of the grade and the world share again, each one for
    /// experience, drops and gathering.
    pub(super) fn conquest_bonus(&self, world: &World) -> Reply {
        let (side, grade) = self.side_and_grade(world);
        let answer = ServerMessage::ConquestBonus {
            world: world.presence.conquest.balance_world(side),
            rank: Conquest::grade_bonus(grade),
        };
        Reply { messages: vec![answer], close: false }
    }

    /// `CWJ` and `CWV`: the world map of the conquest, once for each of the two cities.
    pub(super) fn conquest_world(&self, kind: char, world: &World) -> Reply {
        if !matches!(kind, 'J' | 'V') {
            return Reply::default();
        }
        let conquest = &world.presence.conquest;
        let messages = [alignment::BONTA, alignment::BRAKMAR]
            .into_iter()
            .map(|side| ServerMessage::ConquestWorld(conquest.world_text(side, None)))
            .collect();
        Reply { messages, close: false }
    }

    /// `CIJ`: the state of the prism of the subarea of the map: none (`-3`), in a fight (`-2`) or standing (`-1`). The
    /// lists of attackers and defenders of a prism in a fight come with it, to the characters of its side.
    pub(super) fn prism_info(&self, world: &World) -> Reply {
        let Some((subarea, _)) = self.subarea_here(world) else {
            return Reply::default();
        };
        let text = world.presence.conquest.state_text(subarea);
        let mut messages = self.prism_fight_lists(subarea, world);
        messages.push(ServerMessage::PrismState(text.to_owned()));
        Reply { messages, close: false }
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::*;
    use super::*;
    use std::sync::mpsc::Receiver;

    fn heard(rx: &Receiver<ServerMessage>) -> Vec<ServerMessage> {
        rx.try_iter().collect()
    }

    /// Two characters in the game on map 10294 (the island, area 45): Bow and Cris.
    fn pair() -> (Realm, [Session; 2], [Receiver<ServerMessage>; 2]) {
        let mut realm = Realm::new("ana:Bow:2:0:7:-1:-1:-1\nbia:Cris:2:0:7:-1:-1:-1\n");
        realm.maps = MapIndex::with(&[(10294, "synthetic", "ab"), (1002, "synthetic", "")]);
        realm.start = (10294, 200);
        let mut sessions = Vec::new();
        let mut rxs = Vec::new();
        for (i, account) in ["ana", "bia"].into_iter().enumerate() {
            let (tx, rx) = std::sync::mpsc::channel();
            realm.presence.open(i as u64 + 1, tx);
            let mut s = Session::linked(SERVER, i as u64 + 1);
            let ticket = realm.ticket(account, SERVER);
            realm.handle(&mut s, &format!("AT{ticket}"));
            realm.handle(&mut s, &format!("AS{}", i + 1));
            realm.handle(&mut s, "GC1");
            realm.handle(&mut s, "GI");
            sessions.push(s);
            rxs.push(rx);
        }
        for rx in &rxs {
            heard(rx);
        }
        let [a, b] = <[Session; 2]>::try_from(sessions).ok().unwrap();
        let [x, y] = <[Receiver<ServerMessage>; 2]>::try_from(rxs).ok().unwrap();
        (realm, [a, b], [x, y])
    }

    fn standing(realm: &Realm, id: i64) -> Standing {
        realm.characters.get(CharacterId(id)).unwrap().standing
    }

    fn change_for(rx: &Receiver<ServerMessage>) -> Option<(i64, i64, bool)> {
        heard(rx).into_iter().find_map(|m| match m {
            ServerMessage::MapActors(v) => v.into_iter().find_map(|c| match c {
                ActorChange::Change(a) if a.name() == "Bow" => a.alignment(),
                _ => None,
            }),
            _ => None,
        })
    }

    #[test]
    fn a_neutral_character_gets_bn_for_the_wings() {
        let (mut realm, [mut a, ..], _) = pair();
        for kind in ["GP*", "GP+", "GP-"] {
            assert_eq!(realm.handle(&mut a, kind).messages, vec![ServerMessage::Nothing], "{kind}");
        }
    }

    #[test]
    fn joining_a_side_sends_zc_and_the_sheet_and_shows_the_wings_to_the_map() {
        let (mut realm, [mut a, _], [rx_a, rx_b]) = pair();
        let mut out = Vec::new();
        let mut world = world_of(&mut realm);
        assert!(a.change_side(CharacterId(1), alignment::BONTA, &mut world, &mut out));
        assert_eq!(out[0], ServerMessage::AlignmentChanged(1));
        let ServerMessage::Stats(sheet) = &out[1] else { panic!("the sheet comes second: {out:?}") };
        let given = sheet.alignment().unwrap();
        assert_eq!((given.side, given.grade, given.honor, given.wings), (1, 1, 0, true));
        assert_eq!(out.len(), 2);
        assert_eq!(change_for(&rx_b), Some((1, 1, false)), "the others see the side and grade 1");
        assert!(change_for(&rx_a).is_some(), "the map includes the character itself");
        assert!(!a.change_side(CharacterId(1), 4, &mut world, &mut out), "side 4 does not exist");
        assert_eq!(standing(&realm, 1).side, 1);
    }

    #[test]
    fn leaving_a_side_clears_honor_and_dishonor_and_answers_bn() {
        let (mut realm, [mut a, _], _) = pair();
        let mut out = Vec::new();
        let mut world = world_of(&mut realm);
        a.change_side(CharacterId(1), alignment::BRAKMAR, &mut world, &mut out);
        a.change_honor(CharacterId(1), 700, true, &mut world, &mut Vec::new());
        out.clear();
        assert!(a.change_side(CharacterId(1), alignment::NEUTRAL, &mut world, &mut out));
        assert_eq!(out[0], ServerMessage::AlignmentChanged(0));
        assert_eq!(out.last(), Some(&ServerMessage::Nothing));
        assert_eq!(standing(&realm, 1), Standing::default());
    }

    #[test]
    fn the_wings_cost_is_asked_paid_and_taken_back() {
        let (mut realm, [mut a, _], [_, rx_b]) = pair();
        {
            let mut world = world_of(&mut realm);
            a.change_side(CharacterId(1), alignment::BONTA, &mut world, &mut Vec::new());
            a.change_honor(CharacterId(1), 2000, true, &mut world, &mut Vec::new());
        }
        heard(&rx_b);
        assert_eq!(realm.handle(&mut a, "GP*").messages, vec![ServerMessage::WingsCost(100)]);
        let off = realm.handle(&mut a, "GP-").messages;
        let ServerMessage::Stats(sheet) = &off[0] else { panic!("{off:?}") };
        let given = sheet.alignment().unwrap();
        assert_eq!(
            (given.honor, given.wings, given.grade),
            (1900, false, 3),
            "5 percent paid, the sheet keeps the grade"
        );
        assert_eq!(change_for(&rx_b), Some((1, 0, false)), "without the wings the others see no grade");
        let on = realm.handle(&mut a, "GP+").messages;
        assert!(matches!(on[0], ServerMessage::Stats(_)));
        assert_eq!(change_for(&rx_b), Some((1, 3, false)));
        assert_eq!(realm.handle(&mut a, "GPx").messages, vec![ServerMessage::Nothing]);
    }

    #[test]
    fn honor_notices_name_the_amount_and_the_new_grade() {
        let (mut realm, [mut a, _], _) = pair();
        let mut world = world_of(&mut realm);
        a.change_side(CharacterId(1), alignment::BONTA, &mut world, &mut Vec::new());
        let mut out = Vec::new();
        a.change_honor(CharacterId(1), 600, true, &mut world, &mut out);
        assert_eq!(out[0], im_message("080", Some("600".into())));
        assert_eq!(out[1], im_message("082", Some("2".into())));
        assert!(matches!(out.last(), Some(ServerMessage::Stats(_))));
        out.clear();
        a.change_honor(CharacterId(1), 200, false, &mut world, &mut out);
        assert_eq!(out[0], im_message("081", Some("200".into())));
        assert_eq!(out[1], im_message("083", Some("1".into())));
        assert_eq!(standing(&realm, 1).honor, 400);
    }

    #[test]
    fn the_neutral_gets_no_honor_and_the_other_connection_hears_what_happens_to_it() {
        let (mut realm, [mut a, _], [_, rx_b]) = pair();
        let mut world = world_of(&mut realm);
        let mut out = Vec::new();
        a.change_honor(CharacterId(1), 50, true, &mut world, &mut out);
        assert!(out.is_empty());
        // Bow changes Cris: Cris is not the speaker, so the messages go through its connection
        a.change_side(CharacterId(2), alignment::MERCENARY, &mut world, &mut out);
        assert!(out.is_empty());
        let told = heard(&rx_b);
        assert!(told.contains(&ServerMessage::AlignmentChanged(3)), "{told:?}");
    }

    #[test]
    fn the_conquest_questions_answer_from_what_the_sides_hold() {
        let (mut realm, [mut a, _], _) = pair();
        assert_eq!(
            realm.handle(&mut a, "Cb").messages,
            vec![ServerMessage::ConquestBalance { world: 0, area: 0 }],
            "nothing held yet"
        );
        {
            let mut world = world_of(&mut realm);
            a.change_side(CharacterId(1), alignment::BONTA, &mut world, &mut Vec::new());
        }
        realm.presence.conquest.hold(450, 45, 1, 10_294);
        realm.presence.conquest.hold(451, 45, 2, 0);
        assert_eq!(
            realm.handle(&mut a, "Cb").messages,
            vec![ServerMessage::ConquestBalance { world: 0, area: 50 }],
            "one of two subareas of the area; 10 / 4 = 2 for the world, a fifth of a percent"
        );
        assert_eq!(realm.handle(&mut a, "CB").messages, vec![ServerMessage::ConquestBonus { world: 0, rank: 1 }]);
        let worlds = realm.handle(&mut a, "CWJ").messages;
        assert_eq!(worlds.len(), 2);
        assert_eq!(worlds[0], ServerMessage::ConquestWorld("0|2|0|450,1,0,10294,1;451,2,0,0,1|0|0|".into()));
        assert!(realm.handle(&mut a, "CWX").messages.is_empty());
    }

    #[test]
    fn the_prism_questions_know_no_prism_fight_yet() {
        let (mut realm, [mut a, _], _) = pair();
        assert_eq!(realm.handle(&mut a, "CIJ").messages, vec![ServerMessage::PrismState("-3".into())]);
        realm.presence.conquest.hold(45, 45, 1, 10_294);
        assert_eq!(realm.handle(&mut a, "CIJ").messages, vec![ServerMessage::PrismState("-1".into())]);
        assert!(realm.handle(&mut a, "CFJ").messages.is_empty());
    }

    #[test]
    fn the_zaapi_costs_ten_to_the_city_it_serves_and_twenty_to_the_others() {
        assert_eq!(super::super::zaap::zaapi_price(1, 1), 10);
        assert_eq!(super::super::zaap::zaapi_price(0, 1), 20);
        assert_eq!(super::super::zaap::zaapi_price(2, 1), 20);
    }
}
