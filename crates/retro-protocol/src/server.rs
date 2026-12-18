//! Messages the server (login or game) sends to the client.
//!
//! The prefix has no fixed length (`HC`, `AlK`, `GDM`...): parsing tries from the most specific to the most general.
//! What is unknown becomes [`ServerMessage::Unknown`], with the whole text.

use crate::error::ProtocolError;
use crate::fight::{self, FightDetails, FightJoin, FightListing, FightPlaces, FighterTurnState};
use crate::ids::*;
use crate::inventory::{
    CarriedItem, CraftResult, FriendEntry, GuildMember, JobProgress, JobSkills, PartyMember, QuestEntry, QuestStatus,
    ShopOffer, StoreLine, TradeItem,
};
use crate::map::{ActorChange, ChatMessage, FlagSide, GroundObject, InteractiveState, LearnedSpell, Stats};
use crate::market::{MarketLine, MarketListingEntry};
use crate::path::MovePath;

/// A server in the status list (`AH`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerStatus {
    pub id: ServerId,
    /// 0 off, 1 on, 2 saving (values used by the emulator).
    pub state: u8,
    pub completeness: u32,
    pub can_enter: bool,
}

/// One gift of the account: the model, how many, and the effect text of the model (`Ag`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GiftEntry {
    pub model: u32,
    pub quantity: u32,
    pub effects: String,
}

/// A character in the account list (`ALK`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CharacterSummary {
    pub id: CharacterId,
    pub name: String,
    pub level: u32,
    pub sprite: SpriteId,
    pub colors: [Color; 3],
    /// Equipment look, as it came (comma-separated list).
    pub equipment: String,
    pub merchant: bool,
    pub server: ServerId,
    /// Trailing fields (dead and death count in heroic mode), as they came.
    pub rest: Vec<String>,
}

/// The selected character (`ASK`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectedCharacter {
    pub id: CharacterId,
    pub name: String,
    pub level: u32,
    /// -1 when the character is transformed.
    pub breed: i32,
    pub gender: u8,
    pub sprite: SpriteId,
    pub colors: [Color; 3],
    /// Inventory, as it came (list of objects separated by `;`).
    pub inventory: String,
}

/// Refusal reason on creation (`AAE`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CreationRefusal {
    /// `a`: name already taken.
    NameTaken,
    /// `f`: the account has no free slot left.
    AccountFull,
    /// `F`: general failure (invalid name, breed refused...).
    Failed,
    Other(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServerMessage {
    // ----- login -----
    /// `HC<key>`: the login gives the password cipher key.
    LoginKey(String),
    /// `AlK<0|1>`: account accepted (1 = moderator).
    AccountAccepted {
        moderator: bool,
    },
    /// `AlE<reason><detail>`: account refused (f wrong credentials, v version, b banned, d already connected...).
    AccountRefused {
        reason: char,
        detail: String,
    },
    /// `Ad<nickname>`.
    Nickname(String),
    /// `Ac<number>`: community.
    Community(i32),
    /// `AH<id;state;completion;can>|...`: server statuses.
    ServerStatuses(Vec<ServerStatus>),
    /// `AQ<question>`: secret question.
    SecretQuestion(String),
    /// `Af<fields|...>`: position in the login queue, as it came.
    Queue(Vec<String>),
    /// `AxK<subscription>|<server,characters>|...`: servers where the account has characters.
    AccountServers {
        subscription_ms: i64,
        servers: Vec<(ServerId, u32)>,
    },
    /// `AYK<host>:<port>;<ticket>`: where the game is and the ticket to enter.
    GameAddress {
        host: String,
        port: u16,
        ticket: Ticket,
    },
    /// `AXE<reason>`: server refused (d unavailable, f full, r no permission...).
    ServerRefused(String),

    // ----- game: entry and characters -----
    /// `HG`: the game greets on connect.
    GameHello,
    /// `ATK<rest>`: ticket accepted.
    TicketAccepted(String),
    /// `ATE`: ticket refused.
    TicketRefused,
    /// `AF<server>,<count>;...`: the servers where a friend's account has characters.
    FriendServers(Vec<(ServerId, u32)>),
    /// `Ag1|<first model>|<title>|<text>|DOFUS|<gifts>`: the gifts waiting for the account; each gift is
    /// `1~<model hex>~<quantity hex>~~<effects>`, joined by `;`.
    Gifts {
        first: u32,
        title: String,
        text: String,
        gifts: Vec<GiftEntry>,
    },
    /// `AG`: the gift list was answered (sent after a gift was taken).
    GiftsDone,
    /// `APK<name>`: a name for a new character.
    RandomName(String),
    /// `HS<token>`: the token to change character.
    SwitchToken(String),
    /// `AV<number>`: regional version.
    RegionalVersion(String),
    /// `ALK<subscription>|<count>|<character>|...`.
    CharacterList {
        subscription_ms: i64,
        characters: Vec<CharacterSummary>,
    },
    /// `AAK`: character created.
    CreationAccepted,
    /// `AAE<reason>`.
    CreationRefused(CreationRefusal),
    /// `ASK|...`.
    SelectedCharacter(SelectedCharacter),
    /// `ASE`: selection refused.
    SelectionRefused,
    /// `ADE`: the character was not deleted (wrong answer, or connected).
    DeletionRefused,

    // ----- game: map and movement -----
    /// `GCK|<state>|<name>`: the game was created for the character.
    GameCreated {
        state: i32,
        name: String,
    },
    /// `GDM|<map>|<date>|<key>`: enter this map (open the `<map>_<date>` file and decrypt it with the key).
    MapData {
        map: MapId,
        data: MapDate,
        key: MapKey,
    },
    /// `GDK`: finished sending the map content.
    MapComplete,
    /// `GA<action>;1;<actor>;<path>`: someone walks.
    Movement {
        action: u32,
        actor: i64,
        path: MovePath,
    },
    /// `GA;0`: the action request was refused.
    ActionRefused,
    /// A buff put on a fighter (`GIE`), written by [`crate::fight::BuffPacket`].
    FightBuff(crate::fight::BuffPacket),
    /// Other game actions (`GA<action>;<kind>;<fields...>`), as they came.
    GameAction {
        action: Option<u32>,
        kind: i32,
        fields: Vec<String>,
    },
    /// `GM|...`: actors enter, change or leave the map.
    MapActors(Vec<ActorChange>),
    /// `GDF|<cell;state;interactive>|...`: state of the interactive objects.
    MapObjects(Vec<InteractiveState>),
    /// `GDC<cell>;<10 cell symbols><hex mask>;<permanent>`: a cell of the map changes (an open door lets the walk through).
    /// `data` is the cell symbols followed by the mask of the fields the change carries, as written.
    CellChange {
        cell: CellId,
        data: String,
        permanent: bool,
    },
    /// `GDO+<cell;item;extra>` or `GDO-<cell>`: object placed on or removed from the ground.
    GroundObject(GroundObject),
    /// `fC<n>`: how many fights there are on the map.
    FightsOnMap(u32),
    /// `Gc+<chief>;<kind>|<chief>;<cell>;<look>|<other>;<cell>;<look>`: a flag on the map shows a fight in its placement
    /// (`kind` 0 between characters, 4 against monsters, 5 against a collector; `look` is the two numbers the client
    /// draws the side with, as written).
    FightFlag {
        kind: u8,
        chief: FlagSide,
        other: FlagSide,
    },
    /// `Gc-<chief>`: the flag of the fight whose first chief is `chief` leaves the map (the fight started or was cancelled).
    FightFlagGone(i64),
    /// `GV`: the character leaves its fight before it began (it left, was expelled, or the chief cancelled the fight).
    FightLeft,
    /// `fL<fight>|<fight>...`: the fights of the map (answer of `fL`).
    FightList(Vec<FightListing>),
    /// `fD<id>|<team>|<team>`: who is in a fight of the list (answer of `fD`).
    FightDetails(FightDetails),
    /// `Go<+|-><option><owner>`: the chief of a fight (`owner`) turned an option on or off; the whole map hears it.
    /// `option` is `A` (block joiners), `P` (party only), `H` (asks for help) or `S` (block spectators).
    FightOption {
        on: bool,
        option: char,
        owner: i64,
    },

    // ----- fight (C19, `15-luta.md`) -----
    /// `GJK...`: the character joined a fight (placement phase).
    FightJoined(FightJoin),
    /// `Gt<leader>|+<id>;<name>;<level>`: a fighter is in the team of the leader (sent again to a character that comes
    /// back into the fight).
    FightTeamMember {
        leader: i64,
        id: i64,
        name: String,
        level: i32,
    },
    /// `GP...`: placement cells of the two teams and my team.
    FightPlaces(FightPlaces),
    /// `GIC|<id>;<cell>;1|...`: fighters moved in placement.
    FightCells(Vec<(i64, CellId)>),
    /// `GR<0|1><id>`: a fighter is (not) ready.
    FighterReady {
        ready: bool,
        id: i64,
    },
    /// `GS`: the fight starts.
    FightStarted,
    /// `GTL|<id>|...`: turn order.
    TurnOrder(Vec<i64>),
    /// `GTS<id>|<time>[|<turns>]`: the fighter's turn starts (time in ms).
    TurnStarted {
        id: i64,
        time_ms: i64,
    },
    /// `GTF<id>`: the fighter's turn finished.
    TurnFinished(i64),
    /// `GTR<id>`: the fighter is ready for the next turn.
    TurnReady(i64),
    /// `GTM|...`: life, AP, MP and cell of every fighter.
    FighterStates(Vec<FighterTurnState>),
    /// `GAS<id>`: the fighter's action sequence starts.
    ActionStarted(i64),
    /// `GAF<n>|<id>`: the fighter's action sequence finished.
    ActionFinishedBy {
        n: i64,
        id: i64,
    },
    /// `GE...`: the fight ended (the result list stays as text; `duration_ms` is the first field).
    FightEnded {
        duration_ms: Option<i64>,
        raw: String,
    },
    /// `As...`: character stats.
    Stats(Stats),
    /// `Ow<used>|<max>`: pods.
    Pods {
        used: i64,
        max: i64,
    },
    /// `SL<id~level~position>;...`: spells the character knows.
    Spells(Vec<LearnedSpell>),
    /// `ERK<asker>|<asked>|<kind>`: an exchange was asked for (both players get it).
    ExchangeAsked {
        from: i64,
        to: i64,
        kind: u8,
    },
    /// `EMKO...` (my side) / `EmKO...` (the other side): an item entered or left the trade.
    TradeItem {
        mine: bool,
        item: TradeItem,
    },
    /// `EMKG<kamas>` / `EmKG<kamas>`: the kamas one side offers.
    TradeKamas {
        mine: bool,
        kamas: i64,
    },
    /// `EK<0|1><player>`: that player finds the trade fine (or not any more).
    TradeReady {
        ready: bool,
        player: i64,
    },
    /// `gS<name>|<emblem>|<rights>`: the character is in this guild (the emblem is four fields, the rights one).
    GuildJoined {
        name: String,
        rest: String,
    },
    /// `gIG<enough members>|<level>|<floor>|<experience>|<ceiling>`: the guild in general.
    GuildGeneral {
        valid: bool,
        level: u32,
        experience: (i64, i64, i64),
    },
    /// `gIM+<member>|...`: the members.
    GuildMembers(Vec<GuildMember>),
    /// `gJR<name>`: the invitation was sent to that player.
    GuildInviteSent(String),
    /// `gJr<who invited>|<their name>|<guild>`: someone invites the character to a guild.
    GuildInvited {
        inviter: i64,
        name: String,
        guild: String,
    },
    /// `gJK<detail>`: the invitation was accepted (`a<name>`: that player joined; `j`: the character joined).
    GuildInviteAccepted(String),
    /// `gJE<reason>`: the invitation failed or was refused.
    GuildInviteRefused(String),
    /// `gKK<who did it>|<who left>`: a member is out of the guild.
    GuildKicked {
        by: String,
        who: String,
    },
    /// `gKE<reason>`: nobody left.
    GuildKickRefused(String),
    /// `gn`: opens the guild creation panel.
    GuildPanelOpen,
    /// `gC<answer>`: the answer to a guild creation (`K` made; `Ea` already in a guild; `Ean` name refused; `Eae`
    /// emblem in use).
    GuildCreateAnswer(String),
    /// `gV`: closes the guild creation panel.
    GuildPanelClose,
    /// `gIB<...>`: the boost panel, kept as it came (see `guilds::boost_panel`).
    GuildBoosts(String),
    /// `gITM<...>`: the collectors of the guild (`+<entry>|<entry>`, or `null`), kept as it came.
    GuildCollectors(String),
    /// `gT<...>`: a notice about a collector (`S` put, `R` taken off, `G` collected), kept as it came.
    GuildCollectorNotice(String),
    /// `h<text>`: a house notice or panel (spec 54), kept as it came.
    House(String),
    /// `K<text>`: the code window (`CK0|8` to ask, `CK1|8` to set, `KE` wrong, `V` close), kept as it came.
    Code(String),
    /// `gIH<list>`: the houses of the guild (`+<house>;<owner>;<x,y>;0;<rights>|...`), kept as it came.
    GuildHouses(String),
    /// `gIE<list>`: the paddocks of the guild (`+<map>;<mounts>;<capacity>|...`), kept as it came.
    GuildPaddocks(String),
    /// `gITp<...>`: the attackers of a collector of the guild that is in a fight, kept as it came.
    GuildCollectorAttackers(String),
    /// `gITP<...>`: the defenders of a collector of the guild that is in a fight, kept as it came.
    GuildCollectorDefenders(String),
    /// `gA<...>`: the alert that a collector is attacked (`A`) or came out of its fight (`S` kept, `D` dead).
    GuildCollectorAlert(String),
    /// `eUK<actor>|<emote>`: that actor does the emote (0: it stops the pose it was holding).
    EmoteUsed {
        actor: i64,
        emote: u32,
    },
    /// `eD<actor>|<direction>`: that actor turned.
    Turned {
        actor: i64,
        direction: u8,
    },
    /// `eL<mask>|<rest>`: the emotes the character knows; emote `n` is bit `n - 1` of the mask.
    EmoteList {
        mask: u64,
        rest: String,
    },
    /// `PIK<who invited>|<who was invited>`: an invitation to a group is open (both players get it).
    PartyInvited {
        from: String,
        to: String,
    },
    /// `PIE<reason>`: the invitation was not made (n: not found, a: already in a group, f: the group is full).
    PartyInviteRefused(String),
    /// `PR`: the invitation was refused or cancelled.
    PartyInviteClosed,
    /// `PCK<leader name>`: the character is in a group now.
    PartyCreated(String),
    /// `PL<member>`: who leads the group.
    PartyLeader(i64),
    /// `PM+<member>|...` (they joined) / `PM~<member>|...` (their numbers changed).
    PartyMembers {
        joined: bool,
        members: Vec<PartyMember>,
    },
    /// `PM-<member>`: that member left the group.
    PartyMemberLeft(i64),
    /// `PV[<who>]`: the character is out of the group (with a number: taken out by that member).
    PartyLeft(String),
    /// `PF+<member>` / `PF-`: the character follows that member now (its flag is on the compass), or follows none.
    PartyFollowing(Option<i64>),
    /// `FL|<entry>|...` / `iL|<entry>|...`: the friends, or the enemies, of the account.
    FriendList {
        enemy: bool,
        entries: Vec<FriendEntry>,
    },
    /// `FAK<entry>` / `iAK<entry>`: added to the list.
    FriendAdded {
        enemy: bool,
        entry: FriendEntry,
    },
    /// `FAE<reason>` / `iAE<reason>`: not added (f: not found, a: already there, y: yourself).
    FriendAddRefused {
        enemy: bool,
        reason: String,
    },
    /// `FDK` / `iDK`: taken off the list.
    FriendRemoved {
        enemy: bool,
    },
    /// `FDEf` / `iDEf`: not on the list, nothing taken off.
    FriendRemoveRefused {
        enemy: bool,
    },
    /// `JS|<job>;<skill>~...,...|...`: the skills of the jobs the character has.
    JobSkills(Vec<JobSkills>),
    /// `JX|<job>;<level>;<floor>;<experience>;<ceiling>;|...`: level and experience of the jobs.
    JobProgress(Vec<JobProgress>),
    /// `JN<job>|<level>`: the job went up to this level.
    JobLevelUp {
        job: u32,
        level: u32,
    },
    /// `EL` while the bank is open: `O<item>;O<item>;...G<kamas>`, what the bank holds (items as in the inventory;
    /// the kamas part is left out when there are none).
    BankContents {
        items: Vec<CarriedItem>,
        kamas: i64,
    },
    /// `EsKO+<item>|<quantity>|<model>|<effects>` / `EsKO-<item>`: an item of the bank changed or left it.
    BankItem(TradeItem),
    /// `EsKG<kamas>`: the kamas the bank holds now.
    BankKamas(i64),
    /// `QL+<quest>|...`: the quests of the character.
    QuestList(Vec<QuestEntry>),
    /// `QS<quest>;...|<step>|<objective>,<done>;...|...`: where the character is in a quest.
    QuestStatus(QuestStatus),
    /// `ECK<kind>[|<target>]`: the exchange started (kind 0: the shop of the NPC with this actor number).
    ExchangeStarted {
        kind: u8,
        target: Option<i64>,
    },
    /// `ECK16|<mounts of the stable>~<mounts raising>`: the stable opened (spec 52 §5).
    StableOpened(String),
    /// `Ee<kind><text>`: a mount enters the stable (`+`, or `~` for a young one) with its packet, or leaves it (`-`, the
    /// text is its number).
    StableEntry {
        kind: char,
        text: String,
    },
    /// `ECK<kind>|<slots>;<skill>`: a workbench opened (kind 3): how many ingredients fit and the skill in use.
    CraftStarted {
        kind: u8,
        slots: u32,
        skill: u32,
    },
    /// `Ec<result>`: what came of a crafting attempt.
    CraftResult(CraftResult),
    /// `ECK10|<info>` / `ECK11|<info>`: the market opened to sell (10) or to buy (11); `info` is `1,10,100;<categories>;
    /// <tax>;<level>;<most listings>;-1;<hours>`.
    MarketOpened {
        kind: u8,
        info: String,
    },
    /// `EHL<category>|<model>;<model>...`: the models of a category that have a listing.
    MarketCategory {
        category: u32,
        models: Vec<u32>,
    },
    /// `EHl<model>|<line>|<line>...`: the lines of one model.
    MarketLines {
        model: u32,
        lines: Vec<MarketLine>,
    },
    /// `EHm+<line>|<model>|<effects>|<price>|<price>|<price>`: a line appeared or changed its prices.
    MarketLineAdd(MarketLine),
    /// `EHm-<line>`: a line is gone.
    MarketLineDel(u32),
    /// `EHP<model>|<price>`: the average price the model sold for.
    MarketAverage {
        model: u32,
        price: u64,
    },
    /// `EHSK` (found) / `EHS` (nothing).
    MarketSearch(bool),
    /// `EL<listing>|...` in the selling window: the objects of the account for sale.
    MarketMine(Vec<MarketListingEntry>),
    /// `EmK+<object>|<quantity>|<model>|<effects>|<price>|<hours>` (put up) / `EmK-<listing>` (taken off).
    MarketMoved {
        add: bool,
        text: String,
    },
    /// `ERE<reason>`: the exchange did not start.
    ExchangeRefused(String),
    /// `EL<offer>|...` while a shop is open: what the NPC sells. (Other exchanges use `EL` for their own lists; a
    /// list that is not made of offers stays unknown.)
    ShopOffers(Vec<ShopOffer>),
    /// `EL<line>|...` while the shop of a merchant (or the own stand) is open: `object;quantity;model;effects;price`.
    StoreList(Vec<StoreLine>),
    /// `Eq1|1|<tax>`: what leaving the character as a merchant costs.
    MerchantTax(u64),
    /// `EW<text>`: the public workshop opened (`+`, then `+<id>|<skills>`) or closed (`-`, then `-<id>`).
    PublicMode(String),
    /// `Ej<text>`: a job of the character is on (`+<job>`) or off (`-<job>`) the book of artisans.
    BookJob(String),
    /// `EJ<text>`: one artisan of the book (`+<job>;<id>;<name>;<level>;<map>;<in workshop>;<class>;<sex>;<colors>;
    /// <accessories>;<options>,<places>`).
    BookEntry(String),
    /// `OrA<place>;<model>;<effects>`: an object is on a place of the shortcut bar.
    ShortcutAdded {
        place: u32,
        model: u32,
        effects: String,
    },
    /// `OrR<place>`: a place of the shortcut bar is free.
    ShortcutRemoved(u32),
    /// `EBK` / `EBE`: bought, or not.
    BuyAccepted,
    BuyRefused,
    /// `ESK` / `ESE`: sold, or not.
    SellAccepted,
    SellRefused,
    /// `EV[<detail>]`: the exchange ended.
    ExchangeEnded(String),
    /// `DCK<actor>`: the dialog with this NPC started.
    DialogStarted(i64),
    /// `DCE`: the dialog did not start.
    DialogRefused,
    /// `DQ<question>[;<param>,...]|<answer>;...`: the NPC says the question (its text is in the dialog lang, the
    /// params go into it) and offers these answers (none: the player can only leave).
    DialogQuestion {
        question: u32,
        params: Vec<String>,
        answers: Vec<u32>,
    },
    /// `DV`: the dialog ended.
    DialogEnded,
    /// `SUK<spell>~<level>`: the spell went up to this level.
    SpellUpgraded {
        spell: u32,
        level: u8,
    },
    /// `SUE`: the spell did not go up (no points, or already at the top).
    SpellUpgradeRefused,
    /// `SM<spell>|<position>`: the spell is now on this place of the bar (-1: off it).
    SpellMoved {
        spell: u32,
        position: i32,
    },
    /// `OAKO<item>;...`: items the character received.
    ItemsAdded(Vec<CarriedItem>),
    /// `OCO<item>;...`: items whose effects changed.
    ItemsChanged(Vec<CarriedItem>),
    /// `OR<item>`: the item left the character.
    ItemRemoved(u32),
    /// `IQ<actor>|<quantity>`: the actor just got this many of something (shown over its head).
    QuantityGained {
        actor: i64,
        quantity: u32,
    },
    /// `OQ<item>|<quantity>`: how many of the item are left.
    ItemQuantity {
        id: u32,
        quantity: u32,
    },
    /// `OM<item>|<position>`: the item is now worn at the position (empty: back in the bag).
    ItemMoved {
        id: u32,
        position: Option<u8>,
    },
    /// `EW+<job>|<rest>` / `EW-<job>|<rest>`: the public craftsman mode of the job is on or off.
    PublicCraftsman {
        on: bool,
        job: u32,
        rest: String,
    },
    /// `JO<position>|<options>|<slots>`: the options of a job of the character (bits) and its public places.
    JobOptions {
        position: u32,
        options: u32,
        slots: u32,
    },
    /// `JR<job>`: the character forgot the job.
    JobForgotten(u32),
    /// `OT` / `OT<job>`: the job tool in hand changed (`None`: no job tool in hand).
    JobTool(Option<u32>),
    /// `Oa<actor>|<accessories>`: what the actor wears changed (the accessories as in `GM`, as they came).
    ActorAccessories {
        actor: i64,
        accessories: String,
    },
    /// `OdE`: the item was not destroyed.
    ItemDestroyRefused,
    /// `M110|<cost>`: the bank does not open, the character and the bank together cannot pay its price.
    BankCostRefused(u64),
    /// `M112`: the character is dead (its energy is gone, spec 41 §23).
    Dead,
    /// `IH<list>`: the phoenix statues a ghost can go to, as `x;y` separated by `|`; empty when the ghost is back.
    PhoenixList(String),
    /// `cMK...`: chat message.
    Chat(ChatMessage),
    /// `cMEf<name>`: the private message to this name was not delivered (no character of that name is in the game).
    WhisperRefused(String),
    /// `BN`: nothing (empty acknowledgement).
    Nothing,
    /// `GDO` with nothing after it: no object on the ground of the map.
    NoGroundObjects,
    /// `cs<text>`: a message of the server to the player (may carry simple HTML).
    ServerNotice(String),
    /// `ILS<ms>`: how often the character regains life while standing (milliseconds).
    LifeRegenInterval(u32),
    /// `ILF<points>`: life regained.
    LifeRegained(u32),
    /// `BD<year>|<month>|<day>`: the date of the server (the month counts from 0, as the game sends it).
    ServerDate {
        year: u32,
        month: u32,
        day: u32,
    },
    /// `BT<ms>`: the time of the server, in milliseconds since the epoch, plus one hour (as the game sends it).
    ServerTime(u64),
    /// `BWK<nickname>|1|<name>|<area>`: who is this character; the area is -1 when the asker may not know it.
    WhoIsAnswer {
        nickname: String,
        name: String,
        area: i32,
    },
    /// `cS<actor>|<n>`: the actor shows smiley `n`.
    SmileyShown {
        actor: i64,
        smiley: u32,
    },
    /// `cC+<channels>` / `cC-<channels>`: chat channels turned on or off (one character each).
    ChatChannels {
        on: bool,
        channels: String,
    },
    /// The cross-domain policy text the server sends first on a connection (`<?xml...`); nothing to do with it.
    Policy(String),
    /// `AR<rights>`: what the account may do (letters, as they came).
    AccountRights(String),
    /// `AN<level>`: the character went up to this level.
    LevelUp(u32),
    /// `OS+<set>|<models worn>|<effects>` or `OS-<set>`: the item set bonus now in force (the item models of the set
    /// that are worn, `;` separated, and the bonus effects as they came); `None` when no piece is worn any more.
    ItemSet {
        set: u32,
        worn: Option<(Vec<u32>, String)>,
    },
    /// `IO<player>|+<model>` / `IO<player>|-<model>`: the icon over a player that is crafting (`+` made, `-` failed).
    CraftIcon {
        player: i64,
        model: u32,
        made: bool,
    },
    /// `IC<x>|<y>`: the compass points to the map at these world coordinates; `IC|` takes it away.
    Compass(Option<(i32, i32)>),
    /// `BAT<kind><rest>`: a line of the administrator console (0 plain, 1 error, 2 done); newer servers put
    /// `|12||` before the text. `rest` is kept as it came.
    AdminOutput {
        kind: u8,
        rest: String,
    },
    /// `FO+` / `FO-`: whether the player is told when a friend connects.
    FriendNotices(bool),
    /// `Rx<percent>`: share of the experience that goes to the mount.
    MountExperienceShare(u32),
    /// `Re+<mount>`: the mount the character carries (the fields of spec 52 §2.3).
    MountEquipped(String),
    /// `Re-`: the character carries no mount.
    MountOff,
    /// `ReEr`: the mount cannot be used now.
    MountError,
    /// `Rn<name>`: the mount has this name.
    MountName(String),
    /// `Rr+` / `Rr-`: the character rides, or is on foot.
    MountRiding(bool),
    /// `Rd<mount>`: the description of a mount.
    MountDescription(String),
    /// `Rv`: the panel of the sale of the paddock closes.
    MountPanelClosed,
    /// `Ef<kind><text>`: a mount goes out to the pen of the paddock (`+`, with its packet) or comes back (`-`, the text is
    /// its number).
    PenEntry {
        kind: char,
        text: String,
    },
    /// `Rp<owner>;<price>;<size>;<most objects>;<guild>;<emblem>`: the mount paddock of the map.
    PaddockNotice(String),
    /// `ZS<side>`: the alignment side of the character (0 neutral, 1 and 2 the two cities).
    AlignmentSide(i32),
    /// `ZC<side>`: the character just joined a side (or left it, with 0): the client shows the change.
    AlignmentChanged(i32),
    /// `GIP<honor>`: the honor that turning the wings off would cost.
    WingsCost(u32),
    /// `Cb<world>;<area>`: the percent of the world and of the area of the character held by its side.
    ConquestBalance {
        world: i32,
        area: i32,
    },
    /// `CB<world>,<world>,<world>;<rank>,<rank>,<rank>;<world>,<world>,<world>`: the bonus of the alignment, the world
    /// share and the grade share, each one repeated for experience, drops and gathering.
    ConquestBonus {
        world: i32,
        rank: i32,
    },
    /// `CW<text>`: the world map of the conquest, as the game writes it (see `crate::conquest` of the server).
    ConquestWorld(String),
    /// `CIJ<text>`: the state of the prism of the subarea (`-3` none, `-1` standing, `-2` in a fight).
    PrismState(String),
    /// `Wp<map>|<map>;<cost>|...`: the menu of the prisms of the side of the character (`*` instead of the cost for a
    /// prism in a fight).
    PrismMenu(String),
    /// `C<tag><text>`: a notice of the prism fights to the side of the prism: `CA` attacked, `CS` survived, `CD` died (each
    /// `<map>|<x>|<y>`), `Cp` the attackers and `CP` the defenders (`+<prism>|<id>;<name>;...`). The text keeps the tag.
    PrismNotice(String),
    /// `al|<subarea>;<side>|...`: the side that holds each conquerable subarea.
    SubareaSides(Vec<(u32, i32)>),
    /// `am<subarea>|<side>|<n>`: one subarea changed side.
    SubareaSide {
        subarea: u32,
        side: i32,
        n: i32,
    },
    /// `aM<area>|<side>`: one area took a side (the first prism of the area was set).
    AreaSide {
        area: u32,
        side: i32,
    },
    /// `GIE<effect>;<fighter>;...`: a lasting effect on a fighter (the values, text, turns left and spell follow, as
    /// they came).
    FighterEffect {
        effect: u32,
        fighter: i64,
        fields: Vec<String>,
    },
    /// `Gd<challenge>;...`: a challenge of the fight is shown (the rest of its fields as they came).
    ChallengeShown {
        challenge: u32,
        rest: String,
    },
    /// `GX<clip>|<actor>`: the extra clip drawn over an NPC changes (the quest marks); `-` removes it.
    NpcExtraClip {
        clip: Option<u32>,
        actor: i64,
    },
    /// `Gf<fighter>|<cell>`: the cell of a fighter is pointed out (the target of a challenge, a fighter clicked).
    FighterPointed {
        fighter: i64,
        cell: u16,
    },
    /// `GdOK<challenge>` / `GdKO<challenge>`: the challenge was met or lost.
    ChallengeResult {
        challenge: u32,
        met: bool,
    },
    /// `Im<code>[;params]`: info message by the text number in the lang (the first digit of the code is the kind; the
    /// params, separated by `~`, go into the text).
    Info {
        code: String,
        params: Option<String>,
    },

    /// `dCK<id>_<date>`: opens the document (a sign) for reading.
    DocumentOpen {
        id: u32,
        date: String,
    },
    /// `dV`: the document is closed.
    DocumentClosed,
    /// `TC<id>|<date>`: starts the scripted scene `id` on the client (the date is the one the scene is drawn at).
    TutorialStart {
        id: u32,
        date: String,
    },
    /// `WC<save map>[|<map>;<cost>...]`: the list of the zaaps, its first map the save point (spec 41, section 24).
    ZaapList(String),
    /// `WV`: the list of the zaaps is closed (spec 41, section 24).
    ZaapClosed,
    /// `WUE`: the trip is refused (spec 41, section 24).
    ZaapRefused,
    /// `Wc<map>|<map>;<price>...`: the list of the zaapi of the city (spec 41, section 24).
    ZaapiList(String),
    /// `Wv`: the list of the zaapi is closed (spec 41, section 24).
    ZaapiClosed,
    /// `Ww`: the menu of the prisms is closed.
    PrismClosed,

    /// Anything else, kept whole.
    Unknown(String),
}

fn num<T: std::str::FromStr>(text: &str, field: &str, name: &str) -> Result<T, ProtocolError> {
    field.parse().map_err(|_| ProtocolError::malformed(text, format!("{name} is not a number: {field:?}")))
}

/// A percent as the game writes it: a whole number, or one with a decimal part (`12.0`), kept as a whole number.
fn percent(text: &str, field: &str) -> Result<i32, ProtocolError> {
    field
        .parse::<f64>()
        .map(|n| n.round() as i32)
        .map_err(|_| ProtocolError::malformed(text, format!("percent is not a number: {field:?}")))
}

fn hex_colors(text: &str, c: &[&str]) -> Result<[Color; 3], ProtocolError> {
    let one =
        |s: &str| Color::from_hex(s).ok_or_else(|| ProtocolError::malformed(text, format!("invalid color: {s:?}")));
    Ok([one(c[0])?, one(c[1])?, one(c[2])?])
}

impl ServerMessage {
    /// The character messages (`17-personagem.md`); none when the line is not one of them or is malformed.
    fn read_character(t: &str) -> Option<Self> {
        use ServerMessage as M;
        if let Some(r) = t.strip_prefix("gS") {
            let (name, rest) = r.split_once('|')?;
            Some(M::GuildJoined { name: name.to_owned(), rest: rest.to_owned() })
        } else if let Some(r) = t.strip_prefix("gIG") {
            let n: Vec<&str> = r.split('|').collect();
            let [valid, level, floor, xp, ceiling] = n[..] else { return None };
            let experience = (floor.parse().ok()?, xp.parse().ok()?, ceiling.parse().ok()?);
            Some(M::GuildGeneral { valid: valid == "1", level: level.parse().ok()?, experience })
        } else if let Some(r) = t.strip_prefix("gIM+") {
            let v: Option<Vec<GuildMember>> = r.split('|').filter(|m| !m.is_empty()).map(GuildMember::read).collect();
            Some(M::GuildMembers(v?))
        } else if let Some(r) = t.strip_prefix("gJR") {
            Some(M::GuildInviteSent(r.to_owned()))
        } else if let Some(r) = t.strip_prefix("gJr") {
            let mut c = r.splitn(3, '|');
            let (inviter, name, guild) = (c.next()?.parse().ok()?, c.next()?.to_owned(), c.next()?.to_owned());
            Some(M::GuildInvited { inviter, name, guild })
        } else if let Some(r) = t.strip_prefix("gJK") {
            Some(M::GuildInviteAccepted(r.to_owned()))
        } else if let Some(r) = t.strip_prefix("gJE") {
            Some(M::GuildInviteRefused(r.to_owned()))
        } else if let Some(r) = t.strip_prefix("gKK") {
            // the one who is taken out gets the name of who did it only
            let (by, who) = r.split_once('|').unwrap_or((r, ""));
            Some(M::GuildKicked { by: by.to_owned(), who: who.to_owned() })
        } else if let Some(r) = t.strip_prefix("gKE") {
            Some(M::GuildKickRefused(r.to_owned()))
        } else if t == "gn" {
            Some(M::GuildPanelOpen)
        } else if let Some(r) = t.strip_prefix("gC") {
            Some(M::GuildCreateAnswer(r.to_owned()))
        } else if t == "gV" {
            Some(M::GuildPanelClose)
        } else if let Some(r) = t.strip_prefix("gIB") {
            Some(M::GuildBoosts(r.to_owned()))
        } else if let Some(r) = t.strip_prefix("gITM") {
            Some(M::GuildCollectors(r.to_owned()))
        } else if let Some(r) = t.strip_prefix("gITp") {
            Some(M::GuildCollectorAttackers(r.to_owned()))
        } else if let Some(r) = t.strip_prefix("gITP") {
            Some(M::GuildCollectorDefenders(r.to_owned()))
        } else if let Some(r) = t.strip_prefix("gA") {
            Some(M::GuildCollectorAlert(r.to_owned()))
        } else if let Some(r) = t.strip_prefix("gT") {
            Some(M::GuildCollectorNotice(r.to_owned()))
        } else if let Some(r) = t.strip_prefix("gIH") {
            Some(M::GuildHouses(r.to_owned()))
        } else if let Some(r) = t.strip_prefix("gIE") {
            Some(M::GuildPaddocks(r.to_owned()))
        } else if let Some(r) = t.strip_prefix('h') {
            Some(M::House(r.to_owned()))
        } else if let Some(r) = t.strip_prefix('K') {
            Some(M::Code(r.to_owned()))
        } else if let Some(r) = t.strip_prefix("eUK") {
            let (actor, emote) = r.split_once('|')?;
            Some(M::EmoteUsed { actor: actor.parse().ok()?, emote: emote.parse().ok()? })
        } else if let Some(r) = t.strip_prefix("eD") {
            let (actor, direction) = r.split_once('|')?;
            Some(M::Turned { actor: actor.parse().ok()?, direction: direction.parse().ok().filter(|d| *d < 8)? })
        } else if let Some(r) = t.strip_prefix("eL") {
            let (mask, rest) = r.split_once('|').unwrap_or((r, ""));
            // the game writes the mask as a signed 32-bit number (all emotes: -2147483648 and the like)
            let mask = match mask.parse::<u64>() {
                Ok(m) => m,
                Err(_) => u64::from(mask.parse::<i32>().ok()? as u32),
            };
            Some(M::EmoteList { mask, rest: rest.to_owned() })
        } else if let Some(r) = t.strip_prefix("PIK") {
            let (from, to) = r.split_once('|')?;
            Some(M::PartyInvited { from: from.to_owned(), to: to.to_owned() })
        } else if let Some(r) = t.strip_prefix("PIE") {
            Some(M::PartyInviteRefused(r.to_owned()))
        } else if t == "PR" {
            Some(M::PartyInviteClosed)
        } else if let Some(r) = t.strip_prefix("PCK") {
            Some(M::PartyCreated(r.to_owned()))
        } else if let Some(r) = t.strip_prefix("PL") {
            Some(M::PartyLeader(r.parse().ok()?))
        } else if let Some(r) = t.strip_prefix("PM-") {
            Some(M::PartyMemberLeft(r.parse().ok()?))
        } else if let Some(r) = t.strip_prefix("PM+").or_else(|| t.strip_prefix("PM~")) {
            let members: Option<Vec<PartyMember>> =
                r.split('|').filter(|m| !m.is_empty()).map(PartyMember::read).collect();
            Some(M::PartyMembers { joined: t.starts_with("PM+"), members: members? })
        } else if let Some(r) = t.strip_prefix("PF") {
            Some(M::PartyFollowing(match r.strip_prefix('+') {
                Some(id) => Some(id.parse().ok()?),
                None if r == "-" => None,
                None => return None,
            }))
        } else if let Some(r) = t.strip_prefix("PV") {
            Some(M::PartyLeft(r.to_owned()))
        } else if let Some(r) =
            t.strip_prefix("FL").or_else(|| t.strip_prefix("iL")).filter(|r| r.is_empty() || r.starts_with('|'))
        {
            let entries = r.split('|').filter(|e| !e.is_empty()).map(FriendEntry::read).collect();
            Some(M::FriendList { enemy: t.starts_with('i'), entries })
        } else if let Some(r) = t.strip_prefix("FAK").or_else(|| t.strip_prefix("iAK")) {
            Some(M::FriendAdded { enemy: t.starts_with('i'), entry: FriendEntry::read(r) })
        } else if let Some(r) = t.strip_prefix("FAE").or_else(|| t.strip_prefix("iAE")) {
            Some(M::FriendAddRefused { enemy: t.starts_with('i'), reason: r.to_owned() })
        } else if t == "FDK" || t == "iDK" {
            Some(M::FriendRemoved { enemy: t == "iDK" })
        } else if t == "FDEf" || t == "iDEf" {
            Some(M::FriendRemoveRefused { enemy: t == "iDEf" })
        } else if let Some(r) = t.strip_prefix("JS|") {
            let v: Option<Vec<JobSkills>> = r.split('|').filter(|j| !j.is_empty()).map(JobSkills::read).collect();
            Some(M::JobSkills(v?))
        } else if let Some(r) = t.strip_prefix("JX|") {
            let v: Option<Vec<JobProgress>> = r.split('|').filter(|j| !j.is_empty()).map(JobProgress::read).collect();
            Some(M::JobProgress(v?))
        } else if let Some(r) = t.strip_prefix("JN") {
            let (job, level) = r.split_once('|')?;
            Some(M::JobLevelUp { job: job.parse().ok()?, level: level.parse().ok()? })
        } else if let Some(r) =
            t.strip_prefix("ECK10|").map(|r| (10, r)).or_else(|| t.strip_prefix("ECK11|").map(|r| (11, r)))
        {
            Some(M::MarketOpened { kind: r.0, info: r.1.to_owned() })
        } else if let Some(r) = t.strip_prefix("EHL") {
            let (category, models) = r.split_once('|')?;
            let models: Option<Vec<u32>> =
                models.split(';').filter(|m| !m.is_empty()).map(|m| m.parse().ok()).collect();
            Some(M::MarketCategory { category: category.parse().ok()?, models: models? })
        } else if let Some(r) = t.strip_prefix("EHl") {
            let (model, lines) = r.split_once('|')?;
            let lines: Option<Vec<MarketLine>> =
                lines.split('|').filter(|l| !l.is_empty()).map(MarketLine::read_entry).collect();
            Some(M::MarketLines { model: model.parse().ok()?, lines: lines? })
        } else if let Some(r) = t.strip_prefix("EHm+") {
            Some(M::MarketLineAdd(MarketLine::read_add(r)?))
        } else if let Some(r) = t.strip_prefix("EHm-") {
            Some(M::MarketLineDel(r.parse().ok()?))
        } else if let Some(r) = t.strip_prefix("EHP") {
            let (model, price) = r.split_once('|')?;
            Some(M::MarketAverage { model: model.parse().ok()?, price: price.parse().ok()? })
        } else if t == "EHSK" || t == "EHS" {
            Some(M::MarketSearch(t == "EHSK"))
        } else if let Some(r) = t.strip_prefix("EmK+") {
            MarketListingEntry::read_move(r)?;
            Some(M::MarketMoved { add: true, text: r.to_owned() })
        } else if let Some(r) = t.strip_prefix("EmK-") {
            r.parse::<u32>().ok()?;
            Some(M::MarketMoved { add: false, text: r.to_owned() })
        } else if let Some(r) = t.strip_prefix("ERK") {
            let mut c = r.split('|');
            let (from, to, kind) = (c.next()?.parse().ok()?, c.next()?.parse().ok()?, c.next()?.parse().ok()?);
            Some(M::ExchangeAsked { from, to, kind })
        } else if let Some(r) = t.strip_prefix("EMKO").or_else(|| t.strip_prefix("EmKO")) {
            Some(M::TradeItem { mine: t.starts_with("EMK"), item: TradeItem::read(r)? })
        } else if let Some(r) = t.strip_prefix("EMKG").or_else(|| t.strip_prefix("EmKG")) {
            Some(M::TradeKamas { mine: t.starts_with("EMK"), kamas: r.parse().ok()? })
        } else if let Some(r) = t.strip_prefix("EK").filter(|r| r.starts_with(['0', '1'])) {
            Some(M::TradeReady { ready: r.starts_with('1'), player: r[1..].parse().ok()? })
        } else if let Some(r) = t.strip_prefix("QL+") {
            let v: Option<Vec<QuestEntry>> = r.split('|').filter(|q| !q.is_empty()).map(QuestEntry::read).collect();
            Some(M::QuestList(v?))
        } else if let Some(r) = t.strip_prefix("QS") {
            Some(M::QuestStatus(QuestStatus::read(r)?))
        } else if let Some(r) = t.strip_prefix("ECK16|") {
            Some(M::StableOpened(r.to_owned()))
        } else if t == "Rv" {
            Some(M::MountPanelClosed)
        } else if let Some(r) = t.strip_prefix("Ef").filter(|r| r.starts_with(['+', '-'])) {
            Some(M::PenEntry { kind: r.chars().next()?, text: r[1..].to_owned() })
        } else if let Some(r) = t.strip_prefix("Ee").filter(|r| r.starts_with(['+', '~', '-'])) {
            Some(M::StableEntry { kind: r.chars().next()?, text: r[1..].to_owned() })
        } else if let Some(r) = t.strip_prefix("ECK") {
            let (kind, target) = r.split_once('|').map_or((r, None), |(k, x)| (k, Some(x)));
            if let Some((slots, skill)) = target.and_then(|x| x.split_once(';')) {
                return Some(M::CraftStarted {
                    kind: kind.parse().ok()?,
                    slots: slots.parse().ok()?,
                    skill: skill.parse().ok()?,
                });
            }
            let target = match target {
                Some(x) => Some(x.parse().ok()?),
                None => None,
            };
            Some(M::ExchangeStarted { kind: kind.parse().ok()?, target })
        } else if let Some(r) = t.strip_prefix("Ec") {
            Some(M::CraftResult(CraftResult::read(r)?))
        } else if let Some(r) = t.strip_prefix("ERE") {
            Some(M::ExchangeRefused(r.to_owned()))
        } else if let Some(r) = t.strip_prefix("Eq1|1|") {
            Some(M::MerchantTax(r.parse().ok()?))
        } else if let Some(r) = t.strip_prefix("EW").filter(|r| !r.contains('|')) {
            // with a `|` it is the craftsman line (`PublicCraftsman`), read further down
            Some(M::PublicMode(r.to_owned()))
        } else if let Some(r) = t.strip_prefix("Ej") {
            Some(M::BookJob(r.to_owned()))
        } else if let Some(r) = t.strip_prefix("EJ") {
            Some(M::BookEntry(r.to_owned()))
        } else if let Some(r) = t.strip_prefix("OrA") {
            let mut c = r.splitn(3, ';');
            Some(M::ShortcutAdded {
                place: c.next()?.parse().ok()?,
                model: c.next()?.parse().ok()?,
                effects: c.next()?.to_owned(),
            })
        } else if let Some(r) = t.strip_prefix("OrR") {
            Some(M::ShortcutRemoved(r.parse().ok()?))
        } else if t == "EBK" {
            Some(M::BuyAccepted)
        } else if t == "EBE" {
            Some(M::BuyRefused)
        } else if t == "ESK" {
            Some(M::SellAccepted)
        } else if t == "ESE" {
            Some(M::SellRefused)
        } else if let Some(r) = t.strip_prefix("EV") {
            Some(M::ExchangeEnded(r.to_owned()))
        } else if let Some(r) = t.strip_prefix("EsKO") {
            Some(M::BankItem(TradeItem::read(r)?))
        } else if let Some(r) = t.strip_prefix("EsKG") {
            Some(M::BankKamas(r.parse().ok()?))
        } else if let Some(r) = t.strip_prefix("EL") {
            let mine: Option<Vec<MarketListingEntry>> = r
                .split('|')
                .filter(|e| !e.is_empty())
                .map(|e| MarketListingEntry::read_list(e).filter(|m| (1..=100).contains(&m.quantity)))
                .collect();
            if let Some(v) = mine.filter(|v| !v.is_empty()) {
                return Some(M::MarketMine(v));
            }
            let lines: Option<Vec<StoreLine>> = r.split('|').filter(|o| !o.is_empty()).map(StoreLine::read).collect();
            if let Some(v) = lines.filter(|v| !v.is_empty()) {
                return Some(M::StoreList(v));
            }
            let offers: Option<Vec<ShopOffer>> = r.split('|').filter(|o| !o.is_empty()).map(ShopOffer::read).collect();
            if let Some(v) = offers.filter(|v| !v.is_empty()) {
                return Some(M::ShopOffers(v));
            }
            // the bank: items marked `O`, then the kamas marked `G`
            let (list, kamas) = match r.rsplit_once('G') {
                Some((l, k)) if k.chars().all(|c| c.is_ascii_digit()) && !k.is_empty() => (l, k.parse().ok()?),
                _ => (r, 0),
            };
            let items: Option<Vec<CarriedItem>> =
                list.split(';').filter(|i| !i.is_empty()).map(|i| CarriedItem::read(i.strip_prefix('O')?)).collect();
            Some(M::BankContents { items: items?, kamas })
        } else if let Some(r) = t.strip_prefix("DCK") {
            Some(M::DialogStarted(r.parse().ok()?))
        } else if t == "DCE" {
            Some(M::DialogRefused)
        } else if t == "DV" {
            Some(M::DialogEnded)
        } else if let Some(r) = t.strip_prefix("DQ") {
            let (head, answers) = r.split_once('|').unwrap_or((r, ""));
            let (question, params) = head.split_once(';').unwrap_or((head, ""));
            let params = if params.is_empty() { Vec::new() } else { params.split(',').map(str::to_owned).collect() };
            let answers: Option<Vec<u32>> =
                answers.split(';').filter(|a| !a.is_empty()).map(|a| a.parse().ok()).collect();
            Some(M::DialogQuestion { question: question.parse().ok()?, params, answers: answers? })
        } else if let Some(r) = t.strip_prefix("SUK") {
            let (spell, level) = r.split_once('~')?;
            Some(M::SpellUpgraded { spell: spell.parse().ok()?, level: level.parse().ok()? })
        } else if t == "SUE" {
            Some(M::SpellUpgradeRefused)
        } else if let Some(r) = t.strip_prefix("SM") {
            let (spell, position) = r.split_once('|')?;
            Some(M::SpellMoved { spell: spell.parse().ok()?, position: position.parse().ok()? })
        } else if let Some(r) = t.strip_prefix("OAKO") {
            Some(M::ItemsAdded(CarriedItem::read_list(r)?))
        } else if let Some(r) = t.strip_prefix("OCO") {
            Some(M::ItemsChanged(CarriedItem::read_list(r)?))
        } else if t == "OdE" {
            Some(M::ItemDestroyRefused)
        } else if t == "M112" {
            Some(M::Dead)
        } else if let Some(r) = t.strip_prefix("IH") {
            Some(M::PhoenixList(r.to_owned()))
        } else if let Some(r) = t.strip_prefix("M110|") {
            Some(M::BankCostRefused(r.parse().ok()?))
        } else if let Some(r) = t.strip_prefix("OR") {
            Some(M::ItemRemoved(r.parse().ok()?))
        } else if let Some(r) = t.strip_prefix("IQ") {
            let (actor, quantity) = r.split_once('|')?;
            Some(M::QuantityGained { actor: actor.parse().ok()?, quantity: quantity.parse().ok()? })
        } else if let Some(r) = t.strip_prefix("OQ") {
            let (id, quantity) = r.split_once('|')?;
            Some(M::ItemQuantity { id: id.parse().ok()?, quantity: quantity.parse().ok()? })
        } else if let Some(r) = t.strip_prefix("OM") {
            let (id, position) = r.split_once('|')?;
            let position = if position.is_empty() { None } else { Some(position.parse().ok()?) };
            Some(M::ItemMoved { id: id.parse().ok()?, position })
        } else if let Some(r) = t.strip_prefix("EW").filter(|r| r.starts_with(['+', '-'])) {
            let (job, rest) = r[1..].split_once('|')?;
            Some(M::PublicCraftsman { on: r.starts_with('+'), job: job.parse().ok()?, rest: rest.to_owned() })
        } else if let Some(r) = t.strip_prefix("JO") {
            let parts: Vec<&str> = r.split('|').collect();
            let [position, options, slots] = parts[..] else { return None };
            Some(M::JobOptions {
                position: position.parse().ok()?,
                options: options.parse().ok()?,
                slots: slots.parse().ok()?,
            })
        } else if let Some(r) = t.strip_prefix("JR") {
            Some(M::JobForgotten(r.parse().ok()?))
        } else if t == "OT" {
            Some(M::JobTool(None))
        } else if let Some(r) = t.strip_prefix("OT") {
            Some(M::JobTool(Some(r.parse().ok()?)))
        } else if let Some(r) = t.strip_prefix("Oa") {
            let (actor, accessories) = r.split_once('|')?;
            Some(M::ActorAccessories { actor: actor.parse().ok()?, accessories: accessories.to_owned() })
        } else {
            None
        }
    }

    pub fn read(t: &str) -> Result<Self, ProtocolError> {
        use ServerMessage as M;
        let m = if let Some(r) = t.strip_prefix("HC") {
            M::LoginKey(r.to_owned())
        } else if t == "HG" {
            M::GameHello
        } else if let Some(r) = t.strip_prefix("AlK") {
            M::AccountAccepted { moderator: r == "1" }
        } else if let Some(r) = t.strip_prefix("AlE") {
            let mut cs = r.chars();
            let reason = cs.next().ok_or_else(|| ProtocolError::malformed(t, "no reason"))?;
            M::AccountRefused { reason, detail: cs.collect() }
        } else if let Some(r) = t.strip_prefix("AxK") {
            let mut parts = r.split('|');
            let subscription_ms = num(t, parts.next().unwrap_or(""), "subscription")?;
            let mut servers = Vec::new();
            for p in parts.filter(|p| !p.is_empty()) {
                let (s, n) = p.split_once(',').ok_or_else(|| ProtocolError::malformed(t, "server without comma"))?;
                servers.push((num(t, s, "server")?, num(t, n, "count")?));
            }
            M::AccountServers { subscription_ms, servers }
        } else if let Some(r) = t.strip_prefix("AYK") {
            let (end, ticket) = r.split_once(';').ok_or_else(|| ProtocolError::malformed(t, "no ticket"))?;
            let (host, port) =
                end.rsplit_once(':').ok_or_else(|| ProtocolError::malformed(t, "address without port"))?;
            M::GameAddress { host: host.to_owned(), port: num(t, port, "port")?, ticket: Ticket(ticket.to_owned()) }
        } else if let Some(r) = t.strip_prefix("AXE") {
            M::ServerRefused(r.to_owned())
        } else if let Some(r) = t.strip_prefix("AH") {
            let mut v = Vec::new();
            for p in r.split('|').filter(|p| !p.is_empty()) {
                let c: Vec<&str> = p.split(';').collect();
                if c.len() < 4 {
                    return Err(ProtocolError::malformed(t, "server with fewer than 4 fields"));
                }
                v.push(ServerStatus {
                    id: num(t, c[0], "server")?,
                    state: num(t, c[1], "state")?,
                    completeness: num(t, c[2], "completeness")?,
                    can_enter: c[3] == "1",
                });
            }
            M::ServerStatuses(v)
        } else if let Some(r) = t.strip_prefix("Ad") {
            M::Nickname(r.to_owned())
        } else if let Some(r) = t.strip_prefix("Ac") {
            M::Community(num(t, r, "community")?)
        } else if let Some(r) = t.strip_prefix("AQ") {
            M::SecretQuestion(r.to_owned())
        } else if let Some(r) = t.strip_prefix("Af") {
            M::Queue(r.split('|').map(str::to_owned).collect())
        } else if let Some(r) = t.strip_prefix("ATK") {
            M::TicketAccepted(r.to_owned())
        } else if t == "ATE" {
            M::TicketRefused
        } else if let Some(r) = t.strip_prefix("AF") {
            let mut list = Vec::new();
            for part in r.split(';').filter(|p| !p.is_empty()) {
                let (id, count) =
                    part.split_once(',').ok_or_else(|| ProtocolError::malformed(t, "AF entry without count"))?;
                list.push((ServerId(num(t, id, "server")?), num(t, count, "count")?));
            }
            M::FriendServers(list)
        } else if let Some(r) = t.strip_prefix("Ag1|") {
            let mut f = r.splitn(5, '|');
            let first = num(t, f.next().unwrap_or(""), "first")?;
            let title = f.next().unwrap_or("").to_owned();
            let text = f.next().unwrap_or("").to_owned();
            f.next();
            let mut gifts = Vec::new();
            for g in f.next().unwrap_or("").split(';').filter(|g| !g.is_empty()) {
                let c: Vec<&str> = g.splitn(5, '~').collect();
                if c.len() != 5 {
                    return Err(ProtocolError::malformed(t, "gift needs 5 fields"));
                }
                let hex = |x: &str| u32::from_str_radix(x, 16).map_err(|_| ProtocolError::malformed(t, "gift number"));
                gifts.push(GiftEntry { model: hex(c[1])?, quantity: hex(c[2])?, effects: c[4].to_owned() });
            }
            M::Gifts { first, title, text, gifts }
        } else if t == "AG" {
            M::GiftsDone
        } else if let Some(r) = t.strip_prefix("APK") {
            M::RandomName(r.to_owned())
        } else if let Some(r) = t.strip_prefix("HS") {
            M::SwitchToken(r.to_owned())
        } else if let Some(r) = t.strip_prefix("AV") {
            M::RegionalVersion(r.to_owned())
        } else if let Some(r) = t.strip_prefix("ALK") {
            read_list(t, r)?
        } else if t == "AAK" {
            M::CreationAccepted
        } else if let Some(r) = t.strip_prefix("AAE") {
            M::CreationRefused(match r {
                "a" => CreationRefusal::NameTaken,
                "f" => CreationRefusal::AccountFull,
                "F" => CreationRefusal::Failed,
                o => CreationRefusal::Other(o.to_owned()),
            })
        } else if let Some(r) = t.strip_prefix("ASK|") {
            read_selected(t, r)?
        } else if t == "ASE" {
            M::SelectionRefused
        } else if t == "ADE" {
            M::DeletionRefused
        } else if let Some(r) = t.strip_prefix("GCK|") {
            let (e, name) = r.split_once('|').ok_or_else(|| ProtocolError::malformed(t, "no name"))?;
            M::GameCreated { state: num(t, e, "state")?, name: name.to_owned() }
        } else if let Some(r) = t.strip_prefix("GDM|") {
            let c: Vec<&str> = r.split('|').collect();
            if c.len() < 3 {
                return Err(ProtocolError::malformed(t, "GDM needs map, date and key"));
            }
            M::MapData { map: num(t, c[0], "map")?, data: MapDate(c[1].to_owned()), key: MapKey(c[2].to_owned()) }
        } else if t == "GDK" {
            M::MapComplete
        } else if let Some(r) = t.strip_prefix("GAS") {
            M::ActionStarted(num(t, r, "fighter")?)
        } else if let Some(r) = t.strip_prefix("GAF") {
            let (n, id) = r.split_once('|').ok_or_else(|| ProtocolError::malformed(t, "GAF without fighter"))?;
            M::ActionFinishedBy { n: num(t, n, "number")?, id: num(t, id, "fighter")? }
        } else if let Some(r) = t.strip_prefix("GA") {
            read_action(t, r)?
        } else if let Some(r) = t.strip_prefix("GJK") {
            M::FightJoined(fight::read_join(t, r)?)
        } else if let Some(r) = t.strip_prefix("Gt") {
            let (leader, member) =
                r.split_once("|+").ok_or_else(|| ProtocolError::malformed(t, "Gt without a member"))?;
            let c: Vec<&str> = member.split(';').collect();
            if c.len() < 3 {
                return Err(ProtocolError::malformed(t, "Gt needs id, name and level"));
            }
            M::FightTeamMember {
                leader: num(t, leader, "leader")?,
                id: num(t, c[0], "fighter")?,
                name: c[1].to_owned(),
                level: num(t, c[2], "level")?,
            }
        } else if let Some(r) = t.strip_prefix("GP") {
            M::FightPlaces(fight::read_places(t, r)?)
        } else if let Some(r) = t.strip_prefix("GIC") {
            M::FightCells(fight::read_cell_changes(t, r)?)
        } else if let Some(r) = t.strip_prefix("GR").filter(|r| r.starts_with(['0', '1'])) {
            M::FighterReady { ready: r.starts_with('1'), id: num(t, &r[1..], "fighter")? }
        } else if t == "GS" {
            M::FightStarted
        } else if let Some(r) = t.strip_prefix("GTL") {
            M::TurnOrder(fight::read_ids(t, r)?)
        } else if let Some(r) = t.strip_prefix("GTS") {
            let c: Vec<&str> = r.split('|').collect();
            M::TurnStarted { id: num(t, c[0], "fighter")?, time_ms: num(t, c.get(1).unwrap_or(&"0"), "time")? }
        } else if let Some(r) = t.strip_prefix("GTF") {
            M::TurnFinished(num(t, r, "fighter")?)
        } else if let Some(r) = t.strip_prefix("GTR") {
            M::TurnReady(num(t, r, "fighter")?)
        } else if let Some(r) = t.strip_prefix("GTM") {
            M::FighterStates(fight::read_turn_states(t, r)?)
        } else if let Some(r) = t.strip_prefix("GE") {
            M::FightEnded { duration_ms: r.split('|').next().and_then(|x| x.parse().ok()), raw: r.to_owned() }
        } else if let Some(r) = t.strip_prefix("GM|") {
            M::MapActors(r.split('|').map(ActorChange::read).collect())
        } else if let Some(r) = t.strip_prefix("GDF") {
            let items: Option<Vec<InteractiveState>> =
                r.split('|').filter(|i| !i.is_empty()).map(InteractiveState::read).collect();
            match items {
                Some(v) if r.is_empty() || r.starts_with('|') => M::MapObjects(v),
                _ => M::Unknown(t.to_owned()),
            }
        } else if let Some(r) = t.strip_prefix("GDC") {
            let f: Vec<&str> = r.split(';').collect();
            match f.as_slice() {
                [cell, data, perm] if data.len() > 10 && !cell.is_empty() => match cell.parse::<u16>() {
                    Ok(cell) => M::CellChange { cell: CellId(cell), data: (*data).to_owned(), permanent: *perm == "1" },
                    Err(_) => M::Unknown(t.to_owned()),
                },
                _ => M::Unknown(t.to_owned()),
            }
        } else if t == "GDO" {
            M::NoGroundObjects
        } else if t.starts_with("<?xml") {
            M::Policy(t.to_owned())
        } else if let Some(r) = t.strip_prefix("GDO") {
            let mut cs = r.chars();
            let placed = match cs.next() {
                Some('+') => true,
                Some('-') => false,
                _ => return Ok(M::Unknown(t.to_owned())),
            };
            let mut c = cs.as_str().split(';');
            let cell = num(t, c.next().unwrap_or(""), "cell")?;
            M::GroundObject(GroundObject { placed, cell, rest: c.map(str::to_owned).collect() })
        } else if let Some(r) = t.strip_prefix("Gc+") {
            let mut parts = r.split('|');
            let head = parts.next().unwrap_or("");
            let (_, kind) = head.split_once(';').ok_or_else(|| ProtocolError::malformed(t, "Gc+ without kind"))?;
            let mut side = |name: &str| -> Result<FlagSide, ProtocolError> {
                let text = parts.next().ok_or_else(|| ProtocolError::malformed(t, name))?;
                let mut f = text.splitn(3, ';');
                Ok(FlagSide {
                    id: num(t, f.next().unwrap_or(""), "flag side")?,
                    cell: num(t, f.next().unwrap_or(""), "flag cell")?,
                    look: f.next().unwrap_or("").to_owned(),
                })
            };
            M::FightFlag {
                kind: num(t, kind, "flag kind")?,
                chief: side("Gc+ without chief")?,
                other: side("Gc+ without other")?,
            }
        } else if let Some(r) = t.strip_prefix("Gc-") {
            M::FightFlagGone(num(t, r, "chief")?)
        } else if let Some(r) = t.strip_prefix("fC") {
            M::FightsOnMap(num(t, r, "fights")?)
        } else if t == "GV" {
            M::FightLeft
        } else if let Some(r) = t.strip_prefix("fL") {
            let v: Option<Vec<FightListing>> = r.split('|').filter(|e| !e.is_empty()).map(FightListing::read).collect();
            M::FightList(v.ok_or_else(|| ProtocolError::malformed(t, "fight list entry is not id;start;team;team"))?)
        } else if let Some(r) = t.strip_prefix("fD") {
            M::FightDetails(
                FightDetails::read(r)
                    .ok_or_else(|| ProtocolError::malformed(t, "fight details are not id|team|team"))?,
            )
        } else if let Some(r) = t.strip_prefix("Go").filter(|r| r.starts_with(['+', '-'])) {
            let mut c = r.chars();
            let on = c.next() == Some('+');
            let option = c.next().filter(|o| matches!(o, 'A' | 'P' | 'H' | 'S'));
            let option = option.ok_or_else(|| ProtocolError::malformed(t, "unknown fight option"))?;
            M::FightOption { on, option, owner: num(t, c.as_str(), "owner")? }
        } else if let Some(r) = t.strip_prefix("As") {
            M::Stats(Stats::read(r))
        } else if let Some(r) = t.strip_prefix("Ow") {
            let (u, m) = r.split_once('|').ok_or_else(|| ProtocolError::malformed(t, "Ow without maximum"))?;
            M::Pods { used: num(t, u, "used")?, max: num(t, m, "max")? }
        } else if let Some(r) =
            t.strip_prefix("SL").filter(|r| r.is_empty() || r.starts_with(|c: char| c.is_ascii_digit()))
        {
            let v: Option<Vec<LearnedSpell>> = r.split(';').filter(|i| !i.is_empty()).map(LearnedSpell::read).collect();
            M::Spells(v.ok_or_else(|| ProtocolError::malformed(t, "spell without id~level"))?)
        } else if let Some(m) = Self::read_character(t) {
            m
        } else if let Some(r) = t.strip_prefix("cMK") {
            M::Chat(ChatMessage::read(r).ok_or_else(|| ProtocolError::malformed(t, "chat without id, name or text"))?)
        } else if let Some(name) = t.strip_prefix("cMEf") {
            M::WhisperRefused(name.to_owned())
        } else if t == "BN" {
            M::Nothing
        } else if let Some(r) = t.strip_prefix("BD") {
            let mut p = r.split('|');
            let mut n = || p.next().and_then(|x| x.parse::<u32>().ok());
            match (n(), n(), n()) {
                (Some(year), Some(month), Some(day)) => M::ServerDate { year, month, day },
                _ => return Err(ProtocolError::malformed(t, "BD without year|month|day")),
            }
        } else if let Some(r) = t.strip_prefix("BT") {
            M::ServerTime(num(t, r, "time")?)
        } else if let Some(r) = t.strip_prefix("BWK") {
            let mut p = r.splitn(4, '|');
            match (p.next(), p.next(), p.next(), p.next().and_then(|a| a.parse().ok())) {
                (Some(nickname), Some(_), Some(name), Some(area)) => {
                    M::WhoIsAnswer { nickname: nickname.to_owned(), name: name.to_owned(), area }
                }
                _ => return Err(ProtocolError::malformed(t, "BWK without nickname|1|name|area")),
            }
        } else if let Some(r) = t.strip_prefix("cS").filter(|r| r.contains('|')) {
            let (actor, smiley) = r.split_once('|').unwrap_or_default();
            M::SmileyShown { actor: num(t, actor, "actor")?, smiley: num(t, smiley, "smiley")? }
        } else if let Some(r) = t.strip_prefix("AR") {
            M::AccountRights(r.to_owned())
        } else if let Some(r) = t.strip_prefix("IO") {
            let (player, rest) = r.split_once('|').ok_or_else(|| ProtocolError::malformed(t, "IO without |"))?;
            let made = match rest.chars().next() {
                Some('+') => true,
                Some('-') => false,
                _ => return Err(ProtocolError::malformed(t, "IO needs + or -")),
            };
            M::CraftIcon { player: num(t, player, "player")?, model: num(t, &rest[1..], "model")?, made }
        } else if let Some(r) = t.strip_prefix("IC") {
            let (x, y) = r.split_once('|').ok_or_else(|| ProtocolError::malformed(t, "IC without |"))?;
            M::Compass(if x.is_empty() { None } else { Some((num(t, x, "x")?, num(t, y, "y")?)) })
        } else if let Some(r) = t.strip_prefix("OS-") {
            M::ItemSet { set: num(t, r, "set")?, worn: None }
        } else if let Some(r) = t.strip_prefix("OS+") {
            let mut f = r.splitn(3, '|');
            let set = num(t, f.next().unwrap_or(""), "set")?;
            let worn = f
                .next()
                .unwrap_or("")
                .split(';')
                .filter(|x| !x.is_empty())
                .map(|x| num(t, x, "item"))
                .collect::<Result<Vec<u32>, _>>()?;
            M::ItemSet { set, worn: Some((worn, f.next().unwrap_or("").to_owned())) }
        } else if let Some(r) = t.strip_prefix("BAT") {
            let kind = r
                .chars()
                .next()
                .and_then(|c| c.to_digit(10))
                .ok_or_else(|| ProtocolError::malformed(t, "BAT without kind"))?;
            M::AdminOutput { kind: kind as u8, rest: r[1..].to_owned() }
        } else if let Some(r) = t.strip_prefix("AN") {
            M::LevelUp(num(t, r, "level")?)
        } else if t == "FO+" || t == "FO-" {
            M::FriendNotices(t == "FO+")
        } else if let Some(r) = t.strip_prefix("Rx") {
            M::MountExperienceShare(num(t, r, "share")?)
        } else if let Some(r) = t.strip_prefix("Re+") {
            M::MountEquipped(r.to_owned())
        } else if t == "Re-" {
            M::MountOff
        } else if t == "ReEr" {
            M::MountError
        } else if let Some(r) = t.strip_prefix("Rn") {
            M::MountName(r.to_owned())
        } else if t == "Rr+" || t == "Rr-" {
            M::MountRiding(t == "Rr+")
        } else if let Some(r) = t.strip_prefix("Rd") {
            M::MountDescription(r.to_owned())
        } else if let Some(r) = t.strip_prefix("Rp") {
            M::PaddockNotice(r.to_owned())
        } else if let Some(r) = t.strip_prefix("ZS") {
            M::AlignmentSide(num(t, r, "side")?)
        } else if let Some(r) = t.strip_prefix("ZC") {
            M::AlignmentChanged(num(t, r, "side")?)
        } else if let Some(r) = t.strip_prefix("GIP") {
            M::WingsCost(num(t, r, "honor")?)
        } else if let Some(r) = t.strip_prefix("Cb") {
            let (world, area) =
                r.split_once(';').ok_or_else(|| ProtocolError::malformed(t, "Cb without world;area"))?;
            M::ConquestBalance { world: percent(t, world)?, area: percent(t, area)? }
        } else if let Some(r) = t.strip_prefix("CB") {
            let mut groups = r.split(';');
            let mut first = || match groups.next() {
                Some(group) => percent(t, group.split(',').next().unwrap_or_default()),
                None => Err(ProtocolError::malformed(t, "CB without three groups")),
            };
            let world = first()?;
            let rank = first()?;
            M::ConquestBonus { world, rank }
        } else if let Some(r) = t.strip_prefix("CW") {
            M::ConquestWorld(r.to_owned())
        } else if let Some(r) = t.strip_prefix("Wp") {
            M::PrismMenu(r.to_owned())
        } else if let Some(r) = t.strip_prefix("CIJ") {
            M::PrismState(r.to_owned())
        } else if let Some(r) = t.strip_prefix('C').filter(|r| r.starts_with(['A', 'S', 'D', 'p', 'P'])) {
            M::PrismNotice(r.to_owned())
        } else if let Some(r) = t.strip_prefix("al|") {
            let pairs: Option<Vec<(u32, i32)>> = r
                .split('|')
                .filter(|x| !x.is_empty())
                .map(|x| {
                    let (a, b) = x.split_once(';')?;
                    Some((a.parse().ok()?, b.parse().ok()?))
                })
                .collect();
            M::SubareaSides(pairs.ok_or_else(|| ProtocolError::malformed(t, "subarea without side"))?)
        } else if let Some(r) = t.strip_prefix("am") {
            let c: Vec<&str> = r.split('|').collect();
            let field = |i: usize| c.get(i).copied().unwrap_or("");
            M::SubareaSide {
                subarea: num(t, field(0), "subarea")?,
                side: num(t, field(1), "side")?,
                n: num(t, field(2), "n")?,
            }
        } else if let Some(r) = t.strip_prefix("aM") {
            let c: Vec<&str> = r.split('|').collect();
            let field = |i: usize| c.get(i).copied().unwrap_or("");
            M::AreaSide { area: num(t, field(0), "area")?, side: num(t, field(1), "side")? }
        } else if let Some(r) = t.strip_prefix("GIE") {
            let mut c = r.split(';');
            let effect = num(t, c.next().unwrap_or(""), "effect")?;
            let fighter = num(t, c.next().unwrap_or(""), "fighter")?;
            M::FighterEffect { effect, fighter, fields: c.map(str::to_owned).collect() }
        } else if let Some(r) = t.strip_prefix("GX") {
            let (c, a) = r.split_once('|').ok_or_else(|| ProtocolError::malformed(t, "GX without actor"))?;
            let clip = if c == "-" { None } else { Some(num(t, c, "clip")?) };
            M::NpcExtraClip { clip, actor: num(t, a, "actor")? }
        } else if let Some(r) = t.strip_prefix("Gf") {
            let (f, c) = r.split_once('|').ok_or_else(|| ProtocolError::malformed(t, "Gf without cell"))?;
            M::FighterPointed { fighter: num(t, f, "fighter")?, cell: num(t, c, "cell")? }
        } else if let Some(r) = t.strip_prefix("GdOK") {
            M::ChallengeResult { challenge: num(t, r, "challenge")?, met: true }
        } else if let Some(r) = t.strip_prefix("GdKO") {
            M::ChallengeResult { challenge: num(t, r, "challenge")?, met: false }
        } else if let Some(r) = t.strip_prefix("Gd") {
            let (c, rest) = r.split_once(';').unwrap_or((r, ""));
            M::ChallengeShown { challenge: num(t, c, "challenge")?, rest: rest.to_owned() }
        } else if let Some(r) = t.strip_prefix("cs") {
            M::ServerNotice(r.to_owned())
        } else if let Some(r) = t.strip_prefix("ILS") {
            M::LifeRegenInterval(num(t, r, "interval")?)
        } else if let Some(r) = t.strip_prefix("ILF") {
            M::LifeRegained(num(t, r, "life")?)
        } else if let Some(r) = t.strip_prefix("cC+") {
            M::ChatChannels { on: true, channels: r.to_owned() }
        } else if let Some(r) = t.strip_prefix("cC-") {
            M::ChatChannels { on: false, channels: r.to_owned() }
        } else if let Some(r) = t.strip_prefix("Wc") {
            M::ZaapiList(r.to_owned())
        } else if let Some((id, date)) = t.strip_prefix("dCK").and_then(|r| r.split_once('_')) {
            M::DocumentOpen {
                id: id.parse().map_err(|_| ProtocolError::malformed(t, "dCK without id"))?,
                date: date.to_owned(),
            }
        } else if let Some((id, date)) = t.strip_prefix("TC").and_then(|r| r.split_once('|')) {
            M::TutorialStart {
                id: id.parse().map_err(|_| ProtocolError::malformed(t, "TC without id"))?,
                date: date.to_owned(),
            }
        } else if t == "dV" {
            M::DocumentClosed
        } else if t == "Wv" {
            M::ZaapiClosed
        } else if t == "Ww" {
            M::PrismClosed
        } else if let Some(r) = t.strip_prefix("WC") {
            M::ZaapList(r.to_owned())
        } else if t == "WV" {
            M::ZaapClosed
        } else if t == "WUE" {
            M::ZaapRefused
        } else if let Some(r) = t.strip_prefix("Im") {
            match r.split_once(';') {
                Some((c, p)) => M::Info { code: c.to_owned(), params: Some(p.to_owned()) },
                None => M::Info { code: r.to_owned(), params: None },
            }
        } else {
            M::Unknown(t.to_owned())
        };
        Ok(m)
    }

    /// Parses and, if the content is malformed, returns it as unknown (never fails).
    pub fn read_or_raw(t: &str) -> Self {
        Self::read(t).unwrap_or_else(|_| ServerMessage::Unknown(t.to_owned()))
    }

    pub fn write(&self) -> String {
        use ServerMessage as M;
        match self {
            M::LoginKey(k) => format!("HC{k}"),
            M::AccountAccepted { moderator } => format!("AlK{}", u8::from(*moderator)),
            M::AccountRefused { reason, detail } => format!("AlE{reason}{detail}"),
            M::Nickname(a) => format!("Ad{a}"),
            M::Community(c) => format!("Ac{c}"),
            M::ServerStatuses(v) => {
                let items: Vec<String> = v
                    .iter()
                    .map(|s| format!("{};{};{};{}", s.id, s.state, s.completeness, u8::from(s.can_enter)))
                    .collect();
                format!("AH{}", items.join("|"))
            }
            M::SecretQuestion(p) => format!("AQ{p}"),
            M::Queue(c) => format!("Af{}", c.join("|")),
            M::AccountServers { subscription_ms, servers } => {
                let mut s = format!("AxK{subscription_ms}");
                for (id, n) in servers {
                    s.push_str(&format!("|{id},{n}"));
                }
                s
            }
            M::GameAddress { host, port, ticket } => format!("AYK{host}:{port};{}", ticket.0),
            M::ServerRefused(m) => format!("AXE{m}"),
            M::GameHello => "HG".to_owned(),
            M::TicketAccepted(r) => format!("ATK{r}"),
            M::TicketRefused => "ATE".to_owned(),
            M::FriendServers(list) => {
                let mut s = String::from("AF");
                for (id, count) in list {
                    s.push_str(&format!("{id},{count};"));
                }
                s
            }
            M::Gifts { first, title, text, gifts } => {
                let list: Vec<String> =
                    gifts.iter().map(|g| format!("1~{:x}~{:x}~~{}", g.model, g.quantity, g.effects)).collect();
                format!("Ag1|{first}|{title}|{text}|DOFUS|{}", list.join(";"))
            }
            M::GiftsDone => "AG".to_owned(),
            M::RandomName(n) => format!("APK{n}"),
            M::SwitchToken(t) => format!("HS{t}"),
            M::RegionalVersion(v) => format!("AV{v}"),
            M::CharacterList { subscription_ms, characters } => {
                let mut s = format!("ALK{subscription_ms}|{}", characters.len());
                for p in characters {
                    s.push_str(&format!(
                        "|{};{};{};{};{};{};{};{};{};{}",
                        p.id,
                        p.name,
                        p.level,
                        p.sprite,
                        p.colors[0].hexadecimal(),
                        p.colors[1].hexadecimal(),
                        p.colors[2].hexadecimal(),
                        p.equipment,
                        u8::from(p.merchant),
                        p.server
                    ));
                    for r in &p.rest {
                        s.push(';');
                        s.push_str(r);
                    }
                }
                s
            }
            M::CreationAccepted => "AAK".to_owned(),
            M::CreationRefused(r) => format!(
                "AAE{}",
                match r {
                    CreationRefusal::NameTaken => "a",
                    CreationRefusal::AccountFull => "f",
                    CreationRefusal::Failed => "F",
                    CreationRefusal::Other(o) => o,
                }
            ),
            M::SelectedCharacter(p) => format!(
                "ASK|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
                p.id,
                p.name,
                p.level,
                p.breed,
                p.gender,
                p.sprite,
                p.colors[0].hexadecimal(),
                p.colors[1].hexadecimal(),
                p.colors[2].hexadecimal(),
                p.inventory
            ),
            M::SelectionRefused => "ASE".to_owned(),
            M::DeletionRefused => "ADE".to_owned(),
            M::GameCreated { state, name } => format!("GCK|{state}|{name}"),
            M::MapData { map, data, key } => format!("GDM|{map}|{}|{}", data.0, key.0),
            M::MapComplete => "GDK".to_owned(),
            M::Movement { action, actor, path } => format!("GA{action};1;{actor};{path}"),
            M::ActionRefused => "GA;0".to_owned(),
            M::FightBuff(packet) => packet.write(),
            M::GameAction { action, kind, fields } => {
                let mut s = format!("GA{};{kind}", action.map(|a| a.to_string()).unwrap_or_default());
                for c in fields {
                    s.push(';');
                    s.push_str(c);
                }
                s
            }
            M::MapActors(v) => {
                let items: Vec<String> = v.iter().map(ActorChange::write).collect();
                format!("GM|{}", items.join("|"))
            }
            M::MapObjects(v) => {
                let mut s = "GDF".to_owned();
                for o in v {
                    s.push('|');
                    s.push_str(&o.write());
                }
                s
            }
            M::CellChange { cell, data, permanent } => format!("GDC{};{data};{}", cell.0, u8::from(*permanent)),
            M::GroundObject(o) => {
                let mut s = format!("GDO{}{}", if o.placed { '+' } else { '-' }, o.cell);
                for r in &o.rest {
                    s.push(';');
                    s.push_str(r);
                }
                s
            }
            M::FightsOnMap(n) => format!("fC{n}"),
            M::FightFlag { kind, chief, other } => format!(
                "Gc+{};{kind}|{};{};{}|{};{};{}",
                chief.id, chief.id, chief.cell, chief.look, other.id, other.cell, other.look
            ),
            M::FightFlagGone(chief) => format!("Gc-{chief}"),
            M::FightLeft => "GV".to_owned(),
            M::FightList(list) => format!("fL{}", list.iter().map(FightListing::write).collect::<Vec<_>>().join("|")),
            M::FightDetails(d) => format!("fD{}", d.write()),
            M::FightOption { on, option, owner } => format!("Go{}{option}{owner}", if *on { '+' } else { '-' }),
            M::FightJoined(j) => fight::write_join(j),
            M::FightPlaces(p) => fight::write_places(p),
            M::FightCells(v) => fight::write_cell_changes(v),
            M::FighterReady { ready, id } => format!("GR{}{id}", u8::from(*ready)),
            M::FightStarted => "GS".into(),
            M::TurnOrder(v) => v.iter().fold(String::from("GTL"), |s, i| s + "|" + &i.to_string()),
            M::TurnStarted { id, time_ms } => format!("GTS{id}|{time_ms}"),
            M::TurnFinished(id) => format!("GTF{id}"),
            M::FightTeamMember { leader, id, name, level } => format!("Gt{leader}|+{id};{name};{level}"),
            M::TurnReady(id) => format!("GTR{id}"),
            M::FighterStates(v) => fight::write_turn_states(v),
            M::ActionStarted(id) => format!("GAS{id}"),
            M::ActionFinishedBy { n, id } => format!("GAF{n}|{id}"),
            M::FightEnded { raw, .. } => format!("GE{raw}"),
            M::Stats(a) => format!("As{}", a.write()),
            M::Pods { used, max } => format!("Ow{used}|{max}"),
            M::Spells(v) => {
                let items: Vec<String> = v.iter().map(LearnedSpell::write).collect();
                format!("SL{}", items.join(";"))
            }
            M::Chat(c) => c.write(),
            M::WhisperRefused(name) => format!("cMEf{name}"),
            M::Nothing => "BN".to_owned(),
            M::ServerDate { year, month, day } => format!("BD{year}|{month}|{day}"),
            M::ServerTime(ms) => format!("BT{ms}"),
            M::WhoIsAnswer { nickname, name, area } => format!("BWK{nickname}|1|{name}|{area}"),
            M::SmileyShown { actor, smiley } => format!("cS{actor}|{smiley}"),
            M::NoGroundObjects => "GDO".to_owned(),
            M::ServerNotice(x) => format!("cs{x}"),
            M::LifeRegenInterval(ms) => format!("ILS{ms}"),
            M::LifeRegained(n) => format!("ILF{n}"),
            M::ChatChannels { on, channels } => format!("cC{}{channels}", if *on { '+' } else { '-' }),
            M::Policy(x) => x.clone(),
            M::AccountRights(r) => format!("AR{r}"),
            M::LevelUp(l) => format!("AN{l}"),
            M::AdminOutput { kind, rest } => format!("BAT{kind}{rest}"),
            M::CraftIcon { player, model, made } => format!("IO{player}|{}{model}", if *made { '+' } else { '-' }),
            M::Compass(None) => "IC|".to_owned(),
            M::Compass(Some((x, y))) => format!("IC{x}|{y}"),
            M::ItemSet { set, worn: None } => format!("OS-{set}"),
            M::ItemSet { set, worn: Some((items, effects)) } => {
                let items: Vec<String> = items.iter().map(u32::to_string).collect();
                format!("OS+{set}|{}|{effects}", items.join(";"))
            }
            M::FriendNotices(on) => format!("FO{}", if *on { '+' } else { '-' }),
            M::MountExperienceShare(n) => format!("Rx{n}"),
            M::MountEquipped(m) => format!("Re+{m}"),
            M::MountOff => "Re-".to_owned(),
            M::MountError => "ReEr".to_owned(),
            M::MountName(n) => format!("Rn{n}"),
            M::MountRiding(on) => format!("Rr{}", if *on { '+' } else { '-' }),
            M::MountDescription(m) => format!("Rd{m}"),
            M::PaddockNotice(p) => format!("Rp{p}"),
            M::AlignmentSide(s) => format!("ZS{s}"),
            M::AlignmentChanged(s) => format!("ZC{s}"),
            M::WingsCost(honor) => format!("GIP{honor}"),
            M::ConquestBalance { world, area } => format!("Cb{world};{area}"),
            M::ConquestBonus { world, rank } => {
                format!("CB{world},{world},{world};{rank},{rank},{rank};{world},{world},{world}")
            }
            M::ConquestWorld(text) => format!("CW{text}"),
            M::PrismState(text) => format!("CIJ{text}"),
            M::PrismMenu(text) => format!("Wp{text}"),
            M::PrismNotice(text) => format!("C{text}"),
            M::SubareaSides(v) => {
                format!("al|{}", v.iter().map(|(a, s)| format!("{a};{s}")).collect::<Vec<_>>().join("|"))
            }
            M::SubareaSide { subarea, side, n } => format!("am{subarea}|{side}|{n}"),
            M::AreaSide { area, side } => format!("aM{area}|{side}"),
            M::FighterEffect { effect, fighter, fields } => {
                let mut s = format!("GIE{effect};{fighter}");
                for f in fields {
                    s.push(';');
                    s.push_str(f);
                }
                s
            }
            M::ChallengeShown { challenge, rest } if rest.is_empty() => format!("Gd{challenge}"),
            M::ChallengeShown { challenge, rest } => format!("Gd{challenge};{rest}"),
            M::FighterPointed { fighter, cell } => format!("Gf{fighter}|{cell}"),
            M::NpcExtraClip { clip, actor } => {
                format!("GX{}|{actor}", clip.map_or_else(|| "-".to_owned(), |c| c.to_string()))
            }
            M::ChallengeResult { challenge, met } => format!("Gd{}{challenge}", if *met { "OK" } else { "KO" }),
            M::DocumentOpen { id, date } => format!("dCK{id}_{date}"),
            M::DocumentClosed => "dV".to_owned(),
            M::TutorialStart { id, date } => format!("TC{id}|{date}"),
            M::ZaapList(list) => format!("WC{list}"),
            M::ZaapClosed => "WV".to_owned(),
            M::ZaapRefused => "WUE".to_owned(),
            M::ZaapiList(list) => format!("Wc{list}"),
            M::ZaapiClosed => "Wv".to_owned(),
            M::PrismClosed => "Ww".to_owned(),
            M::ExchangeAsked { from, to, kind } => format!("ERK{from}|{to}|{kind}"),
            M::TradeItem { mine, item } => format!("E{}KO{}", if *mine { 'M' } else { 'm' }, item.write()),
            M::TradeKamas { mine, kamas } => format!("E{}KG{kamas}", if *mine { 'M' } else { 'm' }),
            M::TradeReady { ready, player } => format!("EK{}{player}", u8::from(*ready)),
            M::GuildJoined { name, rest } => format!("gS{name}|{rest}"),
            M::GuildGeneral { valid, level, experience: (a, b, c) } => {
                format!("gIG{}|{level}|{a}|{b}|{c}", u8::from(*valid))
            }
            M::GuildMembers(v) => format!("gIM+{}", v.iter().map(GuildMember::write).collect::<Vec<_>>().join("|")),
            M::GuildInviteSent(name) => format!("gJR{name}"),
            M::GuildInvited { inviter, name, guild } => format!("gJr{inviter}|{name}|{guild}"),
            M::GuildInviteAccepted(d) => format!("gJK{d}"),
            M::GuildInviteRefused(r) => format!("gJE{r}"),
            M::GuildKicked { by, who } if who.is_empty() => format!("gKK{by}"),
            M::GuildKicked { by, who } => format!("gKK{by}|{who}"),
            M::GuildPanelOpen => "gn".to_owned(),
            M::GuildCreateAnswer(answer) => format!("gC{answer}"),
            M::GuildPanelClose => "gV".to_owned(),
            M::GuildBoosts(panel) => format!("gIB{panel}"),
            M::GuildCollectors(list) => format!("gITM{list}"),
            M::GuildCollectorNotice(text) => format!("gT{text}"),
            M::House(text) => format!("h{text}"),
            M::Code(text) => format!("K{text}"),
            M::GuildHouses(list) => format!("gIH{list}"),
            M::GuildPaddocks(list) => format!("gIE{list}"),
            M::GuildCollectorAttackers(text) => format!("gITp{text}"),
            M::GuildCollectorDefenders(text) => format!("gITP{text}"),
            M::GuildCollectorAlert(text) => format!("gA{text}"),
            M::GuildKickRefused(r) => format!("gKE{r}"),
            M::EmoteUsed { actor, emote } => format!("eUK{actor}|{emote}"),
            M::Turned { actor, direction } => format!("eD{actor}|{direction}"),
            M::EmoteList { mask, rest } if *mask >= 1 << 31 && *mask <= u64::from(u32::MAX) => {
                format!("eL{}|{rest}", *mask as u32 as i32)
            }
            M::EmoteList { mask, rest } => format!("eL{mask}|{rest}"),
            M::PartyInvited { from, to } => format!("PIK{from}|{to}"),
            M::PartyInviteRefused(r) => format!("PIE{r}"),
            M::PartyInviteClosed => "PR".to_owned(),
            M::PartyCreated(leader) => format!("PCK{leader}"),
            M::PartyLeader(id) => format!("PL{id}"),
            M::PartyMemberLeft(id) => format!("PM-{id}"),
            M::PartyMembers { joined, members } => {
                let list: Vec<String> = members.iter().map(PartyMember::write).collect();
                format!("PM{}{}", if *joined { '+' } else { '~' }, list.join("|"))
            }
            M::PartyLeft(who) => format!("PV{who}"),
            M::PartyFollowing(Some(id)) => format!("PF+{id}"),
            M::PartyFollowing(None) => "PF-".to_owned(),
            M::FriendList { enemy, entries } => {
                let list: String = entries.iter().map(|e| format!("|{}", e.write())).collect();
                format!("{}L{list}", if *enemy { 'i' } else { 'F' })
            }
            M::FriendAdded { enemy, entry } => format!("{}AK{}", if *enemy { 'i' } else { 'F' }, entry.write()),
            M::FriendAddRefused { enemy, reason } => format!("{}AE{reason}", if *enemy { 'i' } else { 'F' }),
            M::FriendRemoved { enemy } => (if *enemy { "iDK" } else { "FDK" }).to_owned(),
            M::FriendRemoveRefused { enemy } => (if *enemy { "iDEf" } else { "FDEf" }).to_owned(),
            M::JobSkills(v) => format!("JS|{}", v.iter().map(JobSkills::write).collect::<Vec<_>>().join("|")),
            M::JobProgress(v) => format!("JX|{}", v.iter().map(JobProgress::write).collect::<Vec<_>>().join("|")),
            M::JobLevelUp { job, level } => format!("JN{job}|{level}"),
            M::BankContents { items, kamas } => {
                let list: String = items.iter().map(|i| format!("O{};", i.write())).collect();
                if *kamas != 0 {
                    format!("EL{list}G{kamas}")
                } else {
                    format!("EL{list}")
                }
            }
            M::BankItem(i) => format!("EsKO{}", i.write()),
            M::BankKamas(k) => format!("EsKG{k}"),
            M::QuestList(v) => format!("QL+{}", v.iter().map(QuestEntry::write).collect::<Vec<_>>().join("|")),
            M::QuestStatus(q) => format!("QS{}", q.write()),
            M::ExchangeStarted { kind, target: Some(x) } => format!("ECK{kind}|{x}"),
            M::ExchangeStarted { kind, target: None } => format!("ECK{kind}"),
            M::StableOpened(t) => format!("ECK16|{t}"),
            M::StableEntry { kind, text } => format!("Ee{kind}{text}"),
            M::PenEntry { kind, text } => format!("Ef{kind}{text}"),
            M::MountPanelClosed => "Rv".to_owned(),
            M::CraftStarted { kind, slots, skill } => format!("ECK{kind}|{slots};{skill}"),
            M::CraftResult(r) => format!("Ec{}", r.write()),
            M::MarketOpened { kind, info } => format!("ECK{kind}|{info}"),
            M::MarketCategory { category, models } => {
                format!("EHL{category}|{}", models.iter().map(u32::to_string).collect::<Vec<_>>().join(";"))
            }
            M::MarketLines { model, lines } => {
                format!("EHl{model}|{}", lines.iter().map(MarketLine::write_entry).collect::<Vec<_>>().join("|"))
            }
            M::MarketLineAdd(l) => format!("EHm+{}", l.write_add()),
            M::MarketLineDel(line) => format!("EHm-{line}"),
            M::MarketAverage { model, price } => format!("EHP{model}|{price}"),
            M::MarketSearch(found) => if *found { "EHSK" } else { "EHS" }.to_owned(),
            M::MarketMine(v) => {
                format!("EL{}", v.iter().map(MarketListingEntry::write_list).collect::<Vec<_>>().join("|"))
            }
            M::MarketMoved { add, text } => format!("EmK{}{text}", if *add { '+' } else { '-' }),
            M::ExchangeRefused(r) => format!("ERE{r}"),
            M::ShopOffers(v) => format!("EL{}", v.iter().map(ShopOffer::write).collect::<Vec<_>>().join("|")),
            M::StoreList(v) => format!("EL{}", v.iter().map(StoreLine::write).collect::<Vec<_>>().join("|")),
            M::MerchantTax(tax) => format!("Eq1|1|{tax}"),
            M::PublicMode(t) => format!("EW{t}"),
            M::BookJob(t) => format!("Ej{t}"),
            M::BookEntry(t) => format!("EJ{t}"),
            M::ShortcutAdded { place, model, effects } => format!("OrA{place};{model};{effects}"),
            M::ShortcutRemoved(place) => format!("OrR{place}"),
            M::BuyAccepted => "EBK".to_owned(),
            M::BuyRefused => "EBE".to_owned(),
            M::SellAccepted => "ESK".to_owned(),
            M::SellRefused => "ESE".to_owned(),
            M::ExchangeEnded(d) => format!("EV{d}"),
            M::DialogStarted(id) => format!("DCK{id}"),
            M::DialogRefused => "DCE".to_owned(),
            M::DialogEnded => "DV".to_owned(),
            M::DialogQuestion { question, params, answers } => {
                let mut t = format!("DQ{question}");
                if !params.is_empty() {
                    t.push(';');
                    t.push_str(&params.join(","));
                }
                if !answers.is_empty() {
                    t.push('|');
                    t.push_str(&answers.iter().map(u32::to_string).collect::<Vec<_>>().join(";"));
                }
                t
            }
            M::SpellUpgraded { spell, level } => format!("SUK{spell}~{level}"),
            M::SpellUpgradeRefused => "SUE".to_owned(),
            M::SpellMoved { spell, position } => format!("SM{spell}|{position}"),
            M::ItemsAdded(v) => format!("OAKO{}", CarriedItem::write_list(v)),
            M::ItemsChanged(v) => format!("OCO{}", CarriedItem::write_list(v)),
            M::ItemRemoved(id) => format!("OR{id}"),
            M::QuantityGained { actor, quantity } => format!("IQ{actor}|{quantity}"),
            M::ItemQuantity { id, quantity } => format!("OQ{id}|{quantity}"),
            M::ItemMoved { id, position } => {
                format!("OM{id}|{}", position.map(|p| p.to_string()).unwrap_or_default())
            }
            M::PublicCraftsman { on, job, rest } => format!("EW{}{job}|{rest}", if *on { '+' } else { '-' }),
            M::JobOptions { position, options, slots } => format!("JO{position}|{options}|{slots}"),
            M::JobForgotten(job) => format!("JR{job}"),
            M::JobTool(None) => "OT".to_owned(),
            M::JobTool(Some(job)) => format!("OT{job}"),
            M::ActorAccessories { actor, accessories } => format!("Oa{actor}|{accessories}"),
            M::ItemDestroyRefused => "OdE".to_owned(),
            M::Dead => "M112".to_owned(),
            M::PhoenixList(list) => format!("IH{list}"),
            M::BankCostRefused(cost) => format!("M110|{cost}"),
            M::Info { code, params } => match params {
                Some(p) => format!("Im{code};{p}"),
                None => format!("Im{code}"),
            },
            M::Unknown(t) => t.clone(),
        }
    }
}

fn read_list(t: &str, r: &str) -> Result<ServerMessage, ProtocolError> {
    let mut parts = r.split('|');
    let subscription_ms = num(t, parts.next().unwrap_or(""), "subscription")?;
    let count: usize = num(t, parts.next().unwrap_or(""), "count")?;
    let mut characters = Vec::new();
    for p in parts.filter(|p| !p.is_empty()) {
        let c: Vec<&str> = p.split(';').collect();
        if c.len() < 10 {
            return Err(ProtocolError::malformed(t, "character with fewer than 10 fields"));
        }
        characters.push(CharacterSummary {
            id: num(t, c[0], "id")?,
            name: c[1].to_owned(),
            level: num(t, c[2], "level")?,
            sprite: num(t, c[3], "sprite")?,
            colors: hex_colors(t, &c[4..7])?,
            equipment: c[7].to_owned(),
            merchant: c[8] == "1",
            server: num(t, c[9], "server")?,
            rest: c[10..].iter().map(|s| (*s).to_owned()).collect(),
        });
    }
    if characters.len() != count {
        return Err(ProtocolError::malformed(t, "the count does not match the list"));
    }
    Ok(ServerMessage::CharacterList { subscription_ms, characters })
}

fn read_selected(t: &str, r: &str) -> Result<ServerMessage, ProtocolError> {
    let c: Vec<&str> = r.splitn(10, '|').collect();
    if c.len() < 9 {
        return Err(ProtocolError::malformed(t, "ASK with fewer than 9 fields"));
    }
    Ok(ServerMessage::SelectedCharacter(SelectedCharacter {
        id: num(t, c[0], "id")?,
        name: c[1].to_owned(),
        level: num(t, c[2], "level")?,
        breed: num(t, c[3], "breed")?,
        gender: num(t, c[4], "gender")?,
        sprite: num(t, c[5], "sprite")?,
        colors: hex_colors(t, &c[6..9])?,
        inventory: c.get(9).map(|s| (*s).to_owned()).unwrap_or_default(),
    }))
}

fn read_action(t: &str, r: &str) -> Result<ServerMessage, ProtocolError> {
    // r = "<optional action>;<kind>;<fields...>"
    let mut c = r.split(';');
    let action_text = c.next().unwrap_or("");
    let action = if action_text.is_empty() {
        None
    } else {
        match action_text.parse::<u32>() {
            Ok(a) => Some(a),
            // GAS, GAF and other fight ones: not typed yet
            Err(_) => return Ok(ServerMessage::Unknown(t.to_owned())),
        }
    };
    let kind: i32 = match c.next() {
        Some(x) => num(t, x, "kind")?,
        None => return Ok(ServerMessage::Unknown(t.to_owned())),
    };
    let fields: Vec<String> = c.map(str::to_owned).collect();
    if action.is_none() && kind == 0 && fields.is_empty() {
        return Ok(ServerMessage::ActionRefused);
    }
    if let (Some(action), 1, [actor, path]) = (action, kind, fields.as_slice()) {
        return Ok(ServerMessage::Movement { action, actor: num(t, actor, "actor")?, path: MovePath::read(path)? });
    }
    Ok(ServerMessage::GameAction { action, kind, fields })
}
