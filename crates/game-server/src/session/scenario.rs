//! The scripted scenes a script starts (spec 31, spec 41 section 26): the server says `TC<id>|<date>`, the client plays the
//! scene and answers `TV<result>|<cell>|<orientation>`, and what comes next depends on the result. The one script of the
//! game that starts scenes is the chest of the four smith NPCs of the dungeons: the NPC asks (`DQ`), the first answer plays
//! the scene of the dice, a won dice gives an object and plays the scene of the chest, and the chest takes the character
//! away; the second answer takes it away at once.

use super::dialog::{give_items, im_message};
use super::*;

/// The date a scene is drawn at.
const SCENE_DATE: &str = "7001010000";
/// The question the smith asks, and its two answers: play for the chest, or leave.
const QUESTION: u32 = 7674;
const PLAY: u32 = 7695;
const LEAVE: u32 = 7696;
/// The object the dice give, and the notice that comes with it (`Im0207`).
const PRIZE: u32 = 11525;
const PRIZE_NOTICE: &str = "0207";
/// Where the chest scene and the second answer take the character.
const EXIT: (u32, i32) = (1113, 199);
/// The smith NPCs: model, scene of the dice and scene of the opened chest.
const SMITHS: [(u32, u32, u32); 4] = [(1278, 94, 98), (1279, 95, 99), (1280, 96, 100), (1281, 97, 101)];

/// What the end of the scene being played leads to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Scene {
    /// The dice: a won one gives the prize and plays the scene of the chest `chest`.
    Dice { chest: u32 },
    /// The chest: a won one takes the character away.
    Chest,
}

impl Session {
    /// The talk to a smith NPC (`DC`): its question is sent with its two answers, whatever the dialog table says. None for
    /// a model that is not a smith.
    pub(super) fn smith_start(&mut self, actor: i64, model: Option<u32>) -> Option<Reply> {
        let (_, dice, chest) = SMITHS.into_iter().find(|(m, _, _)| Some(*m) == model)?;
        self.talk = Some(QUESTION);
        self.smith = Some((dice, chest));
        let question =
            ServerMessage::DialogQuestion { question: QUESTION, params: Vec::new(), answers: vec![PLAY, LEAVE] };
        Some(Reply { messages: vec![ServerMessage::DialogStarted(actor), question], close: false })
    }

    /// The answer to the smith's question: playing ends the dialog and starts the scene of the dice, leaving ends it and
    /// takes the character away. An answer the question does not offer ends the dialog.
    pub(super) fn smith_answer(&mut self, (dice, chest): (u32, u32), answer: u32, world: &mut World) -> Reply {
        match answer {
            PLAY => {
                self.talk = None;
                self.scene = Some(Scene::Dice { chest });
                Reply {
                    messages: vec![
                        ServerMessage::DialogEnded,
                        ServerMessage::TutorialStart { id: dice, date: SCENE_DATE.to_owned() },
                    ],
                    close: false,
                }
            }
            LEAVE => self.dialog_teleport(EXIT.0, EXIT.1, world),
            _ => self.dialog_next(None, vec![], world),
        }
    }

    /// `TV`: the scene ended. The character stands where the client says (the game moves it there without telling the map).
    /// A scene that was not played to the end leads nowhere.
    pub(super) fn scene_done(&mut self, success: bool, cell: i32, orientation: u8, world: &mut World) -> Reply {
        let (Some(scene), Some(id)) = (self.scene.take(), self.selected) else {
            return Reply::default();
        };
        if let Some((map, _)) =
            self.place.filter(|(map, _)| world.maps.grid(*map).is_none_or(|g| g.cell(cell).is_some()))
        {
            self.place = Some((map, cell));
            self.direction = orientation;
            world.places.lock().unwrap_or_else(|p| p.into_inner()).insert(id, (map, cell));
            if let Some(conn) = self.link {
                world.presence.set_place(conn, CellId(cell as u16), orientation);
            }
        }
        if !success {
            return Reply::default();
        }
        match scene {
            Scene::Dice { chest } => {
                let mut messages = give_items(world, id, PRIZE, 1);
                messages.push(im_message(PRIZE_NOTICE, None));
                messages.push(ServerMessage::TutorialStart { id: chest, date: SCENE_DATE.to_owned() });
                self.scene = Some(Scene::Chest);
                Reply { messages, close: false }
            }
            Scene::Chest => Reply { messages: self.teleport_messages(EXIT.0, EXIT.1, world), close: false },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::test_support::*;

    /// A realm with a smith (model 1279) on the map of Bow, and the dialog open with it.
    fn talking() -> (Realm, Session) {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        realm.items = ItemTable::parse("11525:10:1:1:40::\n").unwrap();
        let s = enter(&mut realm);
        (realm, s)
    }

    #[test]
    fn a_smith_asks_the_question_with_its_two_answers() {
        let (_realm, mut s) = talking();
        let said = s.smith_start(7, Some(1279)).expect("a smith").messages;
        assert_eq!(said[0], ServerMessage::DialogStarted(7));
        assert_eq!(
            said[1],
            ServerMessage::DialogQuestion { question: 7674, params: vec![], answers: vec![7695, 7696] }
        );
        assert!(s.smith_start(7, Some(1)).is_none(), "another model is no smith");
        assert!(s.smith_start(7, None).is_none());
    }

    #[test]
    fn playing_starts_the_dice_scene_then_a_won_dice_gives_the_prize_and_starts_the_chest_scene() {
        let (mut realm, mut s) = talking();
        let id = s.selected.expect("a chosen character");
        s.smith_start(7, Some(1279));
        let mut world = world_of(&mut realm);
        let said = s.smith_answer((95, 99), 7695, &mut world).messages;
        assert_eq!(
            said,
            vec![ServerMessage::DialogEnded, ServerMessage::TutorialStart { id: 95, date: "7001010000".into() }]
        );
        assert_eq!(s.scene, Some(Scene::Dice { chest: 99 }));
        let cell = s.place.expect("a place").1;
        let said = s.scene_done(true, cell, 3, &mut world).messages;
        assert_eq!(s.direction, 3, "the character stands as the client says");
        assert!(said.contains(&im_message("0207", None)));
        assert_eq!(said.last(), Some(&ServerMessage::TutorialStart { id: 99, date: "7001010000".into() }));
        let owner = world.characters.get(id).expect("the character").name.clone();
        assert!(world.inventories.of(&owner).iter().any(|i| i.model == 11525));
        assert_eq!(s.scene, Some(Scene::Chest));
    }

    #[test]
    fn a_dice_that_was_not_won_leads_nowhere_and_the_chest_scene_takes_the_character_away() {
        let (mut realm, mut s) = talking();
        let id = s.selected.expect("a chosen character");
        let mut world = world_of(&mut realm);
        s.scene = Some(Scene::Dice { chest: 99 });
        assert!(s.scene_done(false, 300, 3, &mut world).messages.is_empty());
        assert_eq!(s.scene, None, "the scene is over");
        assert!(s.scene_done(true, 300, 3, &mut world).messages.is_empty(), "no scene is being played");
        s.scene = Some(Scene::Chest);
        let _ = s.scene_done(true, 300, 3, &mut world);
        assert_eq!(s.scene, None);
        let owner = world.characters.get(id).expect("the character").name.clone();
        assert!(!world.inventories.of(&owner).iter().any(|i| i.model == 11525), "a lost dice gives nothing");
    }

    #[test]
    fn the_second_answer_takes_the_character_away_without_a_scene() {
        let (mut realm, mut s) = talking();
        s.smith_start(7, Some(1279));
        let mut world = world_of(&mut realm);
        let said = s.smith_answer((95, 99), 7696, &mut world).messages;
        assert_eq!(s.scene, None);
        assert!(!said.iter().any(|m| matches!(m, ServerMessage::TutorialStart { .. })));
        let other = s.smith_answer((95, 99), 1, &mut world).messages;
        assert_eq!(other, vec![ServerMessage::DialogEnded]);
    }
}
