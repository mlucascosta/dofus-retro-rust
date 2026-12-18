//! Messages the client sends.
//!
//! The first three login lines have no prefix (version, account, encrypted password); that is why parsing takes the
//! phase of the conversation ([`ClientPhase`]). After that, every message has a prefix.

use crate::cipher::PREFIX;
use crate::error::ProtocolError;
use crate::ids::*;
use crate::path::MovePath;

/// Where the client is in the conversation, to parse the lines without prefix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientPhase {
    /// First line on the login: the version.
    AwaitingVersion,
    /// After the version: the account and then the encrypted password (`#1...`).
    AwaitingAccount,
    /// Everything else.
    Normal,
}

/// Movement action number inside `GA`.
pub const ACTION_MOVE: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClientMessage {
    /// Client version, without prefix (e.g. `1.39.8`).
    Version(String),
    /// Account name, without prefix.
    Account(String),
    /// Password already encrypted with the login key (`#1...`).
    Password(String),
    /// `Af`: asks for the login queue.
    RequestQueue,
    /// `Ax`: requests the servers where the account has characters.
    RequestServers,
    /// `AX<id>`: selects the game server.
    SelectServer(ServerId),
    /// `AT<ticket>`: hands the ticket to the game.
    SendTicket(Ticket),
    /// `AV`: requests the regional version.
    RequestRegionalVersion,
    /// `AL`: requests the character list.
    RequestCharacters,
    /// `AA<name>|<breed>|<gender>|<color1>|<color2>|<color3>`: creates a character (colors in decimal, -1 = none).
    CreateCharacter {
        name: String,
        breed: BreedId,
        gender: Gender,
        colors: [Color; 3],
    },
    /// `AS<id>`: selects the character.
    SelectCharacter(CharacterId),
    /// `AD<id>|<answer>`: deletes a character (the answer to the secret question, needed from level 20).
    DeleteCharacter {
        id: CharacterId,
        answer: String,
    },
    /// `AF<account>`: asks in which servers a friend's account has characters (login).
    FriendServers(String),
    /// `Ag<language>`: asks for the gifts of the account.
    Gifts(String),
    /// `AG<model>|<character>`: takes one gift of the account for the character.
    GiftAttribute {
        model: u32,
        character: CharacterId,
    },
    /// `Ai<...>`: the identity of the client; the game does not answer it.
    Identity(String),
    /// `Ak<index>`: the key index of the client; the game does not answer it.
    KeyIndex(String),
    /// `AR<id>`: brings a dead character back.
    Revive(CharacterId),
    /// `AP`: asks for a name for a new character.
    RandomName,
    /// `AEi1|<kept>|<eaten>`: puts the look of an object on another with a mimibiote.
    MimibioteAssociate {
        keep: u32,
        eat: u32,
    },
    /// `AEi0|<object>`: takes the look off the object.
    MimibioteDissociate(u32),
    /// `HS`: asks for a token to change character without typing the password again.
    SwitchCharacter,
    /// The nickname the login asked for (`AlEr`), sent as the whole line. Read back as [`ClientMessage::Unknown`].
    ChooseNickname(String),
    /// `GC<kind>`: creates the game (1 = normal game).
    CreateGame(u8),
    /// `GI`: requests the map content (who is there, objects...).
    RequestMapContent,
    /// `GA001<path>`: asks to walk.
    RequestMove(MovePath),
    /// `GKK<action>`: the action finished on the client (end of the walk animation).
    ActionFinished(u32),
    /// `GA500<cell>;<skill>`: asks to use a skill on the interactive object of the cell.
    UseSkill {
        cell: CellId,
        skill: u32,
    },
    /// `GA034<quest>`: the link of the open document asks to start the quest.
    DocumentQuest(u32),
    /// `dV`: closes the document being read.
    DocumentClose,
    /// `TV<0|1>|<cell>|<orientation>`: the scripted scene ended (1: it was played to the end), and where the character
    /// stands after it.
    TutorialDone {
        success: bool,
        cell: i32,
        orientation: u8,
    },
    /// `GKE<action>|<cell>`: the action was interrupted on the cell.
    ActionInterrupted {
        action: u32,
        cell: CellId,
    },
    /// `BM<channel>|<text>|`: speaks in the chat (`*` is the map channel).
    Speak {
        channel: char,
        text: String,
    },
    /// `BM<name>|<text>|`: private message to the character with this name (name of two letters or more; the other
    /// channels are read as `Speak`).
    Whisper {
        name: String,
        text: String,
    },
    /// `Gp<cell>`: picks the starting cell in the fight placement phase.
    Place(CellId),
    /// `GR1` / `GR0`: ready (or not) to start the fight.
    Ready(bool),
    /// `Gt`: passes the turn.
    PassTurn,
    /// `F`: the dead character asks to become a ghost (spec 41 §23).
    Release,
    /// `GA300<spell>;<cell>`: casts a spell on a cell.
    CastSpell {
        spell: u32,
        cell: CellId,
    },
    /// `GA303<cell>`: strikes a cell with the weapon (the bare fist without one).
    UseWeapon(CellId),
    /// `GA512`: opens the menu of the prisms of the side of the character.
    PrismMenu,
    /// `GA618<answer>` / `GA619`: the answer of one of the two at the wedding (1 yes, 0 no).
    WeddingAnswer(bool),
    /// `GA912<prism>`: attacks the prism on the map (the number of a prism is negative).
    PrismAttack(i32),
    /// `Gdi<challenge>`: asks the game to point out the target of a challenge of the fight.
    ChallengeTarget(u32),
    /// `Gf<cell>`: shows a cell to the team in the fight.
    FlagCell(CellId),
    /// `GA903;<id>`: asks to join the fight of the character with this id (placement phase only).
    JoinFight(i64),
    /// `GA903<fight>`: asks to watch the fight with this number from the map (it must have started).
    SpectateFight(u32),
    /// `GA909<actor>`: attacks the collector with this actor number on the map.
    AttackCollector(i64),
    /// `GA900<id>`: challenges the character with this id to a duel.
    AskDuel(i64),
    /// `GA901<id>`: accepts the duel the character with this id asked.
    AcceptDuel(i64),
    /// `GA902<id>`: refuses the duel asked of the character, or cancels the one it asked.
    CancelDuel(i64),
    /// `GA906<id>`: attacks the character with this id (alignment fight).
    Aggress(i64),
    /// `fD<id>`: asks who is in a fight of the map.
    FightDetails(i64),
    /// `fL`: asks for the fights of the map.
    FightList,
    /// `fN`: the chief of a fight blocks or lets in the joiners.
    FightBlockJoiners,
    /// `fP`: the chief of a fight lets in only the members of its party, or everyone.
    FightPartyOnly,
    /// `fH`: the chief of a fight asks for help, or stops asking.
    FightAskHelp,
    /// `fS`: the chief of a fight blocks or lets in the spectators.
    FightBlockSpectators,
    /// `GQ[<id>]`: leaves the fight (placement), or expels the teammate with this id.
    LeaveFight(Option<i64>),
    /// `DC<actor>`: starts talking to the NPC with this actor number on the map.
    DialogStart(i64),
    /// `DR<question>|<answer>`: picks an answer of the question on screen.
    DialogAnswer {
        question: u32,
        answer: u32,
    },
    /// `DV`: leaves the dialog.
    DialogEnd,
    /// `gI<what>`: asks for a part of the guild (`G` general, `M` members).
    GuildInfo(char),
    /// `gJR<name>`: invites the player with this character name to the guild.
    GuildInvite(String),
    /// `gJK<who invited>` / `gJE<who invited>`: accepts or refuses the invitation of that player.
    GuildAnswer {
        accept: bool,
        inviter: i64,
    },
    /// `gK<name>`: takes that member out of the guild; with the own name, leaves it.
    GuildKick(String),
    /// `gC<background>|<color>|<emblem>|<color>|<name>`: makes a guild (the four numbers are decimal).
    GuildCreate {
        emblem: [u32; 4],
        name: String,
    },
    /// `gV`: closes the guild creation panel.
    GuildPanelClose,
    /// `gP<member>|<rank>|<experience share>|<rights>`: changes the rank, the experience share and the rights of a member.
    GuildPromote {
        member: i64,
        rank: i32,
        share: i32,
        rights: i32,
    },
    /// `gB<what>`: spends a boost point on a characteristic (`p` prospecting, `x` wisdom, `o` pods, `k` collectors).
    GuildBoost(char),
    /// `gb<spell>`: spends boost points on a spell of the collector.
    GuildBoostSpell(u32),
    /// `gH`: puts a collector on the map of the character.
    GuildPlaceCollector,
    /// `gF<collector>`: takes the collector off its map.
    GuildRemoveCollector(i64),
    /// `hB`: buys the house the character stands at (spec 54).
    HouseBuy,
    /// `hS<price>`: sets the sale price of the own house (0: not for sale).
    HouseSell(i64),
    /// `hV`: closes the house panel.
    HouseClose,
    /// `hQ<character>`: the owner sends a character out of the house.
    HouseExpel(i64),
    /// `hG[<text>]`: the guild panel of the house (empty: asks for it; `+`, `-`, or the rights number).
    HouseGuild(String),
    /// `gh<house>`: goes to a guild house.
    GuildHouseTeleport(u32),
    /// `gf<map>`: goes to a paddock of the guild.
    GuildPaddockTeleport(u32),
    /// `JO<place>|<options>|<slots>`: sets the options of the job in this place (bits 1, 2 and 4) and its public slots.
    JobOptions {
        position: u32,
        options: u32,
        slots: u32,
    },
    /// `gTJ<collector>` (true) or `gTV<collector>` (false): offers to defend a collector in a fight, or withdraws.
    GuildCollectorDefence {
        join: bool,
        collector: i64,
    },
    /// `GA507<skill>`: a skill of the panel inside the house.
    HousePanel(u32),
    /// `KV`: closes the code window.
    CodeClose,
    /// `KK0|<code>`: the code typed to enter.
    CodeEnter(String),
    /// `KK1|<code>`: the new code of a house or a chest.
    CodeSet(String),
    /// `eU<emote>`: does an emote (the same one again undoes a held pose).
    UseEmote(u32),
    /// `eD<direction>`: turns the character (0 to 7).
    Turn(u8),
    /// `PI<name>`: invites the player with this character name to the group.
    PartyInvite(String),
    /// `PA` / `PR`: accepts or refuses the invitation (the one who invited cancels with `PR` too).
    PartyAccept,
    PartyRefuse,
    /// `PV` leaves the group; `PV<member>` takes a member out of it (only the leader).
    PartyLeave(Option<i64>),
    /// `PF+<member>` / `PF-<member>`: follows a member of the group, or stops following.
    PartyFollow {
        on: bool,
        who: i64,
    },
    /// `PG+<member>` / `PG-<member>`: makes the whole group follow a member, or stop.
    PartyFollowAll {
        on: bool,
        who: i64,
    },
    /// `PW`: asks where the members of the group are.
    PartyWhere,
    /// `FL` / `iL`: asks for the list of friends, or of enemies.
    FriendList {
        enemy: bool,
    },
    /// `FA%<name>` / `iA%<name>`: adds the player with this character name to the friends, or to the enemies.
    FriendAdd {
        enemy: bool,
        name: String,
    },
    /// `FA*<nickname>` / `iA*<nickname>`: adds the account with this nickname.
    FriendAddAccount {
        enemy: bool,
        nickname: String,
    },
    /// `FO+` / `FO-`: whether the player is told when a friend connects.
    FriendNotices(bool),
    /// `FD*<nickname>` / `iD*<nickname>`: takes the account with this nickname off the list.
    FriendRemove {
        enemy: bool,
        nickname: String,
    },
    /// `EA`: accepts the exchange someone asked for.
    ExchangeAccept,
    /// `EMO+<item>|<quantity>` / `EMO-<item>|<quantity>`: puts that many of an item in the trade, or takes them out.
    TradeItem {
        add: bool,
        item: u32,
        quantity: u32,
    },
    /// `EMG<kamas>`: sets the kamas offered in the trade.
    TradeKamas(i64),
    /// `EK`: says the trade is fine as it is (or takes that back).
    TradeReady,
    /// `QL`: asks for the quest list.
    QuestList,
    /// `BA<text>`: a line typed in the administrator console (the server answers only to characters allowed to).
    AdminCommand(String),
    /// `Cb`: asks the balance of the conquest (the share of the subareas the side of the character holds).
    ConquestBalance,
    /// `CB`: asks the bonus the alignment gives (experience, drops and gathering).
    ConquestBonus,
    /// `CWJ` / `CWV`: asks the world map of the conquest (`J` to join, `V` to see).
    ConquestWorld(char),
    /// `CIJ`: asks the state of the prism of the subarea the character stands in.
    PrismInfo,
    /// `CFJ`: joins the fight of the prism of the subarea.
    PrismJoin,
    /// `GP<kind>`: the wings of the alignment: `*` asks what turning them off costs, `+` turns them on, `-` off.
    Wings(char),
    /// `BD`: asks the date of the server.
    AskDate,
    /// `BW<name>`: who is this character (empty: myself)? The answer says the account nickname and, to a friend or to
    /// oneself, the area.
    WhoIs(String),
    /// `BY<kind>`: turns away (`A`) or invisible (`I`) on or off, one toggle per packet.
    SetState(char),
    /// `BS<n>`: shows smiley `n` over the character, to the map or the fight.
    Smiley(u32),
    /// `cC+<channel>` / `cC-<channel>`: subscribes to or leaves one chat channel.
    Channel {
        on: bool,
        channel: char,
    },
    /// `QS<quest>`: asks where the character is in a quest.
    QuestSteps(u32),
    /// `ER<kind>|<target>`: asks for an exchange (kind 0: the shop of the NPC with this actor number).
    ExchangeRequest {
        kind: u8,
        target: i64,
    },
    /// `EB<model>|<quantity>`: buys from the shop that is open.
    ShopBuy {
        model: u32,
        quantity: u32,
    },
    /// `ES<item>|<quantity>`: sells an item of the bag to the shop that is open.
    ShopSell {
        item: u32,
        quantity: u32,
    },
    /// `EV`: leaves the exchange.
    ExchangeLeave,
    /// `EHT<category>`: the models of a category that have a listing in the market that is open.
    MarketCategory(u32),
    /// `EHl<model>`: the lines of one model.
    MarketLines(u32),
    /// `EHP<model>`: the average price of one model.
    MarketAverage(u32),
    /// `EHS<category>|<model>`: searches one model in a category.
    MarketSearch {
        category: u32,
        model: u32,
    },
    /// `EHB<line>|<lot>|<price>`: buys the cheapest lot of a line (`lot` is 1, 2 or 3 for one, ten or a hundred).
    MarketBuy {
        line: u32,
        lot: u8,
        price: u64,
    },
    /// `EMO+<object>|<lot>|<price>`: puts a lot of an object of the bag up for sale.
    MarketPut {
        item: u32,
        lot: u8,
        price: u64,
    },
    /// `EMO+<object>|<quantity>|<price>` with a quantity above 255 (the market never has one): puts the object in the
    /// shop of the character's own stand.
    StoreAdd {
        item: u32,
        quantity: u32,
        price: u64,
    },
    /// `Eq`: asks what it costs to leave the character as a merchant on the map.
    MerchantTax,
    /// `EQ`: pays that tax; the character becomes a merchant and its connection closes.
    MerchantConfirm,
    /// `EW+` / `EW-`: opens or closes the character's public workshop (the book of artisans).
    PublicMode(bool),
    /// `EJF<job>`: asks the artisans of one job.
    BookSearch(u32),
    /// `OD<object>|<quantity>`: drops that many of the object on the ground.
    DropItem {
        id: u32,
        quantity: u32,
    },
    /// `Ox<object>|<position>`: takes an obvijevan off the object it is on.
    ObviDissociate {
        id: u32,
        position: i32,
    },
    /// `Of<object>|<position>|<victim>`: feeds an obvijevan with an object.
    ObviFeed {
        id: u32,
        position: i32,
        victim: u32,
    },
    /// `Os<object>|<position>|<skin>`: chooses the look (1 to 20) an obvijevan shows.
    ObviSkin {
        id: u32,
        position: i32,
        skin: u32,
    },
    /// `OrA<place>;<object>`: puts an object of the bag on a place of the shortcut bar.
    ShortcutAdd {
        place: u32,
        item: u32,
    },
    /// `OrM<place>;<other place>`: moves a shortcut.
    ShortcutMove {
        from: u32,
        to: u32,
    },
    /// `OrR<place>`: takes a shortcut off the bar.
    ShortcutRemove(u32),
    /// `WU<map>`: travels to a zaap of the list (spec 41, section 24).
    ZaapUse(u32),
    /// `WV`: closes the list of the zaaps (spec 41, section 24).
    ZaapLeave,
    /// `Wu<map>`: travels to a zaapi of the list (spec 41, section 24).
    ZaapiUse(u32),
    /// `Wv`: closes the list of the zaapi (spec 41, section 24).
    ZaapiLeave,
    /// `Wp<map>`: travels to the prism of that map from the menu of the prisms.
    PrismUse(u32),
    /// `Ww`: closes the menu of the prisms.
    PrismLeave,
    /// `AB<stat>`: spends capital on a base stat.
    BoostStat(crate::inventory::BaseStat),
    /// `SB<spell>`: spends spell points to raise a spell one level.
    BoostSpell(u32),
    /// `SM<spell>|<position>`: puts the spell on a place of the spell bar (-1 takes it off).
    MoveSpell {
        spell: u32,
        position: i32,
    },
    /// `Rr`: rides the mount, or gets off it.
    MountRide,
    /// `Rx<percent>`: the share of the experience that goes to the mount.
    MountShare(u32),
    /// `Rn<name>`: names the mount.
    MountRename(String),
    /// `Rd<mount>`: asks for the description of a mount.
    MountDescribe(u32),
    /// `Rf`: sets the mount free.
    MountRelease,
    /// `Rc`: castrates the mount.
    MountCastrate,
    /// `Rb`: buys the paddock of the map.
    MountBuyPark,
    /// `Rp<mount>`: asks for the description of a mount of the paddock (the same answer as `Rd`).
    MountDescribeInPark(u32),
    /// `Rs<price>`: puts the paddock of the map up for sale at the price (0 takes it off the sale).
    MountSellPark(u32),
    /// `Rv`: the panel of the sale of the paddock closes.
    MountClosePanel,
    /// `Ro<cell>`: takes the breeding object off a cell of the paddock.
    MountRemoveObject(i32),
    /// `Ef<action><number>`: moves a mount between the stable and the pen of the paddock (`p` to the pen, `g` back to the
    /// stable).
    PenMove {
        action: char,
        id: u32,
    },
    /// `Er<action><number>`: moves a mount between the certificate, the stable and the equipped place (`C`, `c`, `g`,
    /// `p`); the number is the item or the mount.
    StableMove {
        action: char,
        id: u32,
    },
    /// `OM<item>|<position>[|<quantity>]`: wears the item at the position, or takes it back to the bag (-1).
    MoveItem {
        id: u32,
        position: i32,
        quantity: Option<u32>,
    },
    /// `Od<item>|<quantity>`: destroys that many of the item.
    DestroyItem {
        id: u32,
        quantity: u32,
    },
    /// `OU<item>`: uses the item on the character itself.
    UseItem(u32),
    /// `OU<object>|<target>|<cell>`: uses an object on a cell (a breeding object put in a paddock); `target` is the character
    /// aimed at, -1 for none.
    UseItemAt {
        id: u32,
        target: i64,
        cell: i32,
    },
    /// `ping`.
    Ping,
    /// Any other line, kept whole.
    Unknown(String),
}

fn num<T: std::str::FromStr>(text: &str, field: &str, name: &str) -> Result<T, ProtocolError> {
    field.parse().map_err(|_| ProtocolError::malformed(text, format!("{name} is not a number: {field:?}")))
}

impl ClientMessage {
    /// The character messages (`17-personagem.md`); none when the line is not one of them or is malformed.
    fn read_character(t: &str) -> Option<Self> {
        use ClientMessage as M;
        let two = |r: &str| {
            let (a, b) = r.split_once('|')?;
            Some((a.parse().ok()?, b.to_owned()))
        };
        if let Some(r) = t.strip_prefix("gI") {
            let mut c = r.chars();
            match (c.next(), c.next()) {
                (Some(what), None) => Some(M::GuildInfo(what)),
                _ => None,
            }
        } else if let Some(r) = t.strip_prefix("gJR") {
            Some(M::GuildInvite(r.to_owned()))
        } else if let Some(r) = t.strip_prefix("gJK").or_else(|| t.strip_prefix("gJE")) {
            Some(M::GuildAnswer { accept: t.starts_with("gJK"), inviter: r.parse().ok()? })
        } else if let Some(r) = t.strip_prefix("gK") {
            Some(M::GuildKick(r.to_owned()))
        } else if let Some(r) = t.strip_prefix("gC") {
            let mut c = r.splitn(5, '|');
            let mut emblem = [0u32; 4];
            for slot in &mut emblem {
                *slot = c.next()?.parse().ok()?;
            }
            Some(M::GuildCreate { emblem, name: c.next()?.to_owned() })
        } else if t == "gV" {
            Some(M::GuildPanelClose)
        } else if let Some(r) = t.strip_prefix("gP") {
            let n: Vec<&str> = r.split('|').collect();
            let [member, rank, share, rights] = n[..] else { return None };
            Some(M::GuildPromote {
                member: member.parse().ok()?,
                rank: rank.parse().ok()?,
                share: share.parse().ok()?,
                rights: rights.parse().ok()?,
            })
        } else if let Some(r) = t.strip_prefix("gB") {
            let mut c = r.chars();
            match (c.next(), c.next()) {
                (Some(what), None) => Some(M::GuildBoost(what)),
                _ => None,
            }
        } else if let Some(r) = t.strip_prefix("gb") {
            Some(M::GuildBoostSpell(r.parse().ok()?))
        } else if t == "gH" {
            Some(M::GuildPlaceCollector)
        } else if let Some(r) = t.strip_prefix("gF") {
            Some(M::GuildRemoveCollector(r.parse().ok()?))
        } else if t == "hB" {
            Some(M::HouseBuy)
        } else if t == "hV" {
            Some(M::HouseClose)
        } else if let Some(r) = t.strip_prefix("hS") {
            Some(M::HouseSell(r.parse().ok()?))
        } else if let Some(r) = t.strip_prefix("hQ") {
            Some(M::HouseExpel(r.parse().ok()?))
        } else if let Some(r) = t.strip_prefix("hG") {
            Some(M::HouseGuild(r.to_owned()))
        } else if let Some(r) = t.strip_prefix("gh") {
            Some(M::GuildHouseTeleport(r.parse().ok()?))
        } else if let Some(r) = t.strip_prefix("gf") {
            Some(M::GuildPaddockTeleport(r.parse().ok()?))
        } else if let Some(r) = t.strip_prefix("JO") {
            let mut f = r.split('|');
            Some(M::JobOptions {
                position: f.next()?.parse().ok()?,
                options: f.next()?.parse().ok()?,
                slots: f.next()?.parse().ok()?,
            })
        } else if let Some(r) = t.strip_prefix("gTJ") {
            Some(M::GuildCollectorDefence { join: true, collector: r.parse().ok()? })
        } else if let Some(r) = t.strip_prefix("gTV") {
            Some(M::GuildCollectorDefence { join: false, collector: r.parse().ok()? })
        } else if let Some(r) = t.strip_prefix("GA507") {
            Some(M::HousePanel(r.parse().ok()?))
        } else if t == "KV" {
            Some(M::CodeClose)
        } else if let Some(r) = t.strip_prefix("KK0|") {
            Some(M::CodeEnter(r.to_owned()))
        } else if let Some(r) = t.strip_prefix("KK1|") {
            Some(M::CodeSet(r.to_owned()))
        } else if let Some(r) = t.strip_prefix("eU") {
            Some(M::UseEmote(r.parse().ok()?))
        } else if let Some(r) = t.strip_prefix("eD") {
            Some(M::Turn(r.parse().ok().filter(|d| *d < 8)?))
        } else if t == "PA" {
            Some(M::PartyAccept)
        } else if t == "PR" {
            Some(M::PartyRefuse)
        } else if let Some(r) = t.strip_prefix("PV") {
            Some(M::PartyLeave(if r.is_empty() { None } else { Some(r.parse().ok()?) }))
        } else if let Some(r) = t.strip_prefix("PF").or_else(|| t.strip_prefix("PG")) {
            let on = match r.chars().next()? {
                '+' => true,
                '-' => false,
                _ => return None,
            };
            let who = r[1..].parse().ok()?;
            Some(if t.starts_with("PF") { M::PartyFollow { on, who } } else { M::PartyFollowAll { on, who } })
        } else if t == "PW" {
            Some(M::PartyWhere)
        } else if let Some(r) = t.strip_prefix("PI") {
            Some(M::PartyInvite(r.to_owned()))
        } else if t == "FL" || t == "iL" {
            Some(M::FriendList { enemy: t == "iL" })
        } else if let Some(r) = t.strip_prefix("FA%").or_else(|| t.strip_prefix("iA%")) {
            Some(M::FriendAdd { enemy: t.starts_with('i'), name: r.to_owned() })
        } else if let Some(r) = t.strip_prefix("FA*").or_else(|| t.strip_prefix("iA*")) {
            Some(M::FriendAddAccount { enemy: t.starts_with('i'), nickname: r.to_owned() })
        } else if t == "FO+" || t == "FO-" {
            Some(M::FriendNotices(t == "FO+"))
        } else if let Some(r) = t.strip_prefix("FD*").or_else(|| t.strip_prefix("iD*")) {
            Some(M::FriendRemove { enemy: t.starts_with('i'), nickname: r.to_owned() })
        } else if t == "EA" {
            Some(M::ExchangeAccept)
        } else if t == "Eq" {
            Some(M::MerchantTax)
        } else if t == "EQ" {
            Some(M::MerchantConfirm)
        } else if t == "EW+" || t == "EW-" {
            Some(M::PublicMode(t == "EW+"))
        } else if let Some(r) = t.strip_prefix("EJF") {
            Some(M::BookSearch(r.parse().ok()?))
        } else if t == "EK" {
            Some(M::TradeReady)
        } else if let Some(r) = t.strip_prefix("EMG") {
            Some(M::TradeKamas(r.parse().ok()?))
        } else if let Some(r) = t.strip_prefix("EMO+").filter(|r| r.matches('|').count() == 2) {
            let mut c = r.split('|');
            let item = c.next()?.parse().ok()?;
            let quantity: u32 = c.next()?.parse().ok()?;
            let price = c.next()?.parse().ok()?;
            Some(match u8::try_from(quantity) {
                Ok(lot) => M::MarketPut { item, lot, price },
                Err(_) => M::StoreAdd { item, quantity, price },
            })
        } else if let Some(r) = t.strip_prefix("EHT") {
            Some(M::MarketCategory(r.parse().ok()?))
        } else if let Some(r) = t.strip_prefix("EHl") {
            Some(M::MarketLines(r.parse().ok()?))
        } else if let Some(r) = t.strip_prefix("EHP") {
            Some(M::MarketAverage(r.parse().ok()?))
        } else if let Some(r) = t.strip_prefix("EHS") {
            let (category, model) = r.split_once('|')?;
            Some(M::MarketSearch { category: category.parse().ok()?, model: model.parse().ok()? })
        } else if let Some(r) = t.strip_prefix("EHB") {
            let mut c = r.split('|');
            Some(M::MarketBuy {
                line: c.next()?.parse().ok()?,
                lot: c.next()?.parse().ok()?,
                price: c.next()?.parse().ok()?,
            })
        } else if let Some(r) = t.strip_prefix("EMO") {
            let add = match r.chars().next()? {
                '+' => true,
                '-' => false,
                _ => return None,
            };
            let (item, q) = two(&r[1..])?;
            Some(M::TradeItem { add, item, quantity: q.parse().ok()? })
        } else if t == "QL" {
            Some(M::QuestList)
        } else if let Some(r) = t.strip_prefix("BA") {
            Some(M::AdminCommand(r.to_owned()))
        } else if t == "Cb" {
            Some(M::ConquestBalance)
        } else if t == "CB" {
            Some(M::ConquestBonus)
        } else if let Some(r) = t.strip_prefix("CW").filter(|r| r.chars().count() == 1) {
            Some(M::ConquestWorld(r.chars().next()?))
        } else if t == "CIJ" {
            Some(M::PrismInfo)
        } else if t == "CFJ" {
            Some(M::PrismJoin)
        } else if let Some(r) = t.strip_prefix("GP").filter(|r| r.chars().count() == 1) {
            Some(M::Wings(r.chars().next()?))
        } else if t == "BD" {
            Some(M::AskDate)
        } else if let Some(r) = t.strip_prefix("BW") {
            Some(M::WhoIs(r.to_owned()))
        } else if let Some(r) = t.strip_prefix("BY") {
            Some(M::SetState(r.chars().next()?))
        } else if let Some(r) = t.strip_prefix("BS") {
            Some(M::Smiley(r.parse().ok()?))
        } else if let Some(r) = t.strip_prefix("cC").filter(|r| r.chars().count() == 2) {
            let on = match r.chars().next()? {
                '+' => true,
                '-' => false,
                _ => return None,
            };
            Some(M::Channel { on, channel: r.chars().nth(1)? })
        } else if let Some(r) = t.strip_prefix("QS") {
            Some(M::QuestSteps(r.parse().ok()?))
        } else if let Some(r) = t.strip_prefix("ER") {
            let (kind, target) = r.split_once('|').unwrap_or((r, ""));
            let target = if target.is_empty() && matches!(kind, "6" | "10" | "11") { "0" } else { target };
            Some(M::ExchangeRequest { kind: kind.parse().ok()?, target: target.parse().ok()? })
        } else if let Some(r) = t.strip_prefix("EB") {
            let (model, q) = two(r)?;
            Some(M::ShopBuy { model, quantity: q.parse().ok()? })
        } else if let Some(r) = t.strip_prefix("ES") {
            let (item, q) = two(r)?;
            Some(M::ShopSell { item, quantity: q.parse().ok()? })
        } else if t == "EV" {
            Some(M::ExchangeLeave)
        } else if t == "Wv" {
            Some(M::ZaapiLeave)
        } else if t == "Ww" {
            Some(M::PrismLeave)
        } else if let Some(r) = t.strip_prefix("Wp") {
            Some(M::PrismUse(r.parse().ok()?))
        } else if let Some(r) = t.strip_prefix("Wu") {
            Some(M::ZaapiUse(r.parse().ok()?))
        } else if t == "WV" {
            Some(M::ZaapLeave)
        } else if let Some(r) = t.strip_prefix("WU") {
            Some(M::ZaapUse(r.parse().ok()?))
        } else if let Some(r) = t.strip_prefix("DC") {
            Some(M::DialogStart(r.parse().ok()?))
        } else if let Some(r) = t.strip_prefix("DR") {
            let (question, a) = two(r)?;
            Some(M::DialogAnswer { question, answer: a.parse().ok()? })
        } else if t == "DV" {
            Some(M::DialogEnd)
        } else if let Some(r) = t.strip_prefix("AB") {
            Some(M::BoostStat(crate::inventory::BaseStat::from_number(r.parse().ok()?)?))
        } else if let Some(r) = t.strip_prefix("SB") {
            Some(M::BoostSpell(r.parse().ok()?))
        } else if let Some(r) = t.strip_prefix("SM") {
            let (spell, p) = two(r)?;
            Some(M::MoveSpell { spell, position: p.parse().ok()? })
        } else if let Some(r) = t.strip_prefix("OM") {
            let (id, rest) = two(r)?;
            match rest.split_once('|') {
                Some((p, q)) => Some(M::MoveItem { id, position: p.parse().ok()?, quantity: Some(q.parse().ok()?) }),
                None => Some(M::MoveItem { id, position: rest.parse().ok()?, quantity: None }),
            }
        } else if t == "Rr" {
            Some(M::MountRide)
        } else if t == "Rf" {
            Some(M::MountRelease)
        } else if t == "Rc" {
            Some(M::MountCastrate)
        } else if t == "Rb" {
            Some(M::MountBuyPark)
        } else if t == "Rv" {
            Some(M::MountClosePanel)
        } else if let Some(r) = t.strip_prefix("Rp") {
            Some(M::MountDescribeInPark(r.split('|').next()?.parse().ok()?))
        } else if let Some(r) = t.strip_prefix("Rs") {
            Some(M::MountSellPark(r.parse().ok()?))
        } else if let Some(r) = t.strip_prefix("Ro") {
            Some(M::MountRemoveObject(r.parse().ok()?))
        } else if let Some(r) = t.strip_prefix("Ef") {
            let action = r.chars().next().filter(|c| matches!(c, 'g' | 'p'))?;
            Some(M::PenMove { action, id: r[1..].parse().ok()? })
        } else if let Some(r) = t.strip_prefix("Er") {
            let action = r.chars().next().filter(|c| matches!(c, 'C' | 'c' | 'g' | 'p'))?;
            Some(M::StableMove { action, id: r[1..].parse().ok()? })
        } else if let Some(r) = t.strip_prefix("Rx") {
            Some(M::MountShare(r.parse().ok()?))
        } else if let Some(r) = t.strip_prefix("Rn") {
            Some(M::MountRename(r.to_owned()))
        } else if let Some(r) = t.strip_prefix("Rd") {
            Some(M::MountDescribe(r.parse().ok()?))
        } else if let Some(r) = t.strip_prefix("Od") {
            let (id, q) = two(r)?;
            Some(M::DestroyItem { id, quantity: q.parse().ok()? })
        } else if let Some(r) = t.strip_prefix("OU") {
            let mut parts = r.split('|');
            let id = parts.next()?.parse().ok()?;
            match (parts.next(), parts.next()) {
                (Some(target), Some(cell)) => {
                    Some(M::UseItemAt { id, target: target.parse().unwrap_or(-1), cell: cell.parse().ok()? })
                }
                (None, _) => Some(M::UseItem(id)),
                _ => None,
            }
        } else if let Some(r) = t.strip_prefix("OD") {
            let (id, q) = two(r)?;
            Some(M::DropItem { id, quantity: q.parse().ok()? })
        } else if let Some(r) = t.strip_prefix("Ox") {
            let (id, p) = two(r)?;
            Some(M::ObviDissociate { id, position: p.parse().ok()? })
        } else if let Some(r) = t.strip_prefix("Of") {
            let (id, rest) = two(r)?;
            let (p, v) = rest.split_once('|')?;
            Some(M::ObviFeed { id, position: p.parse().ok()?, victim: v.parse().ok()? })
        } else if let Some(r) = t.strip_prefix("Os") {
            let (id, rest) = two(r)?;
            let (p, v) = rest.split_once('|')?;
            Some(M::ObviSkin { id, position: p.parse().ok()?, skin: v.parse().ok()? })
        } else if let Some(r) = t.strip_prefix("OrA") {
            let (place, item) = r.split_once(';')?;
            Some(M::ShortcutAdd { place: place.parse().ok()?, item: item.parse().ok()? })
        } else if let Some(r) = t.strip_prefix("OrM") {
            let (from, to) = r.split_once(';')?;
            Some(M::ShortcutMove { from: from.parse().ok()?, to: to.parse().ok()? })
        } else if let Some(r) = t.strip_prefix("OrR") {
            Some(M::ShortcutRemove(r.parse().ok()?))
        } else {
            None
        }
    }

    pub fn read(t: &str, phase: ClientPhase) -> Result<Self, ProtocolError> {
        use ClientMessage as M;
        match phase {
            ClientPhase::AwaitingVersion => return Ok(M::Version(t.to_owned())),
            ClientPhase::AwaitingAccount => {
                return Ok(if t.starts_with(PREFIX) { M::Password(t.to_owned()) } else { M::Account(t.to_owned()) });
            }
            ClientPhase::Normal => {}
        }
        let m = if t == "Af" {
            M::RequestQueue
        } else if t == "Ax" {
            M::RequestServers
        } else if let Some(r) = t.strip_prefix("AX") {
            M::SelectServer(num(t, r, "server")?)
        } else if let Some(r) = t.strip_prefix("AT") {
            M::SendTicket(Ticket(r.to_owned()))
        } else if t == "AV" {
            M::RequestRegionalVersion
        } else if t == "AL" {
            M::RequestCharacters
        } else if let Some(r) = t.strip_prefix("AF") {
            M::FriendServers(r.to_owned())
        } else if let Some(r) = t.strip_prefix("Ag") {
            M::Gifts(r.to_owned())
        } else if let Some(r) = t.strip_prefix("AG") {
            let (model, character) =
                r.split_once('|').ok_or_else(|| ProtocolError::malformed(t, "AG without character"))?;
            M::GiftAttribute { model: num(t, model, "model")?, character: CharacterId(num(t, character, "character")?) }
        } else if let Some(r) = t.strip_prefix("Ai") {
            M::Identity(r.to_owned())
        } else if let Some(r) = t.strip_prefix("Ak") {
            M::KeyIndex(r.to_owned())
        } else if let Some(r) = t.strip_prefix("AR") {
            M::Revive(CharacterId(num(t, r, "character")?))
        } else if t == "AP" {
            M::RandomName
        } else if let Some(r) = t.strip_prefix("AEi1|") {
            let (keep, eat) =
                r.split_once('|').ok_or_else(|| ProtocolError::malformed(t, "AEi1 without second object"))?;
            M::MimibioteAssociate { keep: num(t, keep, "object")?, eat: num(t, eat, "object")? }
        } else if let Some(r) = t.strip_prefix("AEi0|") {
            M::MimibioteDissociate(num(t, r, "object")?)
        } else if t == "HS" {
            M::SwitchCharacter
        } else if let Some(r) = t.strip_prefix("AA") {
            let c: Vec<&str> = r.split('|').collect();
            if c.len() != 6 {
                return Err(ProtocolError::malformed(t, "AA needs 6 fields"));
            }
            let color = |s: &str| Color::from_decimal(s).ok_or_else(|| ProtocolError::malformed(t, "invalid color"));
            let gender: u8 = num(t, c[2], "gender")?;
            M::CreateCharacter {
                name: c[0].to_owned(),
                breed: num(t, c[1], "breed")?,
                gender: Gender::from_number(gender)
                    .ok_or_else(|| ProtocolError::malformed(t, "gender outside 0 and 1"))?,
                colors: [color(c[3])?, color(c[4])?, color(c[5])?],
            }
        } else if let Some(r) = t.strip_prefix("AD") {
            let (id, answer) = r.split_once('|').unwrap_or((r, ""));
            M::DeleteCharacter { id: CharacterId(num(t, id, "character")?), answer: answer.to_owned() }
        } else if let Some(r) = t.strip_prefix("AS") {
            M::SelectCharacter(num(t, r, "character")?)
        } else if let Some(r) = t.strip_prefix("GC") {
            M::CreateGame(num(t, r, "kind")?)
        } else if t == "GI" {
            M::RequestMapContent
        } else if let Some(r) = t.strip_prefix("GA001") {
            M::RequestMove(MovePath::read(r)?)
        } else if let Some(r) = t.strip_prefix("GKK") {
            M::ActionFinished(num(t, r, "action")?)
        } else if let Some(r) = t.strip_prefix("GKE") {
            let (a, c) = r.split_once('|').ok_or_else(|| ProtocolError::malformed(t, "GKE without cell"))?;
            M::ActionInterrupted { action: num(t, a, "action")?, cell: num(t, c, "cell")? }
        } else if let Some((name, rest)) = t
            .strip_prefix("BM")
            .and_then(|r| r.split_once('|'))
            .filter(|(n, _)| n.chars().count() >= 2 && !n.starts_with('*'))
        {
            M::Whisper { name: name.to_owned(), text: rest.strip_suffix('|').unwrap_or(rest).to_owned() }
        } else if let Some(r) = t.strip_prefix("BM") {
            let mut cs = r.chars();
            let channel = cs.next().ok_or_else(|| ProtocolError::malformed(t, "BM without channel"))?;
            let rest = cs.as_str().strip_prefix('|').ok_or_else(|| ProtocolError::malformed(t, "BM without |"))?;
            M::Speak { channel, text: rest.strip_suffix('|').unwrap_or(rest).to_owned() }
        } else if let Some(r) = t.strip_prefix("Gp") {
            M::Place(num(t, r, "cell")?)
        } else if t == "GR1" || t == "GR0" {
            M::Ready(t == "GR1")
        } else if let Some(m) = Self::read_character(t) {
            m
        } else if t == "Gt" {
            M::PassTurn
        } else if t == "F" || t == "GF" {
            M::Release
        } else if let Some(r) = t.strip_prefix("GA034") {
            M::DocumentQuest(num(t, r, "quest")?)
        } else if let Some(r) = t.strip_prefix("TV") {
            let parts: Vec<&str> = r.split('|').collect();
            let [success, cell, orientation] = parts[..] else {
                return Err(ProtocolError::malformed(t, "TV needs a result, a cell and an orientation"));
            };
            M::TutorialDone {
                success: success == "1",
                cell: num(t, cell, "cell")?,
                orientation: num(t, orientation, "orientation")?,
            }
        } else if t == "dV" {
            M::DocumentClose
        } else if let Some(r) = t.strip_prefix("GA500") {
            let (c, k) = r.split_once(';').ok_or_else(|| ProtocolError::malformed(t, "GA500 without skill"))?;
            M::UseSkill { cell: num(t, c, "cell")?, skill: num(t, k, "skill")? }
        } else if let Some(r) = t.strip_prefix("GA300") {
            let (f, c) = r.split_once(';').ok_or_else(|| ProtocolError::malformed(t, "GA300 without cell"))?;
            M::CastSpell { spell: num(t, f, "spell")?, cell: num(t, c, "cell")? }
        } else if let Some(r) = t.strip_prefix("GA303") {
            M::UseWeapon(num(t, r, "cell")?)
        } else if let Some(r) = t.strip_prefix("GA903;") {
            M::JoinFight(num(t, r, "fighter")?)
        } else if let Some(r) = t.strip_prefix("GA903") {
            // the client names the fight too: `GA903<fight>;<fighter>` joins, `GA903<fight>` watches
            match r.split_once(';') {
                Some((_, fighter)) => M::JoinFight(num(t, fighter, "fighter")?),
                None => M::SpectateFight(num(t, r, "fight")?),
            }
        } else if t == "GA512" {
            M::PrismMenu
        } else if let Some(r) = t.strip_prefix("GA618") {
            M::WeddingAnswer(r.trim() != "0")
        } else if t.starts_with("GA619") {
            M::WeddingAnswer(false)
        } else if let Some(r) = t.strip_prefix("GA912") {
            M::PrismAttack(num(t, r, "prism")?)
        } else if let Some(r) = t.strip_prefix("Gdi") {
            M::ChallengeTarget(num(t, r, "challenge")?)
        } else if let Some(r) = t.strip_prefix("Gf") {
            M::FlagCell(num(t, r, "cell")?)
        } else if let Some(r) = t.strip_prefix("GA909") {
            M::AttackCollector(num(t, r, "collector")?)
        } else if let Some(r) = t.strip_prefix("GA900") {
            M::AskDuel(num(t, r, "character")?)
        } else if let Some(r) = t.strip_prefix("GA901") {
            M::AcceptDuel(num(t, r, "character")?)
        } else if let Some(r) = t.strip_prefix("GA902") {
            M::CancelDuel(num(t, r, "character")?)
        } else if let Some(r) = t.strip_prefix("GA906") {
            M::Aggress(num(t, r, "character")?)
        } else if let Some(r) = t.strip_prefix("fD") {
            M::FightDetails(num(t, r, "fight")?)
        } else if t == "fL" {
            M::FightList
        } else if t == "fN" {
            M::FightBlockJoiners
        } else if t == "fP" {
            M::FightPartyOnly
        } else if t == "fH" {
            M::FightAskHelp
        } else if t == "fS" {
            M::FightBlockSpectators
        } else if let Some(r) = t.strip_prefix("GQ") {
            M::LeaveFight(if r.is_empty() { None } else { Some(num(t, r, "teammate")?) })
        } else if t == "ping" {
            M::Ping
        } else {
            M::Unknown(t.to_owned())
        };
        Ok(m)
    }

    /// The message line (without the `\n` and the zero byte; see [`crate::frame::client_frame`]).
    pub fn write(&self) -> String {
        use ClientMessage as M;
        match self {
            M::Version(v) => v.clone(),
            M::Account(c) => c.clone(),
            M::Password(s) => s.clone(),
            M::RequestQueue => "Af".to_owned(),
            M::RequestServers => "Ax".to_owned(),
            M::SelectServer(s) => format!("AX{s}"),
            M::SendTicket(b) => format!("AT{}", b.0),
            M::RequestRegionalVersion => "AV".to_owned(),
            M::FriendServers(a) => format!("AF{a}"),
            M::Gifts(l) => format!("Ag{l}"),
            M::GiftAttribute { model, character } => format!("AG{model}|{character}"),
            M::Identity(r) => format!("Ai{r}"),
            M::KeyIndex(r) => format!("Ak{r}"),
            M::Revive(c) => format!("AR{c}"),
            M::RandomName => "AP".to_owned(),
            M::MimibioteAssociate { keep, eat } => format!("AEi1|{keep}|{eat}"),
            M::MimibioteDissociate(o) => format!("AEi0|{o}"),
            M::SwitchCharacter => "HS".to_owned(),
            M::RequestCharacters => "AL".to_owned(),
            M::CreateCharacter { name, breed, gender, colors } => format!(
                "AA{name}|{breed}|{}|{}|{}|{}",
                gender.number(),
                colors[0].decimal(),
                colors[1].decimal(),
                colors[2].decimal()
            ),
            M::SelectCharacter(id) => format!("AS{id}"),
            M::DeleteCharacter { id, answer } => format!("AD{id}|{answer}"),
            M::ChooseNickname(n) => n.clone(),
            M::CreateGame(t) => format!("GC{t}"),
            M::RequestMapContent => "GI".to_owned(),
            M::RequestMove(c) => format!("GA001{c}"),
            M::ActionFinished(a) => format!("GKK{a}"),
            M::UseSkill { cell, skill } => format!("GA500{cell};{skill}"),
            M::DocumentQuest(quest) => format!("GA034{quest}"),
            M::DocumentClose => "dV".to_owned(),
            M::TutorialDone { success, cell, orientation } => format!("TV{}|{cell}|{orientation}", u8::from(*success)),
            M::ActionInterrupted { action, cell } => format!("GKE{action}|{cell}"),
            M::PrismMenu => "GA512".to_owned(),
            M::WeddingAnswer(true) => "GA6181".to_owned(),
            M::WeddingAnswer(false) => "GA619".to_owned(),
            M::PrismAttack(prism) => format!("GA912{prism}"),
            M::ChallengeTarget(challenge) => format!("Gdi{challenge}"),
            M::FlagCell(cell) => format!("Gf{cell}"),
            M::Speak { channel, text } => format!("BM{channel}|{text}|"),
            M::Whisper { name, text } => format!("BM{name}|{text}|"),
            M::Place(c) => format!("Gp{c}"),
            M::Ready(p) => format!("GR{}", u8::from(*p)),
            M::PassTurn => "Gt".to_owned(),
            M::Release => "F".to_owned(),
            M::GuildInfo(what) => format!("gI{what}"),
            M::GuildInvite(name) => format!("gJR{name}"),
            M::GuildAnswer { accept, inviter } => format!("gJ{}{inviter}", if *accept { 'K' } else { 'E' }),
            M::GuildKick(name) => format!("gK{name}"),
            M::GuildCreate { emblem: [a, b, c, d], name } => format!("gC{a}|{b}|{c}|{d}|{name}"),
            M::GuildPanelClose => "gV".to_owned(),
            M::GuildPromote { member, rank, share, rights } => format!("gP{member}|{rank}|{share}|{rights}"),
            M::GuildBoost(what) => format!("gB{what}"),
            M::GuildBoostSpell(spell) => format!("gb{spell}"),
            M::GuildPlaceCollector => "gH".to_owned(),
            M::GuildRemoveCollector(id) => format!("gF{id}"),
            M::HouseBuy => "hB".to_owned(),
            M::HouseSell(price) => format!("hS{price}"),
            M::HouseClose => "hV".to_owned(),
            M::HouseExpel(id) => format!("hQ{id}"),
            M::HouseGuild(text) => format!("hG{text}"),
            M::GuildHouseTeleport(id) => format!("gh{id}"),
            M::GuildPaddockTeleport(map) => format!("gf{map}"),
            M::JobOptions { position, options, slots } => format!("JO{position}|{options}|{slots}"),
            M::GuildCollectorDefence { join, collector } => format!("gT{}{collector}", if *join { 'J' } else { 'V' }),
            M::HousePanel(skill) => format!("GA507{skill}"),
            M::CodeClose => "KV".to_owned(),
            M::CodeEnter(code) => format!("KK0|{code}"),
            M::CodeSet(code) => format!("KK1|{code}"),
            M::UseEmote(e) => format!("eU{e}"),
            M::Turn(d) => format!("eD{d}"),
            M::PartyInvite(name) => format!("PI{name}"),
            M::PartyAccept => "PA".to_owned(),
            M::PartyRefuse => "PR".to_owned(),
            M::PartyLeave(None) => "PV".to_owned(),
            M::PartyLeave(Some(id)) => format!("PV{id}"),
            M::PartyFollow { on, who } => format!("PF{}{who}", if *on { '+' } else { '-' }),
            M::PartyFollowAll { on, who } => format!("PG{}{who}", if *on { '+' } else { '-' }),
            M::PartyWhere => "PW".to_owned(),
            M::FriendList { enemy } => (if *enemy { "iL" } else { "FL" }).to_owned(),
            M::FriendAdd { enemy, name } => format!("{}A%{name}", if *enemy { 'i' } else { 'F' }),
            M::FriendAddAccount { enemy, nickname } => format!("{}A*{nickname}", if *enemy { 'i' } else { 'F' }),
            M::FriendNotices(on) => format!("FO{}", if *on { '+' } else { '-' }),
            M::FriendRemove { enemy, nickname } => format!("{}D*{nickname}", if *enemy { 'i' } else { 'F' }),
            M::ExchangeAccept => "EA".to_owned(),
            M::TradeReady => "EK".to_owned(),
            M::TradeKamas(k) => format!("EMG{k}"),
            M::TradeItem { add, item, quantity } => format!("EMO{}{item}|{quantity}", if *add { '+' } else { '-' }),
            M::QuestList => "QL".to_owned(),
            M::AdminCommand(t) => format!("BA{t}"),
            M::ConquestBalance => "Cb".to_owned(),
            M::ConquestBonus => "CB".to_owned(),
            M::ConquestWorld(kind) => format!("CW{kind}"),
            M::PrismInfo => "CIJ".to_owned(),
            M::PrismJoin => "CFJ".to_owned(),
            M::Wings(kind) => format!("GP{kind}"),
            M::AskDate => "BD".to_owned(),
            M::WhoIs(name) => format!("BW{name}"),
            M::SetState(kind) => format!("BY{kind}"),
            M::Smiley(n) => format!("BS{n}"),
            M::Channel { on, channel } => format!("cC{}{channel}", if *on { '+' } else { '-' }),
            M::QuestSteps(q) => format!("QS{q}"),
            M::ExchangeRequest { kind, target } => format!("ER{kind}|{target}"),
            M::ShopBuy { model, quantity } => format!("EB{model}|{quantity}"),
            M::ShopSell { item, quantity } => format!("ES{item}|{quantity}"),
            M::ExchangeLeave => "EV".to_owned(),
            M::MarketCategory(c) => format!("EHT{c}"),
            M::MarketLines(m) => format!("EHl{m}"),
            M::MarketAverage(m) => format!("EHP{m}"),
            M::MarketSearch { category, model } => format!("EHS{category}|{model}"),
            M::MarketBuy { line, lot, price } => format!("EHB{line}|{lot}|{price}"),
            M::MarketPut { item, lot, price } => format!("EMO+{item}|{lot}|{price}"),
            M::StoreAdd { item, quantity, price } => format!("EMO+{item}|{quantity}|{price}"),
            M::MerchantTax => "Eq".to_owned(),
            M::MerchantConfirm => "EQ".to_owned(),
            M::PublicMode(on) => format!("EW{}", if *on { '+' } else { '-' }),
            M::BookSearch(job) => format!("EJF{job}"),
            M::DropItem { id, quantity } => format!("OD{id}|{quantity}"),
            M::ObviDissociate { id, position } => format!("Ox{id}|{position}"),
            M::ObviFeed { id, position, victim } => format!("Of{id}|{position}|{victim}"),
            M::ObviSkin { id, position, skin } => format!("Os{id}|{position}|{skin}"),
            M::ShortcutAdd { place, item } => format!("OrA{place};{item}"),
            M::ShortcutMove { from, to } => format!("OrM{from};{to}"),
            M::ShortcutRemove(place) => format!("OrR{place}"),
            M::ZaapUse(map) => format!("WU{map}"),
            M::ZaapLeave => "WV".to_owned(),
            M::ZaapiUse(map) => format!("Wu{map}"),
            M::ZaapiLeave => "Wv".to_owned(),
            M::PrismLeave => "Ww".to_owned(),
            M::PrismUse(map) => format!("Wp{map}"),
            M::DialogStart(id) => format!("DC{id}"),
            M::DialogAnswer { question, answer } => format!("DR{question}|{answer}"),
            M::DialogEnd => "DV".to_owned(),
            M::BoostStat(s) => format!("AB{}", s.number()),
            M::BoostSpell(s) => format!("SB{s}"),
            M::MoveSpell { spell, position } => format!("SM{spell}|{position}"),
            M::MountRide => "Rr".to_owned(),
            M::MountRelease => "Rf".to_owned(),
            M::StableMove { action, id } => format!("Er{action}{id}"),
            M::PenMove { action, id } => format!("Ef{action}{id}"),
            M::MountBuyPark => "Rb".to_owned(),
            M::MountDescribeInPark(id) => format!("Rp{id}"),
            M::MountSellPark(price) => format!("Rs{price}"),
            M::MountClosePanel => "Rv".to_owned(),
            M::MountRemoveObject(cell) => format!("Ro{cell}"),
            M::MountCastrate => "Rc".to_owned(),
            M::MountShare(n) => format!("Rx{n}"),
            M::MountRename(name) => format!("Rn{name}"),
            M::MountDescribe(id) => format!("Rd{id}"),
            M::MoveItem { id, position, quantity: Some(q) } => format!("OM{id}|{position}|{q}"),
            M::MoveItem { id, position, quantity: None } => format!("OM{id}|{position}"),
            M::DestroyItem { id, quantity } => format!("Od{id}|{quantity}"),
            M::UseItem(id) => format!("OU{id}"),
            M::UseItemAt { id, target, cell } => format!("OU{id}|{target}|{cell}"),
            M::CastSpell { spell, cell } => format!("GA300{spell};{cell}"),
            M::UseWeapon(cell) => format!("GA303{cell}"),
            M::JoinFight(target) => format!("GA903;{target}"),
            M::SpectateFight(fight) => format!("GA903{fight}"),
            M::AttackCollector(id) => format!("GA909{id}"),
            M::AskDuel(id) => format!("GA900{id}"),
            M::AcceptDuel(id) => format!("GA901{id}"),
            M::CancelDuel(id) => format!("GA902{id}"),
            M::Aggress(id) => format!("GA906{id}"),
            M::FightDetails(id) => format!("fD{id}"),
            M::FightList => "fL".to_owned(),
            M::FightBlockJoiners => "fN".to_owned(),
            M::FightPartyOnly => "fP".to_owned(),
            M::FightAskHelp => "fH".to_owned(),
            M::FightBlockSpectators => "fS".to_owned(),
            M::LeaveFight(None) => "GQ".to_owned(),
            M::LeaveFight(Some(id)) => format!("GQ{id}"),
            M::Ping => "ping".to_owned(),
            M::Unknown(t) => t.clone(),
        }
    }
}
