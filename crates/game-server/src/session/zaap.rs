//! The zaaps (spec 41, section 24): the zaap object of a map saves the point on the zaap of the map, or opens the list of
//! the zaaps the character has learned, and a trip to a zaap of the list takes its price in kamas. The table of the
//! zaaps is read in spec 46, section 11.

use super::*;

use crate::maps::MapIndex;
use crate::zaaps::Zaap;

/// The graphics of the zaap object (spec 41, section 24).
const ZAAP_GRAPHICS: [u32; 4] = [7000, 7026, 7029, 4287];

/// The graphics of the zaapi object, the skill that opens its list, and the cells from the object to where the
/// character arrives (the cell below it).
const ZAAPI_GRAPHICS: [u32; 2] = [7030, 7031];
const ZAAPI_SKILL: u32 = 157;
const ZAAPI_ARRIVAL: i32 = 18;

/// The price of a zaapi trip: twenty kamas, ten for a character aligned with the city (spec 41, section 24 and 28).
const ZAAPI_PRICE: u64 = 20;
const ZAAPI_ALIGNED_PRICE: u64 = 10;

/// The skill that saves the point on the zaap of the map.
const SAVE_SKILL: u32 = 44;

/// The skill that opens the list of the zaaps.
const USE_SKILL: u32 = 114;

/// The info message of a zaap learned for the first time, and the one of a saved point.
const LEARNED_CODE: &str = "024";
const SAVED_CODE: &str = "06";

/// The price of a trip from one zaap to another, as the game computes it: ten kamas for each step of the map
/// coordinates less one (spec 41, section 24, item 3). It is negative for two maps on the same coordinates.
pub fn trip_cost(from: Zaap, to: Zaap) -> i64 {
    10 * (i64::from(to.x - from.x).abs() + i64::from(to.y - from.y).abs() - 1)
}

/// Whether the cell of the map holds a zaap object.
fn is_zaap_object(maps: &MapIndex, map: u32, cell: CellId) -> bool {
    maps.interactive_cells(map).iter().any(|&(c, graphic)| c == i32::from(cell.0) && ZAAP_GRAPHICS.contains(&graphic))
}

impl Session {
    /// `GA500<cell>;<skill>` on a zaap object (spec 41, section 24, items 2 and 3). None when the object is not a zaap
    /// or the skill is not one of its two: the other uses go on as before.
    pub(super) fn use_zaap(&mut self, cell: CellId, skill: u32, world: &mut World) -> Option<Reply> {
        if skill != SAVE_SKILL && skill != USE_SKILL && skill != ZAAPI_SKILL {
            return None;
        }
        let (Some(id), Some((map, _))) = (self.selected, self.place) else {
            return None;
        };
        if skill == ZAAPI_SKILL {
            let is_zaapi = world
                .maps
                .interactive_cells(map)
                .iter()
                .any(|&(c, g)| c == i32::from(cell.0) && ZAAPI_GRAPHICS.contains(&g));
            return is_zaapi.then(|| self.open_zaapi(map, world));
        }
        if !is_zaap_object(world.maps, map, cell) {
            return None;
        }
        if skill == SAVE_SKILL {
            Some(self.save_zaap(id, map, world))
        } else {
            Some(self.open_zaaps(id, map, world))
        }
    }

    /// Saves the point on the zaap of the map (item 2). A map without a zaap changes nothing (pending 5).
    fn save_zaap(&mut self, id: CharacterId, map: u32, world: &mut World) -> Reply {
        let Some(zaap) = world.zaaps.get(map) else {
            return Reply::default();
        };
        if world.characters.set_save_point(id, (map, zaap.cell)).is_none() {
            return Reply::default();
        }
        crate::persist::save(world);
        Reply { messages: vec![zaap_info(SAVED_CODE)], close: false }
    }

    /// Opens the list of the zaaps (item 3): the map learns (with its message when it is new), then the list goes out.
    /// Nothing opens in a fight, nor on a map that has no line in the table (its coordinates are not known).
    fn open_zaaps(&mut self, id: CharacterId, map: u32, world: &mut World) -> Reply {
        if self.fight.is_some() {
            return Reply::default();
        }
        if dishonor_of(world, id) >= ZAAP_DISHONOR_LIMIT {
            return Reply { messages: vec![crate::session::dialog::im_message("183", None)], close: false };
        }
        let Some(here) = world.zaaps.get(map) else {
            return Reply::default();
        };
        let learned = {
            let mut known = world.known_zaaps.lock().unwrap_or_else(|p| p.into_inner());
            let list = known.entry(id).or_default();
            if list.contains(&map) {
                false
            } else {
                list.push(map);
                true
            }
        };
        let mut messages = Vec::new();
        if learned {
            messages.push(zaap_info(LEARNED_CODE));
            // the learned zaaps persist (spec 49)
            crate::persist::save(world);
        }
        messages.push(ServerMessage::ZaapList(zaap_list(id, map, here, world)));
        self.zaap = true;
        Reply { messages, close: false }
    }

    /// `WU<map>`: a trip to a zaap of the list (item 5). The order of the checks is the game's.
    pub(super) fn zaap_use(&mut self, destination: u32, world: &mut World) -> Reply {
        if !self.zaap {
            return Reply::default();
        }
        let (Some(id), Some((here, _))) = (self.selected, self.place) else {
            return Reply::default();
        };
        let (known_here, known_there) = {
            let known = world.known_zaaps.lock().unwrap_or_else(|p| p.into_inner());
            let list = known.get(&id).map(Vec::as_slice).unwrap_or(&[]);
            (list.contains(&here), list.contains(&destination))
        };
        if self.fight.is_some() || !known_here || !known_there {
            return self.close_zaaps();
        }
        let (Some(from), Some(to)) = (world.zaaps.get(here), world.zaaps.get(destination)) else {
            return Reply { messages: vec![ServerMessage::ZaapRefused], close: false };
        };
        let cost = trip_cost(from, to);
        let Some(c) = world.characters.get(id) else {
            return Reply::default();
        };
        let kamas = i64::try_from(c.kamas).unwrap_or(i64::MAX);
        if kamas < cost {
            return Reply::default();
        }
        let walkable = world.maps.grid(destination).is_some_and(|grid| grid.walkable(to.cell, false));
        if !walkable {
            return Reply { messages: vec![ServerMessage::ZaapRefused], close: false };
        }
        let Ok(left) = u64::try_from(kamas - cost) else {
            return Reply::default();
        };
        let Some(c) = world.characters.get_mut(id) else {
            return Reply::default();
        };
        c.kamas = left;
        let mut messages = self.change_map(id, Exit { map: destination, cell: to.cell, side: None }, world).messages;
        if let Some(c) = world.characters.get(id) {
            messages.push(ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories, world.items))));
        }
        messages.push(ServerMessage::ZaapClosed);
        self.zaap = false;
        Reply { messages, close: false }
    }

    /// Opens the list of the zaapi of the city of the map (spec 41, section 24, zaapi): every zaapi of the city, at the
    /// price of the character. Nothing opens in a fight, nor on a map that is no zaapi map.
    fn open_zaapi(&mut self, map: u32, world: &mut World) -> Reply {
        if self.fight.is_some() {
            return Reply::default();
        }
        let Some(city) = world.zaaps.zaapi_city(map) else {
            return Reply::default();
        };
        let side = self.selected.and_then(|id| world.characters.get(id)).map_or(0, |c| c.standing.side);
        let price = zaapi_price(side, city);
        let mut text = map.to_string();
        for other in world.zaaps.zaapi_maps(city) {
            text.push_str(&format!("|{other};{price}"));
        }
        self.zaapi = true;
        Reply { messages: vec![ServerMessage::ZaapiList(text)], close: false }
    }

    /// `Wu<map>`: a trip to a zaapi of the list. A map of the other city, or without a zaapi, is refused (`WUE`);
    /// without the price the trip does not happen and the list stays open.
    pub(super) fn zaapi_use(&mut self, destination: u32, world: &mut World) -> Reply {
        if !self.zaapi {
            return Reply::default();
        }
        let (Some(id), Some((here, _))) = (self.selected, self.place) else {
            return Reply::default();
        };
        if dishonor_of(world, id) >= ZAAPI_DISHONOR_LIMIT {
            return Reply { messages: vec![crate::session::dialog::im_message("183", None)], close: false };
        }
        let city = world.zaaps.zaapi_city(here);
        if self.fight.is_some() || city.is_none() {
            return self.close_zaapi();
        }
        if world.zaaps.zaapi_city(destination) != city {
            return Reply { messages: vec![ServerMessage::ZaapRefused], close: false };
        }
        let Some(c) = world.characters.get(id) else {
            return Reply::default();
        };
        let price = zaapi_price(c.standing.side, city.unwrap_or(0));
        if c.kamas < price {
            return Reply::default();
        }
        let arrival = world
            .maps
            .interactive_cells(destination)
            .iter()
            .find(|&&(_, g)| ZAAPI_GRAPHICS.contains(&g))
            .map(|&(cell, _)| cell + ZAAPI_ARRIVAL);
        let walkable = arrival.zip(world.maps.grid(destination)).filter(|(cell, grid)| grid.walkable(*cell, false));
        let Some((cell, _)) = walkable else {
            return Reply { messages: vec![ServerMessage::ZaapRefused], close: false };
        };
        let Some(c) = world.characters.get_mut(id) else {
            return Reply::default();
        };
        c.kamas -= price;
        let mut messages = self.change_map(id, Exit { map: destination, cell, side: None }, world).messages;
        if let Some(c) = world.characters.get(id) {
            messages.push(ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories, world.items))));
        }
        messages.push(ServerMessage::ZaapiClosed);
        self.zaapi = false;
        Reply { messages, close: false }
    }

    /// `Wv` from the client: the list of the zaapi is closed.
    pub(super) fn zaapi_leave(&mut self) -> Reply {
        self.zaapi = false;
        Reply::default()
    }

    fn close_zaapi(&mut self) -> Reply {
        self.zaapi = false;
        Reply { messages: vec![ServerMessage::ZaapiClosed], close: false }
    }

    /// `WV` from the client: the list is closed.
    pub(super) fn zaap_leave(&mut self) -> Reply {
        self.zaap = false;
        Reply::default()
    }

    /// Closes the list and tells the client (`WV`).
    fn close_zaaps(&mut self) -> Reply {
        self.zaap = false;
        Reply { messages: vec![ServerMessage::ZaapClosed], close: false }
    }
}

/// The list of the zaaps: the save map first (the map of the point, or the start when the line has none), then each
/// learned zaap of the same super area as the map of the character, `|map;cost`. The map of the character costs `0`.
/// The dishonor from which the game refuses the list of the zaaps (`Im183`).
const ZAAP_DISHONOR_LIMIT: u32 = 3;

/// The dishonor from which the game refuses a trip to a zaapi (`Im183`).
const ZAAPI_DISHONOR_LIMIT: u32 = 2;

/// The dishonor of a character (none for one the server does not know).
fn dishonor_of(world: &World, id: CharacterId) -> u32 {
    world.characters.get(id).map_or(0, |c| c.standing.dishonor)
}

fn zaap_list(id: CharacterId, map: u32, here: Zaap, world: &World) -> String {
    let save_map = world.characters.save_point_or(id, world.start_of(id)).map_or(map, |(m, _)| m);
    let mut text = save_map.to_string();
    let learned: Vec<u32> =
        world.known_zaaps.lock().unwrap_or_else(|p| p.into_inner()).get(&id).cloned().unwrap_or_default();
    for other in learned {
        let Some(zaap) = world.zaaps.get(other) else {
            continue;
        };
        if zaap.super_area != here.super_area {
            continue;
        }
        let cost = if other == map { 0 } else { trip_cost(here, zaap) };
        text.push_str(&format!("|{other};{cost}"));
    }
    text
}

/// The price of a zaapi trip for a character of `side` in the city of `city` (see `ZAAPI_PRICE`).
pub(super) fn zaapi_price(side: u8, city: i32) -> u64 {
    if i32::from(side) == city {
        ZAAPI_ALIGNED_PRICE
    } else {
        ZAAPI_PRICE
    }
}

fn zaap_info(code: &str) -> ServerMessage {
    ServerMessage::Info { code: code.to_owned(), params: None }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::session::test_support::*;
    use crate::zaaps::Zaaps;
    use retro_game::grid::Grid;
    use retro_game::synthetic;

    /// The character Bow in the game, on the zaap object's cell of the first synthetic map (`here`, the zaap cell 300).
    /// `there` (same super area, three steps away: a trip costs 20) and `far` (another super area) have zaaps too, and
    /// every map has the grid of the synthetic map. `zaap_cell` is the zaap cell of `there`.
    struct Setup {
        realm: Realm,
        s: Session,
        here: u32,
        there: u32,
        far: u32,
        object: i32,
    }

    fn setup(kamas: u64, zaap_cell: i32) -> Setup {
        let synth = synthetic::maps().remove(0);
        let grid = Grid::from_cells(synth.plain.width, synth.plain.height, &synth.plain.cells);
        let here = synth.plain.id;
        let (there, far) = (here + 1, here + 2);
        let object = synth.input;
        let mut realm = Realm::new(&format!("conta:Bow:2:0:5:-1:-1:-1:{here}:{object}:0:{kamas}:100:1000\n"));
        realm.maps = MapIndex::with(&[(here, "synthetic", "ab"), (there, "synthetic", "ab"), (far, "synthetic", "ab")]);
        for map in [here, there, far] {
            realm.maps.set_grid(map, grid.clone());
        }
        realm.maps.set_interactive(here, vec![(object, 7000)]);
        realm.start = (here, object);
        realm.zaaps = Zaaps::parse(&format!("{here}:300:0:0:2\n{there}:{zaap_cell}:3:0:2\n{far}:{object}:5:5:9\n"))
            .expect("parses");
        let s = enter(&mut realm);
        Setup { realm, s, here, there, far, object }
    }

    fn bow(realm: &Realm) -> CharacterId {
        realm.characters.named("Bow").expect("Bow is there").id
    }

    fn learn(realm: &Realm, id: CharacterId, maps: &[u32]) {
        realm.known_zaaps.lock().unwrap().insert(id, maps.to_vec());
    }

    fn list_of(messages: &[ServerMessage]) -> Option<String> {
        messages.iter().find_map(|m| match m {
            ServerMessage::ZaapList(text) => Some(text.clone()),
            _ => None,
        })
    }

    fn has(messages: &[ServerMessage], wanted: impl Fn(&ServerMessage) -> bool) -> bool {
        messages.iter().any(wanted)
    }

    #[test]
    fn using_the_zaap_learns_its_map_once_and_opens_the_list_with_the_save_map_first() {
        let mut t = setup(500, 300);
        let open = format!("GA500{};114", t.object);
        let messages = t.realm.handle(&mut t.s, &open).messages;
        assert!(has(&messages, |m| matches!(m, ServerMessage::Info { code, .. } if code == "024")), "learned");
        assert_eq!(list_of(&messages), Some(format!("{}|{};0", t.here, t.here)));
        let again = t.realm.handle(&mut t.s, &open).messages;
        assert!(!has(&again, |m| matches!(m, ServerMessage::Info { .. })), "a known zaap is not learned again");
        assert_eq!(list_of(&again), Some(format!("{}|{};0", t.here, t.here)));
    }

    #[test]
    fn a_learned_zaap_persists_in_the_store_and_survives_a_deletion_of_another_character() {
        let mut t = setup(500, 300);
        let (characters, store) =
            crate::persist::testing::stored("conta:Bow:2:0:5:-1:-1:-1\nconta:Ana:2:0:5:-1:-1:-1\n");
        t.realm.characters = characters;
        let messages = t.realm.handle(&mut t.s, &format!("GA500{};114", t.object)).messages;
        assert!(has(&messages, |m| matches!(m, ServerMessage::Info { code, .. } if code == "024")), "learned");
        let loaded = crate::persist::testing::reload(&store);
        assert_eq!(loaded.known_zaaps.get(&CharacterId(1)), Some(&vec![t.here]), "back after a new start");
        // Ana learns one too; then Bow (number 1) is deleted from another connection; Ana keeps number 2
        learn(&t.realm, CharacterId(2), &[t.far]);
        crate::persist::save(&world_of(&mut t.realm));
        let mut other = Session::new(SERVER);
        let ticket = t.realm.ticket("conta", SERVER);
        t.realm.handle(&mut other, &format!("AT{ticket}"));
        let reply = t.realm.handle(&mut other, "AD1|x");
        assert!(!matches!(reply.messages[..], [ServerMessage::DeletionRefused]), "{reply:?}");
        let moved = crate::persist::testing::reload(&store);
        assert_eq!(moved.known_zaaps.get(&CharacterId(2)), Some(&vec![t.far]), "Ana's zaaps stay under her number");
        assert_eq!(moved.known_zaaps.len(), 1, "Bow's went with him");
        assert_eq!(t.realm.known_zaaps.lock().unwrap().get(&CharacterId(2)), Some(&vec![t.far]));
        assert_eq!(t.realm.known_zaaps.lock().unwrap().len(), 1);
    }

    #[test]
    fn the_list_shows_the_learned_zaaps_of_the_same_super_area_with_their_costs() {
        let mut t = setup(500, 300);
        let id = bow(&t.realm);
        learn(&t.realm, id, &[t.here, t.there, t.far]);
        let messages = t.realm.handle(&mut t.s, &format!("GA500{};114", t.object)).messages;
        assert_eq!(list_of(&messages), Some(format!("{h}|{h};0|{th};20", h = t.here, th = t.there)));
    }

    #[test]
    fn the_save_point_moves_to_the_zaap_cell_of_the_map_and_is_answered() {
        let mut t = setup(500, 300);
        let messages = t.realm.handle(&mut t.s, &format!("GA500{};44", t.object)).messages;
        assert_eq!(messages, vec![zaap_info(SAVED_CODE)]);
        let saved = t.realm.characters.named("Bow").expect("Bow").save_point;
        assert_eq!(saved, Some((t.here, 300)));
    }

    #[test]
    fn a_zaap_skill_on_a_cell_that_is_no_zaap_is_not_answered_by_the_zaap() {
        let mut t = setup(500, 300);
        let elsewhere = t.object + 1;
        let messages = t.realm.handle(&mut t.s, &format!("GA500{elsewhere};114")).messages;
        assert!(list_of(&messages).is_none(), "no list on a cell without a zaap object");
        let saved = t.realm.characters.named("Bow").expect("Bow").save_point;
        assert_eq!(saved, None, "no point saved either");
    }

    #[test]
    fn a_trip_takes_its_price_and_changes_the_map_to_its_zaap_cell() {
        let mut t = setup(500, t_cell());
        let id = bow(&t.realm);
        learn(&t.realm, id, &[t.here, t.there]);
        t.realm.handle(&mut t.s, &format!("GA500{};114", t.object));
        let messages = t.realm.handle(&mut t.s, &format!("WU{}", t.there)).messages;
        assert!(has(&messages, |m| matches!(m, ServerMessage::MapData { map, .. } if map.0 == t.there)), "map change");
        assert!(has(&messages, |m| matches!(m, ServerMessage::Stats(_))), "the kamas go out with the sheet");
        assert_eq!(messages.last(), Some(&ServerMessage::ZaapClosed));
        assert_eq!(t.realm.characters.named("Bow").expect("Bow").kamas, 480, "500 minus 20");
        assert_eq!(t.realm.place_of(id.0), Some((t.there, t_cell())));
    }

    #[test]
    fn a_trip_without_the_kamas_answers_nothing_and_the_list_stays_open() {
        let mut t = setup(10, t_cell());
        let id = bow(&t.realm);
        learn(&t.realm, id, &[t.here, t.there]);
        t.realm.handle(&mut t.s, &format!("GA500{};114", t.object));
        assert!(t.realm.handle(&mut t.s, &format!("WU{}", t.there)).messages.is_empty());
        assert_eq!(t.realm.characters.named("Bow").expect("Bow").kamas, 10);
        assert!(t.realm.handle(&mut t.s, &format!("WU{}", t.there)).messages.is_empty(), "the same refusal again");
    }

    #[test]
    fn a_destination_that_is_not_learned_closes_the_list() {
        let mut t = setup(500, t_cell());
        let id = bow(&t.realm);
        learn(&t.realm, id, &[t.here]);
        t.realm.handle(&mut t.s, &format!("GA500{};114", t.object));
        assert_eq!(t.realm.handle(&mut t.s, &format!("WU{}", t.there)).messages, vec![ServerMessage::ZaapClosed]);
        assert!(t.realm.handle(&mut t.s, &format!("WU{}", t.there)).messages.is_empty(), "closed: no answer");
    }

    #[test]
    fn a_zaap_cell_that_cannot_be_walked_refuses_the_trip_and_the_list_stays_open() {
        let blocked = (0..t_count()).find(|&c| !t_grid().walkable(c, false)).expect("the map has a wall cell");
        let mut t = setup(500, blocked);
        let id = bow(&t.realm);
        learn(&t.realm, id, &[t.here, t.there]);
        t.realm.handle(&mut t.s, &format!("GA500{};114", t.object));
        assert_eq!(t.realm.handle(&mut t.s, &format!("WU{}", t.there)).messages, vec![ServerMessage::ZaapRefused]);
        assert_eq!(t.realm.characters.named("Bow").expect("Bow").kamas, 500, "nothing paid");
        assert_eq!(t.realm.handle(&mut t.s, &format!("WU{}", t.there)).messages, vec![ServerMessage::ZaapRefused]);
    }

    #[test]
    fn the_client_leaving_the_list_closes_it_and_a_trip_then_answers_nothing() {
        let mut t = setup(500, t_cell());
        let id = bow(&t.realm);
        learn(&t.realm, id, &[t.here, t.there]);
        t.realm.handle(&mut t.s, &format!("GA500{};114", t.object));
        assert!(t.realm.handle(&mut t.s, "WV").messages.is_empty());
        assert!(t.realm.handle(&mut t.s, &format!("WU{}", t.there)).messages.is_empty());
        assert_eq!(t.realm.characters.named("Bow").expect("Bow").kamas, 500);
    }

    #[test]
    fn a_learned_destination_without_a_line_in_the_table_is_refused() {
        let mut t = setup(500, t_cell());
        let id = bow(&t.realm);
        let ghost = t.far + 10;
        learn(&t.realm, id, &[t.here, ghost]);
        t.realm.handle(&mut t.s, &format!("GA500{};114", t.object));
        assert_eq!(t.realm.handle(&mut t.s, &format!("WU{ghost}")).messages, vec![ServerMessage::ZaapRefused]);
    }

    #[test]
    fn in_a_fight_the_list_does_not_open() {
        let (mut realm, grid, from, group) = group_realm();
        let here = realm.start.0;
        realm.maps.set_interactive(here, vec![(from, 7000)]);
        realm.zaaps = Zaaps::parse(&format!("{here}:300:0:0:2\n")).expect("parses");
        learn(&realm, CharacterId(1), &[here]);
        let (mut s, _other, _fight, _rx) = fight_of_two(&mut realm, &grid, from, group);
        assert!(realm.handle(&mut s, &format!("GA500{from};114")).messages.is_empty());
        assert_eq!(realm.characters.named("Bow").expect("Bow").save_point, None, "the point does not move either");
    }

    #[test]
    fn three_dishonor_refuse_the_list_of_the_zaaps_and_two_a_trip_to_a_zaapi() {
        let mut t = setup(500, t_cell());
        let id = bow(&t.realm);
        t.realm.characters.get_mut(id).unwrap().standing.dishonor = 2;
        let open = format!("GA500{};114", t.object);
        assert!(list_of(&t.realm.handle(&mut t.s, &open).messages).is_some(), "two dishonor still open the list");
        t.realm.characters.get_mut(id).unwrap().standing.dishonor = 3;
        assert_eq!(t.realm.handle(&mut t.s, &open).messages, vec![crate::session::dialog::im_message("183", None)]);
        t.realm.characters.get_mut(id).unwrap().standing.dishonor = 2;
        t.s.zaapi = true;
        assert_eq!(
            t.realm.handle(&mut t.s, &format!("Wu{}", t.there)).messages,
            vec![crate::session::dialog::im_message("183", None)]
        );
        t.realm.characters.get_mut(id).unwrap().standing.dishonor = 1;
        assert_ne!(
            t.realm.handle(&mut t.s, &format!("Wu{}", t.there)).messages,
            vec![crate::session::dialog::im_message("183", None)]
        );
    }

    #[test]
    fn a_trip_without_an_open_list_does_nothing() {
        let mut t = setup(500, t_cell());
        assert!(t.realm.handle(&mut t.s, &format!("WU{}", t.there)).messages.is_empty());
    }

    /// The zaap cell of `there` in the tests that travel to it: the first walkable cell of the synthetic map.
    fn t_cell() -> i32 {
        let grid = t_grid();
        (0..t_count()).find(|&c| grid.walkable(c, false)).expect("a walkable cell")
    }

    fn t_grid() -> Grid {
        let synth = synthetic::maps().remove(0);
        Grid::from_cells(synth.plain.width, synth.plain.height, &synth.plain.cells)
    }

    fn t_count() -> i32 {
        t_grid().count() as i32
    }

    #[test]
    fn the_trip_price_is_ten_for_each_step_of_the_coordinates_less_one() {
        let at = |x: i32, y: i32| Zaap { cell: 0, x, y, super_area: 0 };
        assert_eq!(trip_cost(at(0, 0), at(3, 0)), 20);
        assert_eq!(trip_cost(at(0, 0), at(2, -2)), 30, "steps add up in both coordinates");
        assert_eq!(trip_cost(at(4, 4), at(4, 4)), -10, "the game computes the same coordinates as -10");
    }
}
