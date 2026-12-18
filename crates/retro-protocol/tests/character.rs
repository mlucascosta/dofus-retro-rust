//! Round trip of the character messages (`17-personagem.md`), with hand-built protocol texts.

use retro_protocol::ids::CellId;
use retro_protocol::inventory::{slot, BaseStat, CarriedItem};
use retro_protocol::{ClientMessage as C, ClientPhase, ServerMessage as S};

fn server_back(text: &str) -> S {
    let m = S::read(text).unwrap_or_else(|e| panic!("{text}: {e}"));
    assert_eq!(m.write(), text, "write(read(x)) != x");
    m
}

fn client_back(text: &str) -> C {
    let m = C::read(text, ClientPhase::Normal).unwrap_or_else(|e| panic!("{text}: {e}"));
    assert_eq!(m.write(), text, "write(read(x)) != x");
    m
}

#[test]
fn an_item_is_five_fields_in_hexadecimal() {
    let hat = CarriedItem::read("1f~64~1~6~7d#a#0#0#0d0+10").unwrap();
    assert_eq!((hat.id, hat.model, hat.quantity, hat.position), (31, 100, 1, Some(slot::HAT)));
    assert_eq!(hat.effects, "7d#a#0#0#0d0+10");
    assert!(hat.worn());
    assert_eq!(hat.write(), "1f~64~1~6~7d#a#0#0#0d0+10");
    let bag = CarriedItem::read("2~3e7~a~~").unwrap();
    assert_eq!((bag.quantity, bag.position, bag.worn()), (10, None, false));
    assert_eq!(CarriedItem::read_list("1f~64~1~6~;2~3e7~a~~;").unwrap().len(), 2);
    assert_eq!(CarriedItem::read_list("").unwrap(), vec![]);
    assert!(CarriedItem::read("zz~1~1~~").is_none());
    assert!(CarriedItem::read_list("1~1~1~~;broken").is_none());
}

#[test]
fn server_character_messages() {
    assert_eq!(server_back("SUK3~4"), S::SpellUpgraded { spell: 3, level: 4 });
    assert_eq!(server_back("SUE"), S::SpellUpgradeRefused);
    assert_eq!(server_back("SM3|-1"), S::SpellMoved { spell: 3, position: -1 });
    assert_eq!(server_back("OR31"), S::ItemRemoved(31));
    assert_eq!(server_back("OQ31|7"), S::ItemQuantity { id: 31, quantity: 7 });
    assert_eq!(server_back("OM31|6"), S::ItemMoved { id: 31, position: Some(6) });
    assert_eq!(server_back("OM31|"), S::ItemMoved { id: 31, position: None });
    assert_eq!(server_back("OdE"), S::ItemDestroyRefused);
    let S::ItemsAdded(v) = server_back("OAKO1f~64~1~~;") else { panic!("OAKO") };
    assert_eq!(v[0].id, 31);
    assert!(matches!(server_back("OCO1f~64~1~6~76#5#0#0#;"), S::ItemsChanged(v) if v[0].position == Some(6)));
    // the spell list keeps its own reading; a malformed character message stays whole
    assert!(matches!(server_back("SL1~1~1"), S::Spells(_)));
    assert_eq!(server_back("OQx|y"), S::Unknown("OQx|y".into()));
}

#[test]
fn client_character_messages() {
    assert_eq!(client_back("AB11"), C::BoostStat(BaseStat::Vitality));
    assert_eq!(client_back("SB3"), C::BoostSpell(3));
    assert_eq!(client_back("SM3|5"), C::MoveSpell { spell: 3, position: 5 });
    assert_eq!(client_back("OM31|6"), C::MoveItem { id: 31, position: 6, quantity: None });
    assert_eq!(client_back("OM31|-1|2"), C::MoveItem { id: 31, position: -1, quantity: Some(2) });
    assert_eq!(client_back("Od31|2"), C::DestroyItem { id: 31, quantity: 2 });
    assert_eq!(client_back("OU31"), C::UseItem(31));
    assert_eq!(client_back("OU31|-1|250"), C::UseItemAt { id: 31, target: -1, cell: 250 });
    for b in BaseStat::ALL {
        assert_eq!(BaseStat::from_number(b.number()), Some(b));
    }
    assert_eq!(BaseStat::from_number(16), None);
}

#[test]
fn dialog_messages() {
    assert_eq!(client_back("DC-1"), C::DialogStart(-1));
    assert_eq!(client_back("DR318|259"), C::DialogAnswer { question: 318, answer: 259 });
    assert_eq!(client_back("DV"), C::DialogEnd);
    assert_eq!(server_back("DCK-1"), S::DialogStarted(-1));
    assert_eq!(server_back("DCE"), S::DialogRefused);
    assert_eq!(server_back("DV"), S::DialogEnded);
    assert_eq!(
        server_back("DQ318;Fulano,3|259;260"),
        S::DialogQuestion { question: 318, params: vec!["Fulano".into(), "3".into()], answers: vec![259, 260] }
    );
    assert_eq!(server_back("DQ318|259"), S::DialogQuestion { question: 318, params: vec![], answers: vec![259] });
    assert_eq!(server_back("DQ319"), S::DialogQuestion { question: 319, params: vec![], answers: vec![] });
    assert_eq!(server_back("DQx"), S::Unknown("DQx".into()));
}

#[test]
fn shop_messages() {
    use retro_protocol::inventory::ShopOffer;
    assert_eq!(client_back("ER0|-2"), C::ExchangeRequest { kind: 0, target: -2 });
    assert_eq!(client_back("EB100|3"), C::ShopBuy { model: 100, quantity: 3 });
    assert_eq!(client_back("ES31|1"), C::ShopSell { item: 31, quantity: 1 });
    assert_eq!(client_back("EV"), C::ExchangeLeave);
    assert_eq!(server_back("ECK0|-2"), S::ExchangeStarted { kind: 0, target: Some(-2) });
    assert_eq!(server_back("ECK5"), S::ExchangeStarted { kind: 5, target: None });
    assert_eq!(server_back("EREO"), S::ExchangeRefused("O".into()));
    assert_eq!(server_back("EBK"), S::BuyAccepted);
    assert_eq!(server_back("EBE"), S::BuyRefused);
    assert_eq!(server_back("ESK"), S::SellAccepted);
    assert_eq!(server_back("ESE"), S::SellRefused);
    assert_eq!(server_back("EV"), S::ExchangeEnded(String::new()));
    assert_eq!(server_back("EVa"), S::ExchangeEnded("a".into()));
    let S::ShopOffers(v) = server_back("EL100;7d#a#0#0#;;10;;|101;;9500;3;;") else { panic!("EL") };
    let first = ShopOffer { model: 100, effects: "7d#a#0#0#".into(), currency: None, price: 10, rest: ";".into() };
    assert_eq!(v[0], first);
    assert_eq!((v[1].model, v[1].currency, v[1].price), (101, Some(9500), 3));
    // a list of another kind of exchange is not a list of offers
    assert_eq!(server_back("EL1f~64~1~~;2~3e7~a~~"), S::Unknown("EL1f~64~1~~;2~3e7~a~~".into()));
}

#[test]
fn quest_messages() {
    use retro_protocol::inventory::{QuestEntry, QuestStatus};
    assert_eq!(client_back("QL"), C::QuestList);
    assert_eq!(client_back("QS185"), C::QuestSteps(185));
    let S::QuestList(v) = server_back("QL+185;0;;0;0|12;1;;1;0") else { panic!("QL") };
    assert_eq!(v[0], QuestEntry { id: 185, finished: false, rest: ";0;0".into() });
    assert!(v[1].finished);
    assert_eq!(server_back("QL+"), S::QuestList(vec![]));
    let S::QuestStatus(q) = server_back("QS185;0;0|318|771,1;772,0|317|319|4840") else { panic!("QS") };
    assert_eq!(
        q,
        QuestStatus {
            quest: 185,
            flags: "0;0".into(),
            step: 318,
            objectives: vec![(771, true), (772, false)],
            rest: vec!["317".into(), "319".into(), "4840".into()],
        }
    );
    assert_eq!(server_back("QSx"), S::Unknown("QSx".into()));
}

#[test]
fn trade_messages() {
    use retro_protocol::inventory::TradeItem;
    assert_eq!(client_back("EA"), C::ExchangeAccept);
    assert_eq!(client_back("EK"), C::TradeReady);
    assert_eq!(client_back("EMG150"), C::TradeKamas(150));
    assert_eq!(client_back("EMO+31|2"), C::TradeItem { add: true, item: 31, quantity: 2 });
    assert_eq!(client_back("EMO-31|1"), C::TradeItem { add: false, item: 31, quantity: 1 });
    assert_eq!(server_back("ERK7|900|1"), S::ExchangeAsked { from: 7, to: 900, kind: 1 });
    assert_eq!(server_back("ECK1"), S::ExchangeStarted { kind: 1, target: None });
    let mine = TradeItem { add: true, item: 31, quantity: 2, model: None, effects: String::new() };
    assert_eq!(server_back("EMKO+31|2"), S::TradeItem { mine: true, item: mine });
    let theirs = TradeItem { add: true, item: 9001, quantity: 1, model: Some(101), effects: "7d#a#0#0#".into() };
    assert_eq!(server_back("EmKO+9001|1|101|7d#a#0#0#"), S::TradeItem { mine: false, item: theirs });
    assert!(matches!(server_back("EMKO-31"), S::TradeItem { mine: true, item } if !item.add && item.item == 31));
    assert_eq!(server_back("EMKG150"), S::TradeKamas { mine: true, kamas: 150 });
    assert_eq!(server_back("EmKG5"), S::TradeKamas { mine: false, kamas: 5 });
    assert_eq!(server_back("EK1900"), S::TradeReady { ready: true, player: 900 });
    assert_eq!(server_back("EK07"), S::TradeReady { ready: false, player: 7 });
    assert_eq!(server_back("EVa"), S::ExchangeEnded("a".into()));
}

#[test]
fn bank_messages() {
    assert_eq!(server_back("ECK5"), S::ExchangeStarted { kind: 5, target: None });
    let S::BankContents { items, kamas } = server_back("ELO1f4~65~2~~;O1f5~64~1~~7d#a#0#0#;G50") else { panic!("EL") };
    assert_eq!((items.len(), items[0].id, items[0].quantity, kamas), (2, 500, 2, 50));
    assert_eq!(items[1].effects, "7d#a#0#0#");
    assert_eq!(server_back("EL"), S::BankContents { items: vec![], kamas: 0 });
    assert_eq!(server_back("ELG1200"), S::BankContents { items: vec![], kamas: 1200 });
    assert!(
        matches!(server_back("EsKO+500|3|101|"), S::BankItem(i) if i.add && i.quantity == 3 && i.model == Some(101))
    );
    assert!(matches!(server_back("EsKO-500"), S::BankItem(i) if !i.add && i.item == 500));
    assert_eq!(server_back("EsKG60"), S::BankKamas(60));
    // the bank uses the trade messages of the client, with signed kamas
    assert_eq!(client_back("EMG-10"), C::TradeKamas(-10));
}

#[test]
fn job_messages() {
    use retro_protocol::inventory::{JobProgress, JobSkill};
    let S::JobSkills(v) = server_back("JS|2;6~1~3~0~4000,7~2~0~0~80|11;20~3~0~0~50") else { panic!("JS") };
    assert_eq!((v.len(), v[0].job, v[1].job), (2, 2, 11));
    assert_eq!(v[0].skills[0], JobSkill { skill: 6, params: [1, 3, 0, 4000] });
    assert!(!v[0].skills[0].crafts() && v[0].skills[1].crafts());
    let S::JobProgress(p) = server_back("JX|2;3;100;140;200;|11;1;0;0;50;") else { panic!("JX") };
    assert_eq!(p[0], JobProgress { job: 2, level: 3, experience: (100, 140, 200) });
    assert_eq!(server_back("JN2|4"), S::JobLevelUp { job: 2, level: 4 });
    assert_eq!(server_back("JS|x"), S::Unknown("JS|x".into()));
}

#[test]
fn friend_messages() {
    use retro_protocol::inventory::FriendEntry;
    assert_eq!(client_back("FL"), C::FriendList { enemy: false });
    assert_eq!(client_back("iL"), C::FriendList { enemy: true });
    assert_eq!(client_back("FA%Vizinho"), C::FriendAdd { enemy: false, name: "Vizinho".into() });
    assert_eq!(client_back("iA%Vizinho"), C::FriendAdd { enemy: true, name: "Vizinho".into() });
    assert_eq!(client_back("FD*vizinho-conta"), C::FriendRemove { enemy: false, nickname: "vizinho-conta".into() });
    let S::FriendList { enemy, entries } = server_back("FL|amigo-velho|vizinho-conta;?;Vizinho;5;0;1;0;10") else {
        panic!("FL")
    };
    assert!(!enemy);
    assert_eq!(entries[0], FriendEntry { nickname: "amigo-velho".into(), details: String::new() });
    assert!(!entries[0].connected());
    assert_eq!((entries[1].character(), entries[1].level()), (Some("Vizinho"), Some(5)));
    // someone who is not a friend back: the level comes as `?`
    assert_eq!(FriendEntry::read("x;?;Fulano;?;-1;1;0;10").level(), None);
    assert_eq!(server_back("FL"), S::FriendList { enemy: false, entries: vec![] });
    assert_eq!(server_back("iL"), S::FriendList { enemy: true, entries: vec![] });
    assert!(matches!(server_back("FAKvizinho-conta;?;Vizinho;5;0;1;0;10"), S::FriendAdded { enemy: false, .. }));
    assert_eq!(server_back("FAEf"), S::FriendAddRefused { enemy: false, reason: "f".into() });
    assert_eq!(server_back("iAEA."), S::FriendAddRefused { enemy: true, reason: "A.".into() });
    assert_eq!(server_back("FDK"), S::FriendRemoved { enemy: false });
    assert_eq!(server_back("iDK"), S::FriendRemoved { enemy: true });
    assert_eq!(server_back("FDEf"), S::FriendRemoveRefused { enemy: false });
    assert_eq!(server_back("iDEf"), S::FriendRemoveRefused { enemy: true });
    assert_eq!(client_back("FA*vizinho-conta"), C::FriendAddAccount { enemy: false, nickname: "vizinho-conta".into() });
    assert_eq!(client_back("iA*vizinho-conta"), C::FriendAddAccount { enemy: true, nickname: "vizinho-conta".into() });
    assert_eq!(client_back("FO+"), C::FriendNotices(true));
    assert_eq!(client_back("FO-"), C::FriendNotices(false));
}

#[test]
fn party_messages() {
    assert_eq!(client_back("PIVizinho"), C::PartyInvite("Vizinho".into()));
    assert_eq!(client_back("PA"), C::PartyAccept);
    assert_eq!(client_back("PR"), C::PartyRefuse);
    assert_eq!(client_back("PV"), C::PartyLeave(None));
    assert_eq!(client_back("PV900"), C::PartyLeave(Some(900)));
    assert_eq!(client_back("PF+7"), C::PartyFollow { on: true, who: 7 });
    assert_eq!(client_back("PG-7"), C::PartyFollowAll { on: false, who: 7 });
    assert_eq!(client_back("PW"), C::PartyWhere);
    assert_eq!(server_back("PF+7"), S::PartyFollowing(Some(7)));
    assert_eq!(server_back("PF-"), S::PartyFollowing(None));
    assert_eq!(server_back("PIKQuadrado|Vizinho"), S::PartyInvited { from: "Quadrado".into(), to: "Vizinho".into() });
    assert_eq!(server_back("PIEn"), S::PartyInviteRefused("n".into()));
    assert_eq!(server_back("PR"), S::PartyInviteClosed);
    assert_eq!(server_back("PCKQuadrado"), S::PartyCreated("Quadrado".into()));
    assert_eq!(server_back("PL7"), S::PartyLeader(7));
    let S::PartyMembers { joined, members } =
        server_back("PM+7;Quadrado;10;-1;-1;-1;,,,,;55,55;1;100;100;0|900;Vizinho;10;-1;-1;-1;,,,,;40,55;5;100;100;0")
    else {
        panic!("PM")
    };
    assert!(joined);
    assert_eq!(
        (members[1].id(), members[1].name(), members[1].life(), members[1].level()),
        (Some(900), "Vizinho", Some((40, 55)), Some(5))
    );
    assert!(matches!(
        server_back("PM~900;Vizinho;10;-1;-1;-1;,,,,;12,55;5;100;100;0"),
        S::PartyMembers { joined: false, .. }
    ));
    assert_eq!(server_back("PM-900"), S::PartyMemberLeft(900));
    assert_eq!(server_back("PV"), S::PartyLeft(String::new()));
    assert_eq!(server_back("PV7"), S::PartyLeft("7".into()));
}

#[test]
fn emote_messages() {
    assert_eq!(client_back("eU1"), C::UseEmote(1));
    assert_eq!(client_back("eD7"), C::Turn(7));
    assert!(matches!(C::read("eD8", ClientPhase::Normal).unwrap(), C::Unknown(_)), "directions go from 0 to 7");
    assert_eq!(server_back("eUK7|1"), S::EmoteUsed { actor: 7, emote: 1 });
    assert_eq!(server_back("eUK7|0"), S::EmoteUsed { actor: 7, emote: 0 });
    assert_eq!(server_back("eD7|3"), S::Turned { actor: 7, direction: 3 });
    assert_eq!(server_back("eL7|0"), S::EmoteList { mask: 7, rest: "0".into() });
}

#[test]
fn guild_creation_boost_and_rights_messages() {
    assert_eq!(
        client_back("gC9|7|12|0|Bloco Novo"),
        C::GuildCreate { emblem: [9, 7, 12, 0], name: "Bloco Novo".into() }
    );
    assert_eq!(client_back("gV"), C::GuildPanelClose);
    assert_eq!(client_back("gP7|2|30|29694"), C::GuildPromote { member: 7, rank: 2, share: 30, rights: 29694 });
    assert_eq!(client_back("gBp"), C::GuildBoost('p'));
    assert_eq!(client_back("gb455"), C::GuildBoostSpell(455));
    assert_eq!(client_back("gH"), C::GuildPlaceCollector);
    assert_eq!(client_back("gF12"), C::GuildRemoveCollector(12));
    assert_eq!(server_back("gn"), S::GuildPanelOpen);
    assert_eq!(server_back("gCEan"), S::GuildCreateAnswer("Ean".into()));
    assert_eq!(server_back("gV"), S::GuildPanelClose);
    assert_eq!(
        server_back("gIB0|0|100|1|1000|100|0|0|0|1010|451;0"),
        S::GuildBoosts("0|0|100|1|1000|100|0|0|0|1010|451;0".into())
    );
    assert_eq!(server_back("gITMnull"), S::GuildCollectors("null".into()));
    assert_eq!(
        server_back("gITM+-10000;e,q,Mestre,1,,-1,2;5pv,5,-3;0;0;45000;7;"),
        S::GuildCollectors("+-10000;e,q,Mestre,1,,-1,2;5pv,5,-3;0;0;45000;7;".into())
    );
    assert_eq!(server_back("gTSe,q|5pv|5|-3|Mestre"), S::GuildCollectorNotice("Se,q|5pv|5|-3|Mestre".into()));
    assert_eq!(client_back("GA909-10000"), C::AttackCollector(-10_000));
    assert_eq!(client_back("GA900123"), C::AskDuel(123));
    assert_eq!(client_back("GA9037"), C::SpectateFight(7));
    assert_eq!(client_back("GA903;5"), C::JoinFight(5));
    assert_eq!(client_back("GA901123"), C::AcceptDuel(123));
    assert_eq!(client_back("GA902123"), C::CancelDuel(123));
    assert_eq!(client_back("GA906123"), C::Aggress(123));
    assert_eq!(server_back("gITp+-10000|1;Bow;12;0;"), S::GuildCollectorAttackers("+-10000|1;Bow;12;0;".into()));
    assert_eq!(server_back("gITP+-10000"), S::GuildCollectorDefenders("+-10000".into()));
    assert_eq!(server_back("gAAe,q|.|5|-3"), S::GuildCollectorAlert("Ae,q|.|5|-3".into()));
    // the one taken out hears only who did it
    assert_eq!(server_back("gKKMestre"), S::GuildKicked { by: "Mestre".into(), who: String::new() });
}

#[test]
fn guild_messages() {
    assert_eq!(client_back("gIG"), C::GuildInfo('G'));
    assert_eq!(client_back("gIM"), C::GuildInfo('M'));
    assert_eq!(client_back("gJRVizinho"), C::GuildInvite("Vizinho".into()));
    assert_eq!(client_back("gJK7"), C::GuildAnswer { accept: true, inviter: 7 });
    assert_eq!(client_back("gJE7"), C::GuildAnswer { accept: false, inviter: 7 });
    assert_eq!(client_back("gKBloco Velho"), C::GuildKick("Bloco Velho".into()));
    assert_eq!(
        server_back("gSGuilda dos Blocos|1|0|1|16777215|1"),
        S::GuildJoined { name: "Guilda dos Blocos".into(), rest: "1|0|1|16777215|1".into() }
    );
    assert_eq!(
        server_back("gIG0|2|1000|1300|2000"),
        S::GuildGeneral { valid: false, level: 2, experience: (1000, 1300, 2000) }
    );
    let S::GuildMembers(v) = server_back("gIM+7;Quadrado;1;10;1;0;0;1;1;0;0|801;Bloco Velho;30;10;2;0;0;1;0;0;72")
    else {
        panic!("gIM")
    };
    assert_eq!((v[0].id(), v[0].name(), v[0].rank(), v[0].connected()), (Some(7), "Quadrado", Some(1), true));
    assert_eq!((v[1].level(), v[1].connected()), (Some(30), false));
    assert_eq!(server_back("gJRVizinho"), S::GuildInviteSent("Vizinho".into()));
    assert_eq!(
        server_back("gJr7|Quadrado|Guilda dos Blocos"),
        S::GuildInvited { inviter: 7, name: "Quadrado".into(), guild: "Guilda dos Blocos".into() }
    );
    assert_eq!(server_back("gJKaVizinho"), S::GuildInviteAccepted("aVizinho".into()));
    assert_eq!(server_back("gJEu"), S::GuildInviteRefused("u".into()));
    assert_eq!(
        server_back("gKKQuadrado|Bloco Velho"),
        S::GuildKicked { by: "Quadrado".into(), who: "Bloco Velho".into() }
    );
    assert_eq!(server_back("gKEa"), S::GuildKickRefused("a".into()));
}

#[test]
fn skill_on_an_object() {
    use retro_protocol::ids::CellId;
    use retro_protocol::map::{SkillUse, ACTION_SKILL_USE};
    let ask = C::UseSkill { cell: CellId(212), skill: 6 };
    assert_eq!(ask.write(), "GA500212;6");
    assert_eq!(client_back("GA500212;6"), ask);
    assert_eq!(server_back("IQ7|2"), S::QuantityGained { actor: 7, quantity: 2 });
    // the start of the use is a game action of its own kind: actor, then cell, time and maybe an animation
    let S::GameAction { action, kind, fields } = server_back("GA0;501;7;212,4000") else { panic!("GA 501") };
    assert_eq!((action, kind), (Some(0), ACTION_SKILL_USE));
    let u = SkillUse::read(kind, &fields).unwrap();
    assert_eq!(u, SkillUse { actor: 7, cell: CellId(212), duration_ms: 4000, animation: None });
    assert_eq!(u.fields(), fields);
    let with = SkillUse::read(501, &["7".into(), "212,11800,3".into()]).unwrap();
    assert_eq!((with.duration_ms, with.animation), (11800, Some(3)));
    assert_eq!(SkillUse::read(300, &fields), None);
    assert_eq!(SkillUse::read(501, &["7".into(), "212".into()]), None);
}

#[test]
fn workbench_messages() {
    use retro_protocol::inventory::CraftResult;
    assert_eq!(server_back("ECK3|2;7"), S::CraftStarted { kind: 3, slots: 2, skill: 7 });
    assert_eq!(server_back("EcK;101"), S::CraftResult(CraftResult::Made(101)));
    assert_eq!(server_back("EcEF"), S::CraftResult(CraftResult::Failed));
    assert_eq!(server_back("EcEI"), S::CraftResult(CraftResult::Impossible));
    // an exchange with a plain target is still an exchange
    assert_eq!(server_back("ECK0|-2"), S::ExchangeStarted { kind: 0, target: Some(-2) });
}

#[test]
fn item_ids_are_hexadecimal_in_the_lists_and_decimal_in_the_move_message() {
    // the lists write the id in hexadecimal, the OM
    // writes and reads it in decimal, both ways
    let hat = CarriedItem::read("1a~64~1~6~").unwrap();
    assert_eq!(hat.id, 26);
    assert_eq!(hat.write(), "1a~64~1~6~");
    assert_eq!(server_back("OM26|6"), S::ItemMoved { id: 26, position: Some(6) });
    assert_eq!(client_back("OM26|6"), C::MoveItem { id: 26, position: 6, quantity: None });
    assert!(!matches!(S::read("OM1a|6"), Ok(S::ItemMoved { id: 26, .. })), "the OM id is not hexadecimal");
    assert!(!matches!(C::read("OM1a|6", ClientPhase::Normal), Ok(C::MoveItem { id: 26, .. })));
}

#[test]
fn guild_paddock_teleport_and_collector_defence_messages_round_trip() {
    assert_eq!(client_back("gf3002"), C::GuildPaddockTeleport(3002));
    assert_eq!(client_back("JO1|5|3"), C::JobOptions { position: 1, options: 5, slots: 3 });
    assert_eq!(client_back("gTJ-10001"), C::GuildCollectorDefence { join: true, collector: -10001 });
    assert_eq!(client_back("gTV-10001"), C::GuildCollectorDefence { join: false, collector: -10001 });
}

#[test]
fn house_and_code_messages_round_trip() {
    assert_eq!(client_back("hB"), C::HouseBuy);
    assert_eq!(client_back("hS90000"), C::HouseSell(90000));
    assert_eq!(client_back("hV"), C::HouseClose);
    assert_eq!(client_back("hQ12"), C::HouseExpel(12));
    assert_eq!(client_back("hG"), C::HouseGuild(String::new()));
    assert_eq!(client_back("hG+"), C::HouseGuild("+".into()));
    assert_eq!(client_back("gh7"), C::GuildHouseTeleport(7));
    assert_eq!(client_back("GA50781"), C::HousePanel(81));
    assert_eq!(client_back("KV"), C::CodeClose);
    assert_eq!(client_back("KK0|12345678"), C::CodeEnter("12345678".into()));
    assert_eq!(client_back("KK1|7"), C::CodeSet("7".into()));
    assert_eq!(server_back("hCK12|800000"), S::House("CK12|800000".into()));
    assert_eq!(server_back("hP3|Ana;1;Bloco;9,6o5nc,2c,0"), S::House("P3|Ana;1;Bloco;9,6o5nc,2c,0".into()));
    assert_eq!(server_back("KCK0|8"), S::Code("CK0|8".into()));
    assert_eq!(server_back("KKE"), S::Code("KE".into()));
    assert_eq!(server_back("gIH+3;Ana;5,-2;0;24"), S::GuildHouses("+3;Ana;5,-2;0;24".into()));
    assert_eq!(server_back("gIE+7411;2;5"), S::GuildPaddocks("+7411;2;5".into()));
}

#[test]
fn zaapi_messages_are_the_lowercase_twins_of_the_zaap_ones() {
    assert_eq!(client_back("Wu2221"), C::ZaapiUse(2221));
    assert_eq!(client_back("Wv"), C::ZaapiLeave);
    assert_eq!(client_back("Ww"), C::PrismLeave);
    assert_eq!(client_back("Wp1234"), C::PrismUse(1234));
    assert_eq!(client_back("WU2221"), C::ZaapUse(2221));
    assert_eq!(client_back("WV"), C::ZaapLeave);
    assert_eq!(server_back("Wc2214|2214;20|2221;20"), S::ZaapiList("2214|2214;20|2221;20".into()));
    assert_eq!(server_back("Wv"), S::ZaapiClosed);
    assert_eq!(server_back("Ww"), S::PrismClosed);
    assert_eq!(server_back("WV"), S::ZaapClosed);
    assert_eq!(server_back("WC7411|9454;140"), S::ZaapList("7411|9454;140".into()));
}

#[test]
fn document_messages_open_close_and_start_the_quest() {
    assert_eq!(server_back("dCK70_0706251122"), S::DocumentOpen { id: 70, date: "0706251122".into() });
    assert_eq!(S::DocumentOpen { id: 70, date: "0706251122".into() }.write(), "dCK70_0706251122");
    assert_eq!(server_back("dV"), S::DocumentClosed);
    assert_eq!(client_back("dV"), C::DocumentClose);
    assert_eq!(server_back("TC94|7001010000"), S::TutorialStart { id: 94, date: "7001010000".into() });
    assert_eq!(client_back("TV1|237|3"), C::TutorialDone { success: true, cell: 237, orientation: 3 });
    assert_eq!(client_back("TV0|10|1"), C::TutorialDone { success: false, cell: 10, orientation: 1 });
    assert_eq!(client_back("GA03434"), C::DocumentQuest(34));
}

#[test]
fn the_weapon_strike_asks_for_a_cell() {
    assert_eq!(client_back("GA303229"), C::UseWeapon(CellId(229)));
    assert!(matches!(C::read("GA303x", ClientPhase::Normal), Err(_) | Ok(C::Unknown(_))));
}
