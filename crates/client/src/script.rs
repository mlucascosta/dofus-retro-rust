//! A script played through the application as a player would (`31-tutorial.md`): clicks on cells, on NPCs and on
//! dialog answers, waiting for the server between steps. It never sends messages by itself; everything goes through
//! the same events a window would send.

use crate::app::App;
use retro_game::ui::Event;
use retro_protocol::map::ActorKind;

/// Exit cells of the starting island maps (map, cells), from the reference server's map scripts: the server
/// stops a walk on any of them and moves the character, so a walk must not cross one it is not going to.
pub const ISLAND_EXITS: &[(u32, &[i32])] = &[
    (10251, &[210, 214, 322, 438]),
    (10252, &[418]),
    (10253, &[74, 104, 287, 354, 385]),
    (10254, &[343]),
    (10255, &[394]),
    (10258, &[463]),
    (10271, &[387]),
    (10273, &[459]),
    (10276, &[405]),
    (10277, &[260, 460]),
    (10278, &[218, 289, 457]),
    (10279, &[392]),
    (10280, &[305, 347, 453, 460]),
    (10281, &[17, 25, 218, 405, 451, 461]),
    (10282, &[22, 102, 231, 455]),
    (10283, &[421]),
    (10284, &[276]),
    (10286, &[25, 115, 225, 247, 459]),
    (10287, &[260, 460]),
    (10288, &[26, 115, 460]),
    (10289, &[405]),
    (10290, &[24, 131, 260, 456]),
    (10291, &[20, 247, 318, 455]),
    (10292, &[392, 430]),
    (10293, &[16, 26, 218, 405, 453]),
    (10294, &[405]),
    (10295, &[26, 189, 405, 458]),
    (10296, &[392]),
    (10297, &[20, 289, 363, 452]),
    (10298, &[392]),
    (10299, &[421]),
    (10300, &[434]),
    (10301, &[21, 260, 276, 458]),
    (10302, &[18, 276, 327, 332, 376, 458]),
    (10303, &[318, 334, 457]),
    (10304, &[305, 454]),
    (10305, &[334, 376]),
    (10306, &[22, 260, 392, 455]),
    (10307, &[19, 247, 311, 376, 458]),
    (10308, &[363, 455]),
    (10309, &[20, 189, 453]),
    (10310, &[24, 202, 247, 456]),
    (10311, &[20, 260, 392, 456]),
    (10312, &[19, 363, 405, 453]),
    (10313, &[21, 86, 392, 456]),
    (10314, &[18, 73, 451]),
    (10315, &[196]),
    (10316, &[337]),
    (10317, &[16, 247, 318, 451]),
    (10318, &[198, 305, 320]),
    (10319, &[21, 73, 231, 461]),
    (10321, &[334, 434]),
    (10322, &[334, 434]),
    (10323, &[289, 334]),
    (10324, &[334, 434]),
    (10325, &[334, 434]),
    (10326, &[334, 434]),
    (10327, &[334, 434]),
    (10328, &[334]),
    (10329, &[334]),
    (10330, &[334, 434]),
    (10331, &[334, 434]),
    (10332, &[18, 86, 247, 452]),
    (10333, &[17, 189, 405, 457]),
    (10334, &[26, 86, 392, 461]),
    (10335, &[17, 73, 211]),
    (10336, &[215]),
    (10337, &[18, 447]),
    (10338, &[24, 131, 260, 457]),
    (10339, &[21, 202, 247, 456]),
    (10340, &[21, 57, 102]),
    (10341, &[22, 44, 144]),
    (10342, &[26, 131]),
    (10343, &[23, 144, 305, 460]),
    (10344, &[18, 247, 318, 459]),
    (10345, &[23, 202, 459]),
    (10346, &[24, 202]),
    (10347, &[24, 202, 218, 454]),
    (10348, &[25, 189, 231, 459]),
    (10349, &[24, 115, 160]),
    (10351, &[19, 173]),
    (10352, &[84, 108]),
    (10353, &[423]),
    (10354, &[108, 324, 403]),
    (10355, &[151, 329]),
    (10356, &[182]),
    (10357, &[308]),
    (10358, &[308, 352]),
];

/// One goal of the script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Goal {
    /// Walks to an exit cell of the map; done when the server moves the character to `to`.
    Exit { map: u32, cell: i32, to: u32 },
    /// Walks to a cell of the map; done when the character stands on it.
    Walk { map: u32, cell: i32 },
    /// Clicks the NPC of this model; done when its first question arrives.
    Talk { npc: u32 },
    /// Waits for the question and clicks the answer; done when the question changes or the dialog closes.
    Answer { question: u32, answer: u32 },
    /// Done when no dialog is open.
    DialogClosed,
    /// Clicks a monster group with this monster model, plays the fight (ready, cast at the nearest enemy, walk
    /// toward it, pass) and is done when the fight is over; the log says whether it was won.
    Fight { monster: u32 },
    /// Clicks the close mark of the dialog bubble; done when no dialog is open.
    Leave,
    /// Fights groups with this monster, one fight after the other, until the bag holds `count` of the item model.
    /// With no group of the monster on the map, the character walks the `roam` exits (map, exit cell, map it leads
    /// to), round and round, looking for one; without `roam`, it fights the smallest group of another kind.
    Collect { monster: u32, item: u32, count: u32, roam: Vec<(u32, i32, u32)> },
    /// Fights only groups with this monster, walking the `roam` exits when there is none here; done once such a
    /// fight is won (a quest that asks to beat the monster).
    Hunt { monster: u32, roam: Vec<(u32, i32, u32)> },
    /// Gathers on the map until the bag holds `count` of the item model: clicks the nearest object the character
    /// can use now (a try every 2 s; a gathering in progress is waited out).
    Harvest { item: u32, count: u32 },
    /// Wears the bag item of this model at the position (a try every 2 s); done when the server moves it there.
    Equip { model: u32, position: u8 },
    /// Clicks the inventory button of the game bar (a try every 2 s); done when the inventory window is open.
    Inventory,
    /// Opens the shop of the NPC of this model: clicks the NPC, then its "buy/sell" action of the menu (a try every
    /// 2 s); done when the shop is open.
    Shop { npc: u32 },
    /// Buys one unit of the shop offer of this model, once the shop is open (asked once); done when the bag holds
    /// one more of it.
    Buy { model: u32 },
    /// Sells one unit of a bag item of this model, once the shop is open (asked once); done when the bag holds one
    /// less of it.
    Sell { model: u32 },
    /// Closes the shop (asked once: an exchange leave); done when the shop is gone.
    Close,
    /// Asks the character of this name on the map for a trade (the menu's "trade"); done when the trade window is open.
    Trade { name: String },
    /// Accepts the trade someone asked for (`EA`, a try every 2 s); done when the trade window is open.
    AcceptTrade,
    /// Puts items of this model in the trade until the offer has `quantity` of them (a try every 2 s); done when so.
    Offer { model: u32, quantity: u32 },
    /// Sets the kamas offered in the trade (a try every 2 s); done when the offer has that many.
    OfferKamas(i64),
    /// Says the trade is fine when the mark is not set (`EK`, again after the other side changed the offers); done
    /// when the trade is over (both marks: the server swaps).
    TradeReady,
    /// Asks once to add this character as a friend.
    Friend(String),
    /// Sends a line to the administrator console once (on the test server only: a character with the rights).
    Console(String),
}

impl Goal {
    /// The monster the goal fights, if it fights.
    fn monster(&self) -> Option<u32> {
        match self {
            Goal::Fight { monster } | Goal::Collect { monster, .. } | Goal::Hunt { monster, .. } => Some(*monster),
            _ => None,
        }
    }
}

/// How many of an item model the bag holds.
pub fn carried(app: &App, model: u32) -> u32 {
    app.game.items.values().filter(|i| i.model == model).map(|i| i.quantity).sum()
}

/// How a step ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Running,
    Finished,
    Failed(String),
}

pub struct Script {
    goals: Vec<Goal>,
    at: usize,
    started_ms: Option<u64>,
    last_try_ms: Option<u64>,
    /// How many lines of the application traffic are already in the log.
    traffic_seen: usize,
    /// Where the roam of a [`Goal::Collect`] goes on from.
    roam_next: usize,
    /// The cell a walk keeps starting from, and how many tries were made from it.
    stuck_at: Option<i32>,
    stuck_tries: u32,
    /// Roam moves made since the last fight was started.
    roam_misses: usize,
    /// The fight of a [`Goal::Fight`]: seen started, and its result once known (true = won).
    fight_seen: bool,
    fight_won: Option<bool>,
    /// My turn being played (its number in the fight) and the spells tried in it.
    turn_seen: u32,
    turn_tries: std::collections::BTreeMap<u32, u32>,
    /// The fight going on was started on a group with the hunted monster.
    on_target: bool,
    /// What the bag held of the model of a [`Goal::Buy`] when it was asked for (asked once).
    bought_base: Option<u32>,
    /// What the bag held of the model of a [`Goal::Sell`] when it was asked for (asked once), and whether the
    /// shop was already asked to close.
    sold_base: Option<u32>,
    close_asked: bool,
    /// Longest a step may take.
    pub step_limit_ms: u64,
    /// What happened, one line per event, in Portuguese for the report.
    pub log: Vec<String>,
}

/// The start of the tutorial for a character of breed 8 born on its statue map (`31-tutorial.md` §2 and §3): the
/// exits up to the map of the first quest giver, the talk and the answers that accept the first quest.
pub fn tutorial_start() -> Vec<Goal> {
    vec![
        Goal::Exit { map: 10294, cell: 405, to: 10327 },
        Goal::Exit { map: 10327, cell: 434, to: 10273 },
        Goal::Exit { map: 10273, cell: 459, to: 10337 },
        Goal::Exit { map: 10337, cell: 447, to: 10258 },
        Goal::Exit { map: 10258, cell: 463, to: 10295 },
        Goal::Talk { npc: 843 },
        Goal::Answer { question: 3540, answer: 3135 },
        Goal::Answer { question: 3557, answer: 3120 },
        Goal::DialogClosed,
        // the first quest of breed 8: beat one monster 973 alone, then tell the quest giver
        Goal::Fight { monster: 973 },
        Goal::Talk { npc: 843 },
        Goal::Leave,
        // second quest (173): to its giver, accept, gather three wool from the small sheep of the next map, bring
        // them, then find the map it names
        Goal::Exit { map: 10295, cell: 26, to: 10288 },
        Goal::Exit { map: 10288, cell: 115, to: 10290 },
        Goal::Talk { npc: 846 },
        Goal::Answer { question: 3567, answer: 3150 },
        Goal::Answer { question: 3568, answer: 3152 },
        Goal::Answer { question: 3569, answer: 3154 },
        Goal::DialogClosed,
        Goal::Exit { map: 10290, cell: 24, to: 10286 },
        Goal::Collect {
            monster: 971,
            item: 384,
            count: 3,
            roam: vec![(10286, 115, 10282), (10282, 231, 10281), (10281, 218, 10282), (10282, 102, 10286)],
        },
        // back to the giver from wherever the roam ended
        Goal::Exit { map: 10281, cell: 218, to: 10282 },
        Goal::Exit { map: 10282, cell: 102, to: 10286 },
        Goal::Exit { map: 10286, cell: 459, to: 10290 },
        Goal::Talk { npc: 846 },
        Goal::Leave,
        Goal::Exit { map: 10290, cell: 24, to: 10286 },
        Goal::Exit { map: 10286, cell: 115, to: 10282 },
        Goal::Exit { map: 10282, cell: 231, to: 10281 },
        Goal::Exit { map: 10281, cell: 405, to: 10306 },
        Goal::Exit { map: 10306, cell: 260, to: 10307 },
        // third quest (174) accepted here; its fights come later
        Goal::Talk { npc: 847 },
        Goal::Answer { question: 3573, answer: 3158 },
        Goal::Answer { question: 3575, answer: 3159 },
        Goal::DialogClosed,
        // fourth quest (179): talk to three guards and come back
        Goal::Talk { npc: 855 },
        Goal::Answer { question: 3636, answer: 3208 },
        Goal::DialogClosed,
        Goal::Exit { map: 10307, cell: 376, to: 10308 },
        Goal::Exit { map: 10308, cell: 455, to: 10309 },
        Goal::Exit { map: 10309, cell: 453, to: 10314 },
        Goal::Exit { map: 10314, cell: 451, to: 10317 },
        Goal::Talk { npc: 860 },
        Goal::Leave,
        Goal::Exit { map: 10317, cell: 16, to: 10314 },
        Goal::Exit { map: 10314, cell: 18, to: 10309 },
        Goal::Exit { map: 10309, cell: 20, to: 10308 },
        Goal::Exit { map: 10308, cell: 363, to: 10307 },
        Goal::Exit { map: 10307, cell: 247, to: 10306 },
        Goal::Exit { map: 10306, cell: 392, to: 10281 },
        Goal::Talk { npc: 861 },
        Goal::Leave,
        Goal::Exit { map: 10281, cell: 405, to: 10306 },
        Goal::Exit { map: 10306, cell: 455, to: 10311 },
        Goal::Exit { map: 10311, cell: 456, to: 10312 },
        Goal::Exit { map: 10312, cell: 453, to: 10332 },
        Goal::Exit { map: 10332, cell: 452, to: 10333 },
        Goal::Exit { map: 10333, cell: 457, to: 10341 },
        Goal::Talk { npc: 862 },
        Goal::Leave,
        Goal::Exit { map: 10341, cell: 22, to: 10333 },
        Goal::Exit { map: 10333, cell: 17, to: 10332 },
        Goal::Exit { map: 10332, cell: 18, to: 10312 },
        Goal::Exit { map: 10312, cell: 19, to: 10311 },
        Goal::Exit { map: 10311, cell: 20, to: 10306 },
        Goal::Exit { map: 10306, cell: 260, to: 10307 },
        Goal::Talk { npc: 855 },
        Goal::Leave,
        // the fights of the third quest (174): one of each monster, each in a fight of its own
        Goal::Hunt { monster: 980, roam: vec![(10307, 376, 10308), (10308, 363, 10307)] },
        Goal::Exit { map: 10308, cell: 363, to: 10307 },
        Goal::Exit { map: 10307, cell: 247, to: 10306 },
        Goal::Exit { map: 10306, cell: 392, to: 10281 },
        Goal::Hunt { monster: 971, roam: vec![(10281, 218, 10282), (10282, 231, 10281)] },
        Goal::Exit { map: 10281, cell: 218, to: 10282 },
        Goal::Exit { map: 10282, cell: 102, to: 10286 },
        Goal::Exit { map: 10286, cell: 459, to: 10290 },
        Goal::Hunt { monster: 974, roam: vec![(10290, 131, 10288), (10288, 115, 10290)] },
        Goal::Exit { map: 10288, cell: 115, to: 10290 },
        Goal::Exit { map: 10290, cell: 260, to: 10291 },
        Goal::Exit { map: 10291, cell: 318, to: 10293 },
        Goal::Exit { map: 10293, cell: 453, to: 10302 },
        Goal::Exit { map: 10302, cell: 458, to: 10338 },
        // the 976 seldom shows on these maps: on the test server the console brings a group of it here
        Goal::Console("SPAWN 976,1,1".into()),
        Goal::Hunt { monster: 976, roam: vec![(10338, 457, 10339), (10339, 21, 10338)] },
        Goal::Exit { map: 10339, cell: 21, to: 10338 },
        Goal::Exit { map: 10338, cell: 24, to: 10302 },
        Goal::Exit { map: 10302, cell: 18, to: 10293 },
        Goal::Exit { map: 10293, cell: 16, to: 10281 },
        Goal::Exit { map: 10281, cell: 405, to: 10306 },
        Goal::Exit { map: 10306, cell: 260, to: 10307 },
        Goal::Talk { npc: 847 },
        Goal::Leave,
        // fifth quest (180): the same giver as the fourth sends the character to three people of the island
        Goal::Talk { npc: 855 },
        Goal::Answer { question: 3637, answer: 3240 },
        Goal::Leave,
        Goal::Exit { map: 10307, cell: 247, to: 10306 },
        Goal::Exit { map: 10306, cell: 392, to: 10281 },
        Goal::Exit { map: 10281, cell: 218, to: 10282 },
        Goal::Exit { map: 10282, cell: 102, to: 10286 },
        Goal::Talk { npc: 858 },
        Goal::Leave,
        Goal::Exit { map: 10286, cell: 115, to: 10282 },
        Goal::Exit { map: 10282, cell: 231, to: 10281 },
        Goal::Exit { map: 10281, cell: 451, to: 10293 },
        Goal::Exit { map: 10293, cell: 453, to: 10302 },
        Goal::Talk { npc: 848 },
        Goal::Leave,
        Goal::Exit { map: 10302, cell: 376, to: 10312 },
        Goal::Exit { map: 10312, cell: 405, to: 10313 },
        Goal::Exit { map: 10313, cell: 86, to: 10314 },
        Goal::Exit { map: 10314, cell: 451, to: 10317 },
        Goal::Talk { npc: 859 },
        Goal::Leave,
        Goal::Exit { map: 10317, cell: 16, to: 10314 },
        Goal::Exit { map: 10314, cell: 18, to: 10309 },
        Goal::Exit { map: 10309, cell: 20, to: 10308 },
        Goal::Exit { map: 10308, cell: 363, to: 10307 },
        Goal::Talk { npc: 855 },
        Goal::Leave,
        // sixth quest (181): accept in the temple, get the recipe from the next map, take it to the cook
        Goal::Exit { map: 10307, cell: 247, to: 10306 },
        Goal::Exit { map: 10306, cell: 392, to: 10281 },
        Goal::Exit { map: 10281, cell: 218, to: 10282 },
        Goal::Exit { map: 10282, cell: 102, to: 10286 },
        Goal::Exit { map: 10286, cell: 247, to: 10287 },
        Goal::Exit { map: 10287, cell: 460, to: 10288 },
        Goal::Exit { map: 10288, cell: 460, to: 10295 },
        Goal::Talk { npc: 856 },
        Goal::Answer { question: 3646, answer: 3213 },
        Goal::Answer { question: 3647, answer: 3216 },
        Goal::Answer { question: 3648, answer: 3217 },
        Goal::Answer { question: 3649, answer: 3218 },
        Goal::Answer { question: 3650, answer: 3219 },
        Goal::Answer { question: 3651, answer: 3221 },
        Goal::Answer { question: 3652, answer: 3222 },
        Goal::DialogClosed,
        Goal::Exit { map: 10295, cell: 405, to: 10297 },
        Goal::Talk { npc: 857 },
        Goal::Answer { question: 3655, answer: 3223 },
        Goal::Answer { question: 3656, answer: 3224 },
        Goal::Answer { question: 3657, answer: 3226 },
        Goal::DialogClosed,
        Goal::Exit { map: 10297, cell: 20, to: 10290 },
        Goal::Exit { map: 10290, cell: 24, to: 10286 },
        Goal::Talk { npc: 858 },
        Goal::Leave,
        // seventh quest (183) and the last fight quest (188) are on the west side of the island, which the exits
        // of the east side do not reach: on the test server the console takes the character there
        Goal::Console("TP 10337 32".into()),
        Goal::Talk { npc: 868 },
        Goal::Answer { question: 3706, answer: 3248 },
        Goal::Answer { question: 3707, answer: 3249 },
        Goal::Answer { question: 3708, answer: 3251 },
        Goal::Answer { question: 3709, answer: 3253 },
        Goal::DialogClosed,
        Goal::Console("TP 10331 349".into()),
        Goal::Talk { npc: 876 },
        Goal::Answer { question: 3771, answer: 3398 },
        Goal::DialogClosed,
        Goal::Console("TP 10327 349".into()),
        Goal::Hunt { monster: 999, roam: vec![] },
        Goal::Console("TP 10331 349".into()),
        Goal::Talk { npc: 876 },
        Goal::Leave,
        // the delivery quests: 182 (the second paper of the temple's copyist to the clockmaker), 184 and 185 (wheat,
        // nettle and water). Their items come from gathering with jobs the test character does not have: on the
        // test server the console gives them, and the delivery itself is played
        Goal::Console("TP 10295 218".into()),
        Goal::Exit { map: 10295, cell: 405, to: 10297 },
        Goal::Talk { npc: 857 },
        Goal::Answer { question: 3660, answer: 3227 },
        Goal::Answer { question: 3661, answer: 3229 },
        Goal::Answer { question: 3662, answer: 3230 },
        Goal::Answer { question: 3663, answer: 3231 },
        Goal::DialogClosed,
        Goal::Exit { map: 10297, cell: 452, to: 10344 },
        Goal::Exit { map: 10344, cell: 318, to: 10343 },
        Goal::Exit { map: 10343, cell: 144, to: 10338 },
        Goal::Exit { map: 10338, cell: 260, to: 10332 },
        Goal::Exit { map: 10332, cell: 86, to: 10319 },
        Goal::Exit { map: 10319, cell: 231, to: 10317 },
        Goal::Talk { npc: 859 },
        Goal::Answer { question: 3666, answer: 3232 },
        Goal::DialogClosed,
        Goal::Exit { map: 10317, cell: 16, to: 10314 },
        Goal::Exit { map: 10314, cell: 18, to: 10309 },
        Goal::Exit { map: 10309, cell: 20, to: 10308 },
        Goal::Exit { map: 10308, cell: 363, to: 10307 },
        Goal::Exit { map: 10307, cell: 247, to: 10306 },
        Goal::Exit { map: 10306, cell: 392, to: 10281 },
        Goal::Exit { map: 10281, cell: 218, to: 10282 },
        Goal::Talk { npc: 869 },
        Goal::Answer { question: 3710, answer: 3262 },
        Goal::Answer { question: 3724, answer: 3269 },
        Goal::Answer { question: 3723, answer: 3263 },
        Goal::Answer { question: 3725, answer: 3266 },
        Goal::DialogClosed,
        Goal::Console("ITEM 289 6".into()),
        Goal::Console("ITEM 421 6".into()),
        Goal::Talk { npc: 869 },
        Goal::Leave,
        Goal::Console("TP 10258 177".into()),
        Goal::Talk { npc: 870 },
        Goal::Answer { question: 3718, answer: 3258 },
        Goal::DialogClosed,
        Goal::Console("ITEM 311 4".into()),
        Goal::Talk { npc: 870 },
        Goal::Answer { question: 3719, answer: 3259 },
        Goal::DialogClosed,
        // the last quests of the island: 189 (have a friend), 191 and 193 (fights the giver starts), 199 (a
        // delivery) and 200 (on the west side)
        Goal::Exit { map: 10258, cell: 463, to: 10295 },
        Goal::Exit { map: 10295, cell: 405, to: 10297 },
        Goal::Exit { map: 10297, cell: 289, to: 10301 },
        Goal::Exit { map: 10301, cell: 260, to: 10302 },
        Goal::Exit { map: 10302, cell: 327, to: 10354 },
        Goal::Talk { npc: 879 },
        Goal::Answer { question: 3791, answer: 3328 },
        Goal::Answer { question: 3792, answer: 3330 },
        Goal::DialogClosed,
        Goal::Friend("Sentinela".into()),
        Goal::Talk { npc: 879 },
        Goal::Leave,
        Goal::Exit { map: 10354, cell: 324, to: 10302 },
        Goal::Exit { map: 10302, cell: 18, to: 10293 },
        Goal::Exit { map: 10293, cell: 16, to: 10281 },
        // the exit of the map 10280 toward 10303 is on a cell the client map does not let walk: the way by 10306
        Goal::Exit { map: 10281, cell: 405, to: 10306 },
        Goal::Exit { map: 10306, cell: 22, to: 10303 },
        Goal::Talk { npc: 880 },
        Goal::Answer { question: 3798, answer: 3335 },
        Goal::Answer { question: 3801, answer: 3333 },
        Goal::Fight { monster: 1002 },
        Goal::Exit { map: 10303, cell: 457, to: 10306 },
        Goal::Exit { map: 10306, cell: 455, to: 10311 },
        Goal::Exit { map: 10311, cell: 456, to: 10312 },
        Goal::Exit { map: 10312, cell: 453, to: 10332 },
        Goal::Talk { npc: 884 },
        Goal::Answer { question: 3813, answer: 3349 },
        Goal::Fight { monster: 984 },
        Goal::Talk { npc: 884 },
        Goal::Leave,
        Goal::Exit { map: 10332, cell: 18, to: 10312 },
        Goal::Exit { map: 10312, cell: 19, to: 10311 },
        Goal::Exit { map: 10311, cell: 20, to: 10306 },
        Goal::Exit { map: 10306, cell: 22, to: 10303 },
        Goal::Exit { map: 10303, cell: 318, to: 10304 },
        Goal::Talk { npc: 887 },
        Goal::Answer { question: 3832, answer: 3363 },
        Goal::DialogClosed,
        Goal::Console("ITEM 884 2".into()),
        Goal::Talk { npc: 887 },
        Goal::Leave,
        Goal::Console("TP 10273 276".into()),
        Goal::Talk { npc: 891 },
        Goal::Answer { question: 3850, answer: 3389 },
        Goal::Answer { question: 3851, answer: 3391 },
        Goal::Answer { question: 3852, answer: 3393 },
        Goal::Answer { question: 3853, answer: 3394 },
        Goal::DialogClosed,
        // the farming profession: the NPC of the map 10302 teaches it in three answers, then three wheat are gathered
        // on the map 10312 (next to it) with the skill of the profession
        Goal::Console("TP 10302 18".into()),
        Goal::Talk { npc: 849 },
        Goal::Answer { question: 3596, answer: 3182 },
        Goal::Answer { question: 3597, answer: 3185 },
        Goal::Answer { question: 3599, answer: 3190 },
        Goal::Leave,
        Goal::Console("TP 10312 77".into()),
        Goal::Equip { model: 8540, position: 1 },
        Goal::Harvest { item: 289, count: 3 },
    ]
}

impl Script {
    pub fn new(goals: Vec<Goal>) -> Self {
        Script {
            goals,
            at: 0,
            started_ms: None,
            last_try_ms: None,
            traffic_seen: 0,
            roam_next: 0,
            roam_misses: 0,
            stuck_at: None,
            stuck_tries: 0,
            fight_seen: false,
            fight_won: None,
            turn_seen: 0,
            turn_tries: std::collections::BTreeMap::new(),
            on_target: false,
            bought_base: None,
            sold_base: None,
            close_asked: false,
            step_limit_ms: 30_000,
            log: Vec::new(),
        }
    }

    /// Starts at goal `n` (1 = the first), for a character that already did the ones before.
    pub fn start_at(&mut self, n: usize) {
        self.at = n.saturating_sub(1).min(self.goals.len());
    }

    /// The goal being played, if any.
    pub fn current(&self) -> Option<&Goal> {
        self.goals.get(self.at)
    }

    fn map_of(app: &App) -> Option<u32> {
        app.game.map.as_ref().map(|m| m.id)
    }

    fn click_cell(app: &mut App, cell: i32) {
        let Some(map) = &app.game.map else { return };
        let (x, y) = map.grid.center(cell);
        app.event(Event::Click { x, y: y + 2.0 });
    }

    /// Whether the goal is reached now.
    fn reached(&self, goal: &Goal, app: &App) -> bool {
        let me = app.game.own_actor();
        match goal {
            Goal::Exit { to, .. } => Self::map_of(app) == Some(*to) && me.is_some(),
            Goal::Walk { map, cell } => Self::map_of(app) == Some(*map) && me.is_some_and(|a| a.cell == *cell),
            Goal::Talk { .. } => app.game.dialog.as_ref().is_some_and(|d| d.question.is_some()),
            Goal::Answer { question, .. } => {
                app.game.dialog.as_ref().is_none_or(|d| d.question.as_ref().is_some_and(|q| q.id != *question))
            }
            Goal::DialogClosed | Goal::Leave => app.game.dialog.is_none(),
            // judged in `tick`, which follows the fight
            Goal::Fight { .. } | Goal::Hunt { .. } => false,
            // done once sent (judged in `tick`)
            Goal::Console(_) | Goal::Friend(_) => true,
            Goal::Collect { item, count, .. } => app.game.fight.is_none() && carried(app, *item) >= *count,
            Goal::Harvest { item, count } => carried(app, *item) >= *count,
            Goal::Equip { model, position } => {
                app.game.items.values().any(|i| i.model == *model && i.position == Some(*position))
            }
            Goal::Inventory => app.ui.window_is(retro_game::windows::Kind::Inventory),
            Goal::Shop { .. } => app.game.shop.is_some(),
            Goal::Buy { model } => self.bought_base.is_some_and(|base| carried(app, *model) > base),
            Goal::Sell { model } => self.sold_base.is_some_and(|base| carried(app, *model) < base),
            Goal::Close => app.game.shop.is_none(),
            Goal::Trade { .. } | Goal::AcceptTrade => app.game.trade.as_ref().is_some_and(|t| t.open),
            Goal::Offer { model, quantity } => {
                let offered = Self::offered_of(app, *model);
                offered.is_some_and(|q| q >= *quantity)
            }
            Goal::OfferKamas(kamas) => app.game.trade.as_ref().is_some_and(|t| t.my_kamas == *kamas),
            Goal::TradeReady => app.game.trade.is_none(),
        }
    }

    /// How many of the bag items of this model the open trade offers (none when there is no trade or no such item).
    fn offered_of(app: &App, model: u32) -> Option<u32> {
        let trade = app.game.trade.as_ref().filter(|t| t.open)?;
        let id = app.game.items.values().find(|i| i.model == model && i.position.is_none())?.id;
        Some(trade.mine.iter().find(|x| x.item == id).map_or(0, |x| x.quantity))
    }

    /// Tries the goal once (a click), when the game is ready for it.
    fn try_goal(&mut self, goal: &Goal, app: &mut App) -> Option<String> {
        let idle = app.game.own_actor().is_some_and(|a| a.movement.is_none());
        match goal {
            Goal::Exit { map, cell, .. } | Goal::Walk { map, cell } => {
                // standing on the cell already (waiting for the server to move it): a click there would be a click
                // on the own character, which opens the emotes panel
                let me = app.game.own_actor().map(|a| a.cell);
                let here = me == Some(*cell);
                if Self::map_of(app) != Some(*map) || !idle || here {
                    return None;
                }
                // the server may stop a walk on a cell it does not let through (a scenery object it counts as an
                // obstacle) and then refuse the same path again: after three tries from the same cell, a detour
                // by a walkable cell three steps away, the one nearest to the target first, then the next ones
                if me == self.stuck_at {
                    self.stuck_tries += 1;
                } else {
                    self.stuck_at = me;
                    self.stuck_tries = 1;
                }
                if let (Some(from), true) = (me, self.stuck_tries > 3) {
                    let grid = &app.game.map.as_ref()?.grid;
                    let mut around: Vec<i32> = (0..grid.cells.len() as i32)
                        .filter(|c| grid.distance(*c, from) == 3 && grid.walkable(*c, false))
                        .collect();
                    around.sort_by_key(|c| (grid.distance(*c, *cell), *c));
                    if !around.is_empty() {
                        let detour = around[(self.stuck_tries as usize - 4) % around.len()];
                        Self::click_cell(app, detour);
                        return Some(format!("desvio pela casa {detour} (preso na casa {from})"));
                    }
                }
                // the client walks the shortest path; if it crosses another exit of the map, the server would stop
                // the walk there and move the character elsewhere: first a stop on a path that keeps clear of them
                if let Some(w) = me.and_then(|from| Self::waypoint(app, *map, from, *cell)) {
                    Self::click_cell(app, w);
                    return Some(format!("escala pela casa {w} para não passar por outra saída"));
                }
                Self::click_cell(app, *cell);
                Some(format!("clique na casa {cell} do mapa {map}"))
            }
            Goal::Talk { npc } => {
                if app.game.dialog.is_some() || !idle {
                    return None;
                }
                let found = app
                    .game
                    .actors
                    .values()
                    .find(|a| a.kind == Some(ActorKind::Npc) && a.name.parse::<u32>().ok() == Some(*npc))
                    .map(|a| a.cell);
                let cell = found?;
                Self::click_cell(app, cell);
                Some(format!("clique no NPC {npc} (casa {cell})"))
            }
            Goal::Answer { question, answer } => {
                let asked =
                    app.game.dialog.as_ref().and_then(|d| d.question.as_ref()).is_some_and(|q| q.id == *question);
                if !asked {
                    return None;
                }
                // the boxes are the ones of the last frame drawn, as on screen
                app.frame();
                let w = app.ui.dialog_boxes.borrow().answers.iter().find(|(a, _)| a == answer).map(|(_, w)| *w);
                let Some(w) = w else { return Some(format!("a resposta {answer} não está na pergunta {question}")) };
                app.event(Event::Click { x: w.x + w.w / 2.0, y: w.y + w.h / 2.0 });
                Some(format!("resposta {answer} à pergunta {question}"))
            }
            Goal::DialogClosed => None,
            Goal::Friend(name) => {
                app.game.map.as_ref()?;
                app.add_friend(name);
                Some(format!("pede amizade a {name}"))
            }
            Goal::Console(line) => {
                // on the map, standing (the server acts where the character is)
                if app.game.map.is_none() || !idle {
                    return None;
                }
                app.admin(line);
                Some(format!("console: {line}"))
            }
            Goal::Harvest { .. } => {
                if app.game.gathering.is_some() || !idle {
                    return None;
                }
                let me = app.game.own_actor().map(|a| a.cell);
                let cell = {
                    let grid = &app.game.map.as_ref()?.grid;
                    (0..grid.cells.len() as i32)
                        .filter(|c| Some(*c) != me && app.game.usable_skill(*c).is_some())
                        .min_by_key(|c| me.map_or(0, |m| grid.distance(*c, m)))?
                };
                Self::click_cell(app, cell);
                Some(format!("colhe na casa {cell}"))
            }
            Goal::Equip { model, position } => {
                let id = app.game.items.values().find(|i| i.model == *model && i.position.is_none())?.id;
                app.move_item(id, *position);
                Some(format!("veste o item {id} na posição {position}"))
            }
            Goal::Inventory => {
                app.frame();
                let (x, y) = app.ui.game_widget_centre(retro_game::ui::Role::OpenInventory)?;
                app.event(Event::Click { x, y });
                Some("clica no botão do inventário".into())
            }
            Goal::Shop { npc } => {
                if app.game.shop.is_some() {
                    return None;
                }
                let (id, cell) = app
                    .game
                    .actors
                    .values()
                    .find(|a| a.kind == Some(ActorKind::Npc) && a.name.parse::<u32>().ok() == Some(*npc))
                    .map(|a| (a.id, a.cell))?;
                // the menu of this NPC is open: its "buy/sell" action asks for the shop (a click elsewhere would close it)
                if app.game.npc_menu.as_ref().is_some_and(|m| m.npc == id) {
                    app.frame();
                    let w = app
                        .ui
                        .menu_boxes
                        .borrow()
                        .iter()
                        .find(|(a, _)| *a == retro_game::dialog::action::BUY_SELL)
                        .map(|(_, w)| *w)?;
                    app.event(Event::Click { x: w.x + w.w / 2.0, y: w.y + w.h / 2.0 });
                    return Some(format!("escolhe comprar/vender do NPC {npc}"));
                }
                if !idle {
                    return None;
                }
                Self::click_cell(app, cell);
                Some(format!("clique no NPC {npc} (casa {cell}): abre o menu"))
            }
            Goal::Buy { model } => {
                // asked once: the answer comes in the bag (judged in `reached`)
                if self.bought_base.is_some() {
                    return None;
                }
                let shop = app.game.shop.as_ref()?;
                if !shop.offers.iter().any(|o| o.model == *model) {
                    return None;
                }
                self.bought_base = Some(carried(app, *model));
                app.buy_one(*model);
                Some(format!("compra 1 unidade do modelo {model}"))
            }
            Goal::Sell { model } => {
                // asked once: the answer comes in the bag (judged in `reached`)
                if self.sold_base.is_some() || app.game.shop.is_none() {
                    return None;
                }
                let id = app.game.items.values().find(|i| i.model == *model && i.position.is_none())?.id;
                self.sold_base = Some(carried(app, *model));
                app.sell_one(id);
                Some(format!("vende 1 unidade do item {id} (modelo {model})"))
            }
            Goal::Trade { name } => {
                // asked from the menu of the character; a request already on its way is waited out
                if app.game.trade.is_some() || !idle {
                    return None;
                }
                let (id, cell) = app
                    .game
                    .actors
                    .values()
                    .find(|a| matches!(a.kind, Some(ActorKind::Character { .. })) && a.name == *name)
                    .map(|a| (a.id, a.cell))?;
                if app.game.npc_menu.as_ref().is_some_and(|m| m.npc == id) {
                    app.frame();
                    let w = app
                        .ui
                        .menu_boxes
                        .borrow()
                        .iter()
                        .find(|(a, _)| *a == retro_game::dialog::action::PLAYER_TRADE)
                        .map(|(_, w)| *w)?;
                    app.event(Event::Click { x: w.x + w.w / 2.0, y: w.y + w.h / 2.0 });
                    return Some(format!("escolhe troca com {name}"));
                }
                Self::click_cell(app, cell);
                Some(format!("clique em {name} (casa {cell}): abre o menu"))
            }
            Goal::AcceptTrade => {
                let asked = app.game.trade.as_ref().is_some_and(|t| !t.open && !t.asked_by_me);
                if !asked {
                    return None;
                }
                app.accept_trade();
                Some("aceita a troca (EA)".into())
            }
            Goal::Offer { model, quantity } => {
                let offered = Self::offered_of(app, *model)?;
                if offered >= *quantity {
                    return None;
                }
                let id = app.game.items.values().find(|i| i.model == *model && i.position.is_none())?.id;
                app.trade_item(id, quantity - offered);
                Some(format!("põe {} do item {id} na troca", quantity - offered))
            }
            Goal::OfferKamas(kamas) => {
                let t = app.game.trade.as_ref().filter(|t| t.open)?;
                if t.my_kamas == *kamas {
                    return None;
                }
                app.trade_kamas(*kamas);
                Some(format!("põe {kamas} kamas na troca"))
            }
            Goal::TradeReady => {
                // a mark is a toggle on the server, so it is said only while it is not set (the other side's change
                // takes it back, and the next try says it again)
                let t = app.game.trade.as_ref().filter(|t| t.open)?;
                if t.ready_mine {
                    return None;
                }
                app.trade_ready();
                Some("diz que a troca está pronta (EK)".into())
            }
            Goal::Close => {
                if self.close_asked || app.game.shop.is_none() {
                    return None;
                }
                self.close_asked = true;
                app.leave_exchange();
                Some("fecha a loja (EV)".into())
            }
            Goal::Leave => {
                app.game.dialog.as_ref()?;
                app.frame();
                let w = app.ui.dialog_boxes.borrow().close?;
                app.event(Event::Click { x: w.x + w.w / 2.0, y: w.y + w.h / 2.0 });
                Some("fecha o balão".into())
            }
            Goal::Fight { monster } | Goal::Collect { monster, .. } | Goal::Hunt { monster, .. } => {
                if app.game.fight.is_some() || !idle {
                    return None;
                }
                let groups = || app.game.actors.values().filter(|a| a.kind == Some(ActorKind::MonsterGroup));
                let wanted = groups().find(|a| a.name.split(',').any(|m| m.trim() == monster.to_string()));
                // collecting with no group of that monster here: the smallest group (two monsters at most) of another
                // kind, so that the map brings new groups (one may be the wanted one)
                let size = |a: &&retro_game::actors::MapActor| a.name.split(',').count();
                let other = || groups().filter(|a| size(a) <= 2).min_by_key(size);
                // groups only come back after being beaten: after a whole round of the roam without the monster,
                // one fight against the smallest group here makes the map bring a new one
                let round_done = match goal {
                    // without a roam there is nowhere else to look: the refill fight comes at once
                    Goal::Collect { roam, .. } | Goal::Hunt { roam, .. } => {
                        roam.is_empty() || self.roam_misses >= roam.len()
                    }
                    _ => false,
                };
                let group = match goal {
                    Goal::Collect { roam, .. } if roam.is_empty() => wanted.or_else(other),
                    Goal::Collect { .. } | Goal::Hunt { .. } if round_done => wanted.or_else(other),
                    _ => wanted,
                };
                let Some(group) = group else {
                    // no group to fight here: the next exit of the roam that starts on this map
                    let (Goal::Collect { roam, .. } | Goal::Hunt { roam, .. }) = goal else { return None };
                    let here = Self::map_of(app)?;
                    let n = roam.len();
                    let i = (0..n).map(|k| (self.roam_next + k) % n).find(|i| roam[*i].0 == here)?;
                    let (_, cell, to) = roam[i];
                    if app.game.own_actor().is_some_and(|a| a.cell == cell) {
                        return None;
                    }
                    self.roam_next = i + 1;
                    self.roam_misses += 1;
                    Self::click_cell(app, cell);
                    return Some(format!(
                        "nenhum grupo com o monstro {monster} aqui: vai para o mapa {to} (casa {cell})"
                    ));
                };
                let (cell, monsters) = (group.cell, group.name.clone());
                // standing on the group's cell (where the last fight left the character): a click there is a click
                // on the own character, so first a step off it
                if app.game.own_actor().is_some_and(|a| a.cell == cell) {
                    let grid = &app.game.map.as_ref()?.grid;
                    let off = (0..grid.cells.len() as i32)
                        .find(|c| grid.distance(*c, cell) == 1 && grid.walkable(*c, false))?;
                    Self::click_cell(app, off);
                    return Some(format!("sai da casa do grupo para a casa {off}"));
                }
                Self::click_cell(app, cell);
                self.on_target = monsters.split(',').any(|m| m.trim() == monster.to_string());
                Some(format!("clique no grupo {monsters} (casa {cell}; alvo {monster})"))
            }
        }
    }

    /// Won: no fighter of the other team is standing.
    fn won(f: &retro_game::fight::FightState) -> bool {
        let me = f.my_fighter();
        !f.fighters.values().any(|x| !x.dead && x.life > 0 && x.team.is_some() && me.is_some_and(|m| x.team != m.team))
    }

    /// A stop on the way from `from` to `to` when the direct path crosses an exit of the map other than `to`: the
    /// farthest cell of a path clear of the exits that the direct path reaches without crossing one.
    fn waypoint(app: &App, map: u32, from: i32, to: i32) -> Option<i32> {
        let exits: std::collections::HashSet<i32> =
            ISLAND_EXITS.iter().find(|(m, _)| *m == map)?.1.iter().copied().filter(|c| *c != to).collect();
        clear_stop(&app.game.map.as_ref()?.grid, &exits, from, to)
    }
}

/// The stop of [`Script`]'s walks: when the direct path from `from` to `to` crosses one of `exits`, the farthest
/// cell of a path clear of them that the direct path reaches without crossing one; `None` when the direct path is
/// clear (or nothing better is found).
pub fn clear_stop(
    grid: &retro_game::grid::Grid,
    exits: &std::collections::HashSet<i32>,
    from: i32,
    to: i32,
) -> Option<i32> {
    use retro_game::pathfinding::{find_path, PathOptions};
    {
        let crosses = |p: &[i32]| p.iter().any(|c| exits.contains(c));
        let direct = find_path(grid, from, to, &PathOptions::default())?;
        if !crosses(&direct) {
            return None;
        }
        let clear = find_path(grid, from, to, &PathOptions { occupied: exits.clone(), ..PathOptions::default() })?;
        clear
            .iter()
            .rev()
            .skip(1)
            .find(|w| find_path(grid, from, **w, &PathOptions::default()).is_some_and(|p| !crosses(&p)))
            .copied()
    }
}

impl Script {
    /// One action of mine in the fight: ready in the placement; in my turn, a spell that reaches the nearest enemy,
    /// else a step toward it, else passing.
    fn fight_action(&mut self, app: &mut App) -> Option<String> {
        use retro_game::fight::FightPhase;
        let f = app.game.fight.as_ref()?;
        let grid = &app.game.map.as_ref()?.grid;
        match f.phase {
            FightPhase::Placement => {
                if f.my_fighter().is_some_and(|m| m.ready) {
                    return None;
                }
                app.event(Event::Confirm);
                Some("pronto".into())
            }
            FightPhase::Running if f.my_turn() => {
                if app.game.own_actor().is_some_and(|a| a.movement.is_some()) {
                    return None;
                }
                let me = f.my_fighter()?.clone();
                let target = f
                    .fighters
                    .values()
                    .filter(|x| !x.dead && x.life > 0 && x.team.is_some() && x.team != me.team)
                    .min_by_key(|x| grid.distance(me.cell, x.cell))
                    .map(|x| x.cell)?;
                // a new turn of mine: nothing tried yet
                if self.turn_seen != f.my_turns {
                    self.turn_seen = f.my_turns;
                    self.turn_tries.clear();
                }
                let actions: u32 = self.turn_tries.values().sum();
                // damage first (effects 91 to 100 take life), then any other spell; each one twice a turn at most,
                // since the server may still refuse what the client allows
                let hurts =
                    |l: &retro_data::typed_lang::SpellLevel| l.effects.iter().any(|e| (91..=100).contains(&e.effect));
                let usable = |id: &u32, l: &retro_data::typed_lang::SpellLevel| {
                    f.check_cast(grid, l, target).is_ok()
                        && f.check_limits(*id, l, target).is_ok()
                        && self.turn_tries.get(id).copied().unwrap_or(0) < 2
                };
                let levels = &app.game.spell_levels;
                let spell = levels
                    .iter()
                    .filter(|(_, l)| hurts(l))
                    .find(|(id, l)| usable(id, l))
                    .or_else(|| levels.iter().find(|(id, l)| usable(id, l)))
                    .map(|(id, _)| *id);
                if let (Some(spell), true) = (spell, actions < 12) {
                    *self.turn_tries.entry(spell).or_default() += 1;
                    app.game.select_spell(spell);
                    Self::click_cell(app, target);
                    return Some(format!("feitiço {spell} na casa {target}"));
                }
                let step = f
                    .reachable(grid)
                    .into_iter()
                    .filter(|c| grid.distance(*c, target) >= 1)
                    .min_by_key(|c| grid.distance(*c, target))
                    .filter(|c| grid.distance(*c, target) < grid.distance(me.cell, target));
                if let Some(cell) = step {
                    Self::click_cell(app, cell);
                    return Some(format!("anda para a casa {cell}"));
                }
                app.event(Event::Confirm);
                Some("passa a vez".into())
            }
            _ => None,
        }
    }

    /// Starts from where the character already is along the exits: on the map of an exit, from that exit; on the
    /// map an exit leads to, after it.
    fn resume(&mut self, app: &App) {
        let Some(here) = Self::map_of(app) else { return };
        // only a trip that does not start here is moved along; any other goal is played where it is
        if !matches!(self.goals.get(self.at), Some(Goal::Exit { map, .. }) if *map != here) {
            return;
        }
        // the first exit from here on that starts on this map or leads to it (a route may pass a map twice)
        let at = self.goals.iter().enumerate().skip(self.at).find_map(|(i, g)| match g {
            Goal::Exit { map, .. } if *map == here => Some(i),
            Goal::Exit { to, .. } if *to == here => Some(i + 1),
            _ => None,
        });
        if let Some(at) = at.filter(|a| *a > self.at) {
            self.log.push(format!("     já no mapa {here}: começa no passo {}", at + 1));
            self.at = at;
        }
    }

    /// Advances the script at `now_ms`.
    pub fn tick(&mut self, app: &mut App, now_ms: u64) -> Outcome {
        // the messages of the moment go to the log, so a failed step shows what the server said
        for line in app.traffic.iter().skip(self.traffic_seen) {
            self.log.push(format!("       {}", line.chars().take(120).collect::<String>()));
        }
        self.traffic_seen = app.traffic.len();
        let Some(goal) = self.goals.get(self.at).cloned() else { return Outcome::Finished };
        let started = *self.started_ms.get_or_insert(now_ms);
        if goal.monster().is_some() {
            if let Some(f) = &app.game.fight {
                if !self.fight_seen {
                    self.fight_seen = true;
                    // a fight started: the roam counts again from zero after it
                    self.roam_misses = 0;
                    self.log.push("     a luta começou".into());
                }
                if f.phase == retro_game::fight::FightPhase::Ended && self.fight_won.is_none() {
                    self.fight_won = Some(Self::won(f));
                }
            }
            // the end and the map coming back may arrive together: the game keeps the fight that ended
            if self.fight_seen && self.fight_won.is_none() && app.game.fight.is_none() {
                self.fight_won = app.game.last_fight.as_ref().map(Self::won);
            }
            if self.fight_seen && app.game.fight.is_none() && app.game.own_actor().is_some() {
                let won = self.fight_won.unwrap_or(false);
                let result = if won { "vitória" } else { "derrota" };
                let target = !matches!(goal, Goal::Hunt { .. }) || self.on_target;
                let mark = if target { "ok  " } else { "    " };
                self.log.push(format!("{mark} luta de {goal:?} em {} ms: {result}", now_ms - started));
                self.fight_seen = false;
                self.fight_won = None;
                self.last_try_ms = None;
                if !won {
                    return Outcome::Failed(format!("{goal:?}: derrota"));
                }
                let on_target = std::mem::take(&mut self.on_target);
                if let Goal::Collect { item, .. } = goal {
                    // one more fight, unless the bag already has enough (checked below)
                    self.log.push(format!("     na bolsa: {} do item {item}", carried(app, item)));
                } else if matches!(goal, Goal::Hunt { .. }) && !on_target {
                    // a fight that was not with the hunted monster (a group that attacked on the way): go on hunting
                    self.log.push("     luta sem o monstro caçado: continua".into());
                } else {
                    self.at += 1;
                    self.started_ms = None;
                    return if self.at == self.goals.len() { Outcome::Finished } else { Outcome::Running };
                }
            }
        }
        // an answer counts only once it was clicked (no dialog at all is not an answer given)
        let answered = !matches!(goal, Goal::Answer { .. } | Goal::Console(_) | Goal::Friend(_) | Goal::Buy { .. })
            || self.last_try_ms.is_some();
        if answered && self.reached(&goal, app) {
            self.log.push(format!("ok   {goal:?} em {} ms", now_ms - started));
            self.at += 1;
            self.started_ms = None;
            self.last_try_ms = None;
            return if self.at == self.goals.len() { Outcome::Finished } else { Outcome::Running };
        }
        // a trip that does not start where the character is (a start further on, or a roam that ended elsewhere)
        let before = self.at;
        self.resume(app);
        if self.at != before {
            self.started_ms = None;
            self.last_try_ms = None;
            return Outcome::Running;
        }
        let limit = match goal {
            Goal::Fight { .. } => self.step_limit_ms * 20,
            Goal::Collect { .. } | Goal::Hunt { .. } | Goal::Harvest { .. } => self.step_limit_ms * 80,
            _ => self.step_limit_ms,
        };
        if now_ms >= started + limit {
            let why = format!("{goal:?} não aconteceu em {limit} ms");
            self.log.push(format!("FALHA {why}"));
            return Outcome::Failed(why);
        }
        // one try every 2 s at most outside a fight (the server answers in between), every 0.8 s in it
        let in_fight = app.game.fight.is_some();
        let pause = if in_fight { 800 } else { 2000 };
        if self.last_try_ms.is_none_or(|t| now_ms >= t + pause) {
            let tried = if in_fight { self.fight_action(app) } else { self.try_goal(&goal, app) };
            if let Some(what) = tried {
                self.log.push(format!("     {what}"));
                self.last_try_ms = Some(now_ms);
            }
        }
        Outcome::Running
    }
}

/// `saida:MAPA:CASA:DESTINO`: a script of one goal, walking to the exit cell CASA of MAPA, which leads to DESTINO (the
/// `--script` of a run that proves one exit of the server; the tutorial keeps its own list).
pub fn exit_script(spec: &str) -> Result<Vec<Goal>, String> {
    let bad = || format!("roteiro de saída: use saida:MAPA:CASA:DESTINO ({spec})");
    match spec.split(':').collect::<Vec<_>>().as_slice() {
        ["saida", map, cell, to] => {
            let map = map.parse::<u32>().map_err(|_| bad())?;
            let cell = cell.parse::<i32>().ok().filter(|c| *c >= 0).ok_or_else(bad)?;
            let to = to.parse::<u32>().map_err(|_| bad())?;
            Ok(vec![Goal::Exit { map, cell, to }])
        }
        _ => Err(bad()),
    }
}

/// `luta:MODELO`: a script of one goal, fighting the group with the monster model MODELO until the fight is over,
/// won or lost (the `--script` of a run that proves a fight of the server).
pub fn fight_script(spec: &str) -> Result<Vec<Goal>, String> {
    let bad = || format!("roteiro de luta: use luta:MODELO ({spec})");
    match spec.split(':').collect::<Vec<_>>().as_slice() {
        ["luta", monster] => {
            let monster = monster.parse::<u32>().map_err(|_| bad())?;
            Ok(vec![Goal::Fight { monster }])
        }
        _ => Err(bad()),
    }
}

/// `inventario`, `vestir:MODELO:POSICAO`, `loja:MODELO_NPC`, `comprar:MODELO_ITEM`, `vender:MODELO_ITEM` and `fechar`,
/// and the trade with another player `trocar:NOME`, `aceitar`, `oferecer:MODELO:QTD`, `kamas:QTD` and `pronto`,
/// joined by `+` to run in this order (the `--script` of a run that proves the inventory: open the window, then wear
/// the item of the model at the position, spec 17 §3; or the shop: open the NPC's shop, buy one unit of an offer,
/// sell one unit of a bag item and close the shop, spec 41 §4t).
pub fn item_script(spec: &str) -> Result<Vec<Goal>, String> {
    let bad = || {
        format!(
            "roteiro de inventário ou loja: use inventario, vestir:MODELO:POSICAO, loja:MODELO_NPC, comprar:MODELO_ITEM, vender:MODELO_ITEM ou fechar, juntos com + ({spec})"
        )
    };
    spec.split('+')
        .map(|part| match part.split(':').collect::<Vec<_>>().as_slice() {
            ["inventario"] => Ok(Goal::Inventory),
            ["loja", npc] => Ok(Goal::Shop { npc: npc.parse::<u32>().map_err(|_| bad())? }),
            ["comprar", model] => Ok(Goal::Buy { model: model.parse::<u32>().map_err(|_| bad())? }),
            ["vender", model] => Ok(Goal::Sell { model: model.parse::<u32>().map_err(|_| bad())? }),
            ["fechar"] => Ok(Goal::Close),
            ["trocar", name] if !name.is_empty() => Ok(Goal::Trade { name: (*name).to_owned() }),
            ["aceitar"] => Ok(Goal::AcceptTrade),
            ["oferecer", model, quantity] => {
                let quantity = quantity.parse::<u32>().ok().filter(|q| *q > 0).ok_or_else(bad)?;
                Ok(Goal::Offer { model: model.parse::<u32>().map_err(|_| bad())?, quantity })
            }
            ["kamas", kamas] => Ok(Goal::OfferKamas(kamas.parse::<i64>().ok().filter(|k| *k >= 0).ok_or_else(bad)?)),
            ["pronto"] => Ok(Goal::TradeReady),
            ["vestir", model, position] => {
                let model = model.parse::<u32>().map_err(|_| bad())?;
                let position = position.parse::<u8>().ok().filter(|p| *p <= 15).ok_or_else(bad)?;
                Ok(Goal::Equip { model, position })
            }
            _ => Err(bad()),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shop_script_opens_the_npc_shop_and_buys_one() {
        assert_eq!(item_script("loja:2+comprar:100"), Ok(vec![Goal::Shop { npc: 2 }, Goal::Buy { model: 100 }]));
        assert!(item_script("comprar:x").is_err());
    }

    #[test]
    fn shop_script_sells_one_and_closes() {
        assert_eq!(
            item_script("loja:2+comprar:100+vender:100+fechar"),
            Ok(vec![Goal::Shop { npc: 2 }, Goal::Buy { model: 100 }, Goal::Sell { model: 100 }, Goal::Close])
        );
        assert!(item_script("vender:x").is_err());
        assert!(item_script("fechar:1").is_err());
    }

    #[test]
    fn item_script_reads_the_inventory_and_the_wear_steps() {
        assert_eq!(item_script("inventario"), Ok(vec![Goal::Inventory]));
        assert_eq!(
            item_script("inventario+vestir:100:6"),
            Ok(vec![Goal::Inventory, Goal::Equip { model: 100, position: 6 }])
        );
        assert!(item_script("vestir:100").is_err());
        assert!(item_script("vestir:100:16").is_err());
        assert!(item_script("vestir:x:6").is_err());
        assert!(item_script("inventario:1").is_err());
        assert!(item_script("luta:490").is_err());
    }

    #[test]
    fn fight_script_reads_the_monster_model() {
        assert_eq!(fight_script("luta:490"), Ok(vec![Goal::Fight { monster: 490 }]));
        assert!(fight_script("luta:").is_err());
        assert!(fight_script("luta:490:1").is_err());
        assert!(fight_script("luta:x").is_err());
        assert!(fight_script("saida:1001:434:1002").is_err());
    }

    #[test]
    fn exit_script_reads_map_cell_and_destination() {
        assert_eq!(exit_script("saida:1001:434:1002"), Ok(vec![Goal::Exit { map: 1001, cell: 434, to: 1002 }]));
        assert!(exit_script("saida:1001:434").is_err());
        assert!(exit_script("andar:1001:434:1002").is_err());
        assert!(exit_script("saida:1001:-1:1002").is_err());
        assert!(exit_script("saida:x:434:1002").is_err());
    }
}
