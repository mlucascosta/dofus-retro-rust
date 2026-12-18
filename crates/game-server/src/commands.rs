//! The commands the game accepts as text (spec 51): the administration groups, the catalogue of the console commands
//! and the reading of the dot commands of the chat. Everything here is pure; the session runs the effects
//! (`session/console.rs`).

use std::sync::OnceLock;
use std::time::Instant;

/// An order one session leaves for another one (the target of a console command lives on its own connection); the
/// target runs it at its next tick (see `Presence::give_order`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Order {
    /// Go to this cell of this map.
    Teleport { map: u32, cell: i32 },
    /// The connection is closed after this text is shown to the player.
    Kick { notice: String },
    /// Join the fight of the character `target` once the server clock reaches `due_ms` (a follower of the master of
    /// the group, after its interval).
    JoinFight { target: i64, due_ms: u64 },
}

/// One command of the console: name, arguments and what it does.
pub struct CommandInfo {
    pub name: &'static str,
    pub args: &'static str,
    pub desc: &'static str,
}

/// The console commands that have code (the others the game has are listed by the groups but do nothing yet).
pub const COMMANDS: &[CommandInfo] = &[
    CommandInfo {
        name: "HELP",
        args: "[Commande]",
        desc: "Lists the commands of the group, or the ones whose name holds the text.",
    },
    CommandInfo { name: "INFOS", args: "", desc: "Information about the server." },
    CommandInfo { name: "GON", args: "[Pseudo]", desc: "Go to a player." },
    CommandInfo { name: "TP", args: "[mapId] [cellId]", desc: "Go to a map and cell." },
    CommandInfo { name: "SAVE", args: "", desc: "Writes the state of the players." },
    CommandInfo { name: "KICK", args: "[Pseudo]", desc: "Removes the player from the server." },
    CommandInfo { name: "KAMAS", args: "[qté] [Pseudo]", desc: "Adds kamas, or takes them with a minus sign." },
    CommandInfo { name: "LEVEL", args: "[niveau] [Pseudo]", desc: "Raises the level of a player; it never lowers it." },
    CommandInfo { name: "ITEM", args: "[itemId] [qté] [jp]", desc: "Adds an item to your bag." },
    CommandInfo { name: "NGO", args: "[Pseudo]", desc: "Brings a player to you." },
    CommandInfo { name: "DEBUG", args: "[Pseudo]", desc: "Takes the player to the save point." },
    CommandInfo {
        name: "SETGROUPE",
        args: "[groupeId] [Pseudo]",
        desc: "Changes the group of the player; -1 for none.",
    },
    CommandInfo { name: "STARTFIGHT", args: "", desc: "Starts the fight you are in." },
    CommandInfo { name: "INCARNAM", args: "", desc: "Takes you to Incarnam." },
    CommandInfo { name: "ASTRUB", args: "", desc: "Takes you to Astrub." },
    CommandInfo { name: "A", args: "[message]", desc: "Sends a message to everyone, under the name Server." },
    CommandInfo { name: "ENERGIE", args: "[Nombre] [Pseudo]", desc: "Adds energy to a player." },
    CommandInfo {
        name: "LIFE",
        args: "[Pourcentage] [Pseudo]",
        desc: "Sets the life of a player as a percentage of the maximum.",
    },
    CommandInfo { name: "ANAME", args: "[message]", desc: "Sends a message to the whole server; HTML is allowed." },
    CommandInfo { name: "WHO", args: "", desc: "Lists the players in the game (the first 30)." },
    CommandInfo { name: "WHOALL", args: "", desc: "Lists every player in the game." },
    CommandInfo { name: "WHOFIGHT", args: "", desc: "Lists the players in a fight." },
    CommandInfo { name: "WHOIS", args: "[Pseudo]", desc: "Shows the characters of the account of a player." },
    CommandInfo { name: "MAPINFO", args: "", desc: "Lists the NPCs and the players of your map." },
    CommandInfo { name: "ETATSERVER", args: "[etat]", desc: "Changes the state of the server." },
    CommandInfo { name: "SHOWITEM", args: "[Pseudo]", desc: "Lists what a player carries." },
    CommandInfo { name: "SHOWBANK", args: "[Pseudo]", desc: "Lists what the bank of a player holds." },
    CommandInfo { name: "JAIL", args: "[Pseudo]", desc: "Sends a player to the jail." },
    CommandInfo { name: "UNJAIL", args: "[Pseudo]", desc: "Takes a jailed player to the save point." },
    CommandInfo { name: "BAN", args: "[Pseudo] [jours]", desc: "Bans the account of a player (no days: for ever)." },
    CommandInfo { name: "BANACCOUNT", args: "[compte]", desc: "Bans an account for ever." },
    CommandInfo { name: "BANBYID", args: "[id]", desc: "Bans the account of the character with that number." },
    CommandInfo { name: "UNBAN", args: "[Pseudo]", desc: "Lifts the ban of the account of a player." },
    CommandInfo { name: "KICKALL", args: "", desc: "Removes every player that is not staff." },
    CommandInfo { name: "RES", args: "[Pseudo]", desc: "Revives a player." },
    CommandInfo { name: "SHUTDOWN", args: "[1|0] [minutes]", desc: "Schedules (1) or cancels (0) a restart." },
    CommandInfo { name: "EXIT", args: "", desc: "Restarts the server now." },
    CommandInfo { name: "FREEZE", args: "[Pseudo]", desc: "Blocks or frees the movement of a player." },
    CommandInfo { name: "NOAGRO", args: "[Pseudo]", desc: "Protects a player from attacks, or ends it." },
    CommandInfo { name: "BLOCKFIGHT", args: "[1|0]", desc: "Blocks (1) or frees (0) the fights." },
    CommandInfo { name: "BLOCKMAP", args: "[1|0]", desc: "Blocks (1) or frees (0) the maps." },
    CommandInfo { name: "BLOCKTRADE", args: "[1|0]", desc: "Blocks (1) or frees (0) the trades." },
    CommandInfo { name: "SETMAX", args: "[nombre]", desc: "Sets the most players the server takes." },
    CommandInfo { name: "SPELLPOINT", args: "[nombre] [Pseudo]", desc: "Adds spell points." },
    CommandInfo { name: "CAPITAL", args: "[nombre] [Pseudo]", desc: "Adds characteristic points." },
    CommandInfo { name: "DELINVENTORY", args: "[Pseudo]", desc: "Deletes everything a player carries." },
    CommandInfo { name: "SEND", args: "[paquet]", desc: "Sends a raw packet to yourself." },
    CommandInfo { name: "SENDTO", args: "[Pseudo] [paquet]", desc: "Sends a raw packet to a player." },
    CommandInfo { name: "SENDTOMAP", args: "[paquet]", desc: "Sends a raw packet to your map." },
    CommandInfo { name: "SHOWRIGHTGROUPE", args: "[groupe] [Commande]", desc: "Lists the commands of a group." },
    CommandInfo { name: "JOBLEFT", args: "", desc: "Cancels the job action in progress." },
    CommandInfo { name: "WALKFAST", args: "", desc: "Turns instant walking on or off." },
    CommandInfo { name: "SHOWPOINTS", args: "[Pseudo]", desc: "Shows the shop points of a player." },
    CommandInfo { name: "SHOWSTORE", args: "[Pseudo]", desc: "Lists what is on the stand of a player." },
    CommandInfo { name: "ONLINE", args: "[Pseudo]", desc: "Sends a player away and reads its state again." },
    CommandInfo { name: "XPJOB", args: "[job] [xp] [Pseudo]", desc: "Adds experience to a job of a player." },
    CommandInfo { name: "LJOB", args: "[job] [Pseudo]", desc: "Makes a player learn a job." },
    CommandInfo { name: "DELJOB", args: "[job] [Pseudo]", desc: "Makes a player forget a job." },
    CommandInfo { name: "RENAMEGUILDE", args: "[ancien] [nouveau]", desc: "Renames a guild." },
    CommandInfo { name: "RENAMEPERSO", args: "[ancien] [nouveau]", desc: "Renames a character." },
    CommandInfo { name: "LISTEXTRA", args: "", desc: "Lists the extra monsters." },
    CommandInfo { name: "GETAREA", args: "", desc: "Shows the sub-area of your map." },
    CommandInfo { name: "ITEMTYPE", args: "[type,type,]", desc: "Lists the equipment models of the types." },
    CommandInfo { name: "LINEM", args: "[monster,monster]", desc: "Lists the levels of the grades of the monsters." },
    CommandInfo { name: "LISTMAP", args: "", desc: "Lists the maps on the position of your map." },
    CommandInfo { name: "LISTTYPE", args: "[type]", desc: "Lists the item models of a type." },
    CommandInfo { name: "ITEMSET", args: "[panoplie] [MAX]", desc: "Adds the pieces of an item set to your bag." },
    CommandInfo { name: "RESET", args: "[Pseudo]", desc: "Takes back the characteristic points of a player." },
    CommandInfo { name: "RESETALL", args: "", desc: "Takes back the characteristic points of everyone." },
    CommandInfo { name: "LOG", args: "", desc: "Turns the console records on or off." },
    CommandInfo { name: "MPTOTP", args: "", desc: "Turns the private message teleport on or off." },
];

/// What a group of administration may use.
#[derive(Debug, PartialEq, Eq)]
enum Rights {
    All,
    Only(&'static [&'static str]),
}

/// A group of administration (spec 51 §1).
#[derive(Debug, PartialEq, Eq)]
pub struct Group {
    pub id: i32,
    pub name: &'static str,
    /// The marker "is a player's group" of the game; false for the three groups it has.
    pub is_player: bool,
    rights: Rights,
}

const COMMUNITY_MANAGER: &[&str] = &[
    "ONLINE",
    "ANAME",
    "INFOS",
    "STARTFIGHT",
    "GON",
    "TP",
    "KICKFIGHT",
    "DEBUG",
    "WHO",
    "WHOALL",
    "MUTE",
    "UNMUTE",
    "JAIL",
    "UNJAIL",
    "MUTEMAP",
    "KICK",
    "RES",
    "ENERGIE",
    "LIFE",
    "ALIGN",
    "ADDHONOR",
    "NGO",
    "SHOWITEM",
    "SHOWBANK",
    "SHOWSTORE",
    "SHOWMOUNT",
    "SHUTDOWN",
    "EXIT",
    "BLOCKFIGHT",
    "NOAGRO",
    "SPAWN",
    "RMOBS",
    "CLEANFIGHT",
    "MPTOTP",
    "RETURNTP",
    "UNBAN",
    "UNBANIP",
    "RENAMEPERSO",
    "RENAMEGUILDE",
    "DELJOB",
    "DEMORPHALL",
    "MORPH",
    "WHOIS",
    "ERASEMAP",
    "SIZE",
    "GETCASES",
    "LISTMAP",
    "WALKFAST",
    "ADDTRIGGER",
    "DELTRIGGER",
    "SAVETHAT",
    "APPLYTHAT",
    "STRIGGER",
    "APTRIGGER",
    "BANIP",
    "FLOOD",
    "A",
    "FREEZE",
    "BLOCKMAP",
    "MAPINFO",
    "MOVEMOB",
    "ADDNPC",
    "DELNPC",
    "A1",
    "B1",
    "C1",
    "DELNPCITEM",
    "ADDNPCITEM",
    "SHOWPOINTS",
    "LISTTYPE",
    "LISTEXTRA",
    "TITRE",
    "FULLMORPH",
    "UNFULLMORPH",
    "PETSRES",
    "LJOB",
    "HONOR",
    "ADDSF",
    "RSF",
    "MSF",
    "SF",
    "ISSF",
    "SHOWSF",
    "HAVESF",
    "DALLSFBUG",
    "APPLYALEASF",
    "SHOWFIGHTPOS",
    "ADDFIGHTPOS",
    "DELFIGHTPOS",
    "DELALLFIGHTPOS",
    "ADDMOBSUBAREA",
    "GSMOBSUBAREA",
    "INV",
    "INCARNAM",
    "ASTRUB",
    "WHOFIGHT",
    "ENDFIGHTALL",
    "BANBYID",
    "BANACCOUNT",
    "ETATSERVER",
    "FINDEXTRAMONSTER",
    "MUTEIP",
    "UNMUTEIP",
];

const GROUPS: [Group; 3] = [
    Group { id: 1, name: "Fondateur", is_player: false, rights: Rights::All },
    Group { id: 2, name: "Administrateur", is_player: false, rights: Rights::All },
    Group { id: 3, name: "Community Manager", is_player: false, rights: Rights::Only(COMMUNITY_MANAGER) },
];

/// The group with this number; `None` for -1 and for a number the game has no group for.
pub fn group(id: i32) -> Option<&'static Group> {
    GROUPS.iter().find(|g| g.id == id)
}

/// Every group, in the order of their numbers.
pub fn groups() -> &'static [Group] {
    &GROUPS
}

impl Group {
    /// Whether the group may use the command `name`: a group of all commands accepts any name; the others compare
    /// exactly, capitals included.
    pub fn allows(&self, name: &str) -> bool {
        match self.rights {
            Rights::All => true,
            Rights::Only(list) => list.contains(&name),
        }
    }

    /// The catalogue commands of the group, in the catalogue's order.
    pub fn commands(&self) -> impl Iterator<Item = &'static CommandInfo> + '_ {
        COMMANDS.iter().filter(|c| self.allows(c.name))
    }
}

/// The lines the console answers to `HELP [part]` for a group: the heading, then one line per command (those whose
/// name holds `part` when there is one).
pub fn help_lines(group: &Group, part: Option<&str>) -> Vec<String> {
    let heading = match part {
        None => format!("\nYou are in the GM group {}.\nAvailable commands:\n", group.name),
        Some(_) => format!("\nYou are in the GM group {}.\nCommands found:\n", group.name),
    };
    let mut lines = vec![heading];
    let wanted = part.map(str::to_uppercase);
    for c in group.commands() {
        if wanted.as_deref().is_some_and(|w| !c.name.contains(w)) {
            continue;
        }
        let args = if c.args.is_empty() { String::new() } else { format!(" + {}", c.args) };
        lines.push(format!("<u>{}{args}</u> - {}", c.name, c.desc));
    }
    lines
}

/// What the dot commands of the chat are (spec 51 §3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerCommand {
    Help,
    Infos,
    Staff,
    Deblo,
    SavePos,
    Start,
    /// `.all <text>`: the general channel.
    All,
    /// `.noall`: turns the general channel off or on for the speaker.
    NoAll,
    /// `.walkfast`: instant walking on or off.
    WalkFast,
    /// `.vip`: what the VIP gives.
    Vip,
    /// `.banque`: the bank from anywhere.
    Bank,
    /// `.transfert [bank]`: moves the bag to the bank, or back.
    Transfer,
    /// `.master`, `.pass` and `.interval`: the mules of the group.
    Master,
    Pass,
    Interval,
    /// `.groupe`: a group with the other characters that play from the same address.
    Group,
    /// `.event`: subscribes to the open event.
    Event,
    /// `.auction [show|price]`: the auction queue.
    Auction,
    /// Not a command of the game: the help text answers.
    Unknown,
}

/// The game's match: the line is longer than the name, and the letters after the dot equal the name without regard to
/// case.
fn matches_name(line: &[char], name: &str) -> bool {
    let n = name.chars().count();
    line.len() > n && line[1..=n].iter().collect::<String>().to_lowercase() == name.to_lowercase()
}

/// Reads one chat line. `None` when it does not start with a dot (then it is speech). The `|` is dropped first.
pub fn player_command(text: &str) -> Option<PlayerCommand> {
    let line: Vec<char> = text.chars().filter(|c| *c != '|').collect();
    if line.first() != Some(&'.') {
        return None;
    }
    let is = |name: &str| matches_name(&line, name);
    let any = |names: &[&str]| names.iter().any(|n| is(n));
    Some(if is("help") {
        PlayerCommand::Help
    } else if is("all") && line.len() > 5 {
        PlayerCommand::All
    } else if is("noall") {
        PlayerCommand::NoAll
    } else if any(&["staff", "admin"]) {
        PlayerCommand::Staff
    } else if is("deblo") {
        PlayerCommand::Deblo
    } else if is("infos") {
        PlayerCommand::Infos
    } else if any(&["master", "maitre", "maître", "maestro"]) {
        PlayerCommand::Master
    } else if is("pass") {
        PlayerCommand::Pass
    } else if is("interval") {
        PlayerCommand::Interval
    } else if any(&["start", "astrub"]) {
        PlayerCommand::Start
    } else if is("walkfast") {
        PlayerCommand::WalkFast
    } else if is("vip") {
        PlayerCommand::Vip
    } else if is("savepos") {
        PlayerCommand::SavePos
    } else if is("transfert") {
        PlayerCommand::Transfer
    } else if is("banque") {
        PlayerCommand::Bank
    } else if is("groupe") {
        PlayerCommand::Group
    } else if is("event") {
        PlayerCommand::Event
    } else if is("auction") {
        PlayerCommand::Auction
    } else {
        PlayerCommand::Unknown
    })
}

/// The most kamas a character may hold through the console.
pub const MAX_KAMAS: u64 = 1_000_000_000;

/// Kamas after adding `delta` to `current`: never below 0 or above `MAX_KAMAS`.
pub fn kamas_after(current: u64, delta: i64) -> u64 {
    let sum = i128::from(current) + i128::from(delta);
    sum.clamp(0, i128::from(MAX_KAMAS)) as u64
}

/// The text of `ANAME` as it goes out: a tag that does not close loses its `<` and `>`.
pub fn announcement_text(text: &str) -> String {
    let opens = text.contains('<');
    if opens && (!text.contains('>') || !text.contains("</")) {
        return text.replace(['<', '>'], "");
    }
    text.to_owned()
}

/// The text the help command answers.
pub const PLAYER_HELP: &str = "The available commands are:\n <b>.help</b> - This list.\n <b>.infos</b> - Information about the server.\n <b>.deblo</b> - Unblocks you by moving you to a free cell.\n <b>.staff</b> - Shows the staff members connected.\n <b>.start</b> - Takes you back to Astrub.\n <b>.savepos</b> - Takes you to your save point.";

/// The map and cell of the console command `INCARNAM`.
pub const INCARNAM: (u32, i32) = (10292, 284);

/// The map and cell of the console command `ASTRUB` (the dot command `.start` goes to `ASTRUB_DOT`).
pub const ASTRUB_CONSOLE: (u32, i32) = (7411, 311);

/// The map and cell of `.start` and `.astrub`.
pub const ASTRUB_DOT: (u32, i32) = (952, 250);

static STARTED: OnceLock<Instant> = OnceLock::new();

/// Called when the server starts: `uptime` counts from here.
pub fn mark_start() {
    let _ = STARTED.set(Instant::now());
}

/// Seconds since `mark_start` (zero when it was never called).
pub fn uptime_secs() -> u64 {
    STARTED.get().map_or(0, |t| t.elapsed().as_secs())
}

/// `<d>d <h>h <m>m <s>s` of a number of seconds.
pub fn uptime_text(secs: u64) -> String {
    format!("{}d {}h {}m {}s", secs / 86_400, secs % 86_400 / 3_600, secs % 3_600 / 60, secs % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_three_groups_and_their_rights() {
        assert_eq!(group(1).map(|g| g.name), Some("Fondateur"));
        assert_eq!(group(2).map(|g| g.name), Some("Administrateur"));
        assert!(group(-1).is_none() && group(0).is_none() && group(4).is_none());
        assert!(group(1).unwrap().allows("ANYTHING"));
        let manager = group(3).unwrap();
        assert!(manager.allows("TP") && manager.allows("KICK"));
        assert!(!manager.allows("LEVEL") && !manager.allows("KAMAS") && !manager.allows("SETGROUPE"));
        assert!(!manager.allows("tp"), "a restricted group compares exactly");
        assert!(groups().iter().all(|g| !g.is_player));
    }

    #[test]
    fn help_lists_the_commands_of_the_group_or_the_ones_that_hold_the_text() {
        let all = help_lines(group(1).unwrap(), None);
        assert_eq!(all.len(), 1 + COMMANDS.len());
        assert!(all[0].contains("Fondateur"));
        assert!(all.iter().any(|l| l == "<u>TP + [mapId] [cellId]</u> - Go to a map and cell."));
        assert!(all.iter().any(|l| l.starts_with("<u>SAVE</u>")), "no arguments, no plus sign");
        let found = help_lines(group(3).unwrap(), Some("go"));
        assert_eq!(found.len(), 3, "the heading, GON and NGO");
        assert!(found[1].starts_with("<u>GON"));
        assert_eq!(help_lines(group(3).unwrap(), Some("LEVEL")).len(), 1);
        assert!(!help_lines(group(3).unwrap(), None).iter().any(|l| l.contains("LEVEL")));
    }

    #[test]
    fn a_dot_line_is_read_by_prefix_ignoring_case_and_longer_than_the_name() {
        assert_eq!(player_command("hello"), None);
        assert_eq!(player_command(""), None);
        assert_eq!(player_command(".help"), Some(PlayerCommand::Help));
        assert_eq!(player_command(".HeLp me"), Some(PlayerCommand::Help));
        assert_eq!(player_command(".infosxyz"), Some(PlayerCommand::Infos));
        assert_eq!(player_command(".he"), Some(PlayerCommand::Unknown));
        assert_eq!(player_command("."), Some(PlayerCommand::Unknown));
        assert_eq!(player_command(".staff"), Some(PlayerCommand::Staff));
        assert_eq!(player_command(".admin"), Some(PlayerCommand::Staff));
        assert_eq!(player_command(".de|blo"), Some(PlayerCommand::Deblo), "the bar is dropped first");
        assert_eq!(player_command(".astrub"), Some(PlayerCommand::Start));
        assert_eq!(player_command(".start"), Some(PlayerCommand::Start));
        assert_eq!(player_command(".savepos"), Some(PlayerCommand::SavePos));
        assert_eq!(player_command(".maître"), Some(PlayerCommand::Master));
        assert_eq!(player_command(".all hi"), Some(PlayerCommand::All));
        assert_eq!(player_command(".noall"), Some(PlayerCommand::NoAll));
        assert_eq!(player_command(".pass"), Some(PlayerCommand::Pass));
        assert_eq!(player_command(".interval 3"), Some(PlayerCommand::Interval));
        assert_eq!(player_command(".walkfast"), Some(PlayerCommand::WalkFast));
        assert_eq!(player_command(".vip"), Some(PlayerCommand::Vip));
        assert_eq!(player_command(".banque"), Some(PlayerCommand::Bank));
        assert_eq!(player_command(".transfert bank"), Some(PlayerCommand::Transfer));
        assert_eq!(player_command(".groupe"), Some(PlayerCommand::Group));
        assert_eq!(player_command(".event"), Some(PlayerCommand::Event));
        assert_eq!(player_command(".auction show"), Some(PlayerCommand::Auction));
        assert_eq!(player_command(".all"), Some(PlayerCommand::Unknown), "`all` needs a message after it");
        assert_eq!(player_command(".nothing"), Some(PlayerCommand::Unknown));
    }

    #[test]
    fn kamas_stay_between_zero_and_the_limit() {
        assert_eq!(kamas_after(10, 5), 15);
        assert_eq!(kamas_after(10, -50), 0);
        assert_eq!(kamas_after(999_999_999, 10), MAX_KAMAS);
        assert_eq!(kamas_after(0, i64::MIN), 0);
    }

    #[test]
    fn an_announcement_without_a_closing_tag_loses_its_angle_brackets() {
        assert_eq!(announcement_text("hello"), "hello");
        assert_eq!(announcement_text("<b>bold</b>"), "<b>bold</b>");
        assert_eq!(announcement_text("<b>open"), "bopen");
        assert_eq!(announcement_text("a <b"), "a b");
    }

    #[test]
    fn uptime_reads_as_days_hours_minutes_seconds() {
        assert_eq!(uptime_text(0), "0d 0h 0m 0s");
        assert_eq!(uptime_text(86_400 + 3_600 * 2 + 60 * 3 + 4), "1d 2h 3m 4s");
    }
}
