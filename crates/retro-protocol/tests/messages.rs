//! Round trip of the typed messages, with hand-built protocol texts (synthetic data).

use retro_protocol::ids::*;
use retro_protocol::inventory::StoreLine;
use retro_protocol::path::MovePath;
use retro_protocol::server::{CharacterSummary, CreationRefusal, SelectedCharacter, ServerStatus};
use retro_protocol::{ClientMessage as C, ClientPhase, ServerMessage as S};

fn server_back(text: &str) -> S {
    let m = S::read(text).unwrap_or_else(|e| panic!("{text}: {e}"));
    assert_eq!(m.write(), text, "write(read(x)) != x");
    assert_eq!(S::read(&m.write()).unwrap(), m);
    m
}

#[test]
fn server_login() {
    assert_eq!(server_back("HCqwertyuiopasdfghjklzxcvbnmqwert"), S::LoginKey("qwertyuiopasdfghjklzxcvbnmqwert".into()));
    assert_eq!(server_back("AlK1"), S::AccountAccepted { moderator: true });
    assert_eq!(server_back("AlEf"), S::AccountRefused { reason: 'f', detail: String::new() });
    assert_eq!(server_back("AlEk1|2|3"), S::AccountRefused { reason: 'k', detail: "1|2|3".into() });
    assert_eq!(server_back("Adfulano"), S::Nickname("fulano".into()));
    assert_eq!(server_back("Ac0"), S::Community(0));
    assert_eq!(
        server_back("AH601;1;110;1|602;0;110;0"),
        S::ServerStatuses(vec![
            ServerStatus { id: ServerId(601), state: 1, completeness: 110, can_enter: true },
            ServerStatus { id: ServerId(602), state: 0, completeness: 110, can_enter: false },
        ])
    );
    assert_eq!(server_back("AQpergunta+secreta"), S::SecretQuestion("pergunta+secreta".into()));
    assert_eq!(
        server_back("Af0|0|0|1|-1"),
        S::Queue(vec!["0".into(), "0".into(), "0".into(), "1".into(), "-1".into()])
    );
    assert_eq!(
        server_back("AxK31536000000|601,2"),
        S::AccountServers { subscription_ms: 31536000000, servers: vec![(ServerId(601), 2)] }
    );
    assert_eq!(server_back("AxK0"), S::AccountServers { subscription_ms: 0, servers: vec![] });
    assert_eq!(
        server_back("AYK127.0.0.1:5555;b1lh3t3"),
        S::GameAddress { host: "127.0.0.1".into(), port: 5555, ticket: Ticket("b1lh3t3".into()) }
    );
    assert_eq!(server_back("AXEd"), S::ServerRefused("d".into()));
}

#[test]
fn server_characters() {
    assert_eq!(server_back("HG"), S::GameHello);
    assert_eq!(server_back("ATK0"), S::TicketAccepted("0".into()));
    assert_eq!(server_back("ATE"), S::TicketRefused);
    assert_eq!(server_back("AV0"), S::RegionalVersion("0".into()));
    assert_eq!(server_back("ALK86400000|0"), S::CharacterList { subscription_ms: 86400000, characters: vec![] });
    let list = server_back("ALK86400000|2|7;Teste;1;80;-1;ff00aa;-1;,,,,;0;601;0|9;Outro;200;91;1;2;3;a,b;1;601;1;4");
    match list {
        S::CharacterList { characters, .. } => {
            assert_eq!(
                characters[0],
                CharacterSummary {
                    id: CharacterId(7),
                    name: "Teste".into(),
                    level: 1,
                    sprite: SpriteId(80),
                    colors: [Color(None), Color(Some(0xff00aa)), Color(None)],
                    equipment: ",,,,".into(),
                    merchant: false,
                    server: ServerId(601),
                    rest: vec!["0".into()],
                }
            );
            assert_eq!(characters[1].rest, vec!["1".to_string(), "4".to_string()]);
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(server_back("AAK"), S::CreationAccepted);
    assert_eq!(server_back("AAEa"), S::CreationRefused(CreationRefusal::NameTaken));
    assert_eq!(server_back("AAEF"), S::CreationRefused(CreationRefusal::Failed));
    assert_eq!(
        server_back("ASK|7|Teste|1|8|0|80|-1|ff00aa|-1|"),
        S::SelectedCharacter(SelectedCharacter {
            id: CharacterId(7),
            name: "Teste".into(),
            level: 1,
            breed: 8,
            gender: 0,
            sprite: SpriteId(80),
            colors: [Color(None), Color(Some(0xff00aa)), Color(None)],
            inventory: String::new(),
        })
    );
    assert_eq!(server_back("ASE"), S::SelectionRefused);
}

#[test]
fn server_map_and_movement() {
    assert_eq!(server_back("GCK|1|Teste"), S::GameCreated { state: 1, name: "Teste".into() });
    assert_eq!(
        server_back("GDM|10354|0706131721|4a6f"),
        S::MapData { map: MapId(10354), data: MapDate("0706131721".into()), key: MapKey("4a6f".into()) }
    );
    assert_eq!(server_back("GDK"), S::MapComplete);
    assert_eq!(
        server_back("GA0;1;7;aeSbeT"),
        S::Movement { action: 0, actor: 7, path: MovePath::read("aeSbeT").unwrap() }
    );
    assert_eq!(server_back("GA;0"), S::ActionRefused);
    assert_eq!(server_back("GA;2;7;"), S::GameAction { action: None, kind: 2, fields: vec!["7".into(), "".into()] });
    assert_eq!(
        server_back("GM|+300;1;0;7;Teste;8;80^100;0"),
        S::MapActors(vec![retro_protocol::map::ActorChange::Enter(retro_protocol::map::Actor::read(
            "300;1;0;7;Teste;8;80^100;0"
        ))])
    );
    assert_eq!(server_back("BN"), S::Nothing);
    assert_eq!(server_back("Im189"), S::Info { code: "189".into(), params: None });
}

#[test]
fn unknown_stay_raw() {
    for t in ["XYZ", "GAx7", "Qz9", "SLo+", "GDX1"] {
        assert_eq!(server_back(t), S::Unknown(t.into()));
    }
}

#[test]
fn malformed_are_errors_and_can_become_raw() {
    for t in ["GDM|x|y", "AYKsemporta;b", "ALK1|2|1;a;b", "AxKabc"] {
        assert!(S::read(t).is_err(), "{t}");
        assert_eq!(S::read_or_raw(t), S::Unknown(t.into()));
    }
}

fn client_back(text: &str, phase: ClientPhase) -> C {
    let m = C::read(text, phase).unwrap_or_else(|e| panic!("{text}: {e}"));
    assert_eq!(m.write(), text);
    m
}

#[test]
fn login_client() {
    assert_eq!(client_back("1.39.8", ClientPhase::AwaitingVersion), C::Version("1.39.8".into()));
    assert_eq!(client_back("conta", ClientPhase::AwaitingAccount), C::Account("conta".into()));
    assert_eq!(client_back("#1LIab", ClientPhase::AwaitingAccount), C::Password("#1LIab".into()));
    assert_eq!(client_back("Af", ClientPhase::Normal), C::RequestQueue);
    assert_eq!(client_back("Ax", ClientPhase::Normal), C::RequestServers);
    assert_eq!(client_back("AX601", ClientPhase::Normal), C::SelectServer(ServerId(601)));
}

#[test]
fn game_client() {
    let n = ClientPhase::Normal;
    assert_eq!(client_back("ATb1lh3t3", n), C::SendTicket(Ticket("b1lh3t3".into())));
    assert_eq!(client_back("AV", n), C::RequestRegionalVersion);
    assert_eq!(client_back("AL", n), C::RequestCharacters);
    assert_eq!(
        client_back("AATeste|8|1|-1|16711680|-1", n),
        C::CreateCharacter {
            name: "Teste".into(),
            breed: BreedId(8),
            gender: Gender::Female,
            colors: [Color(None), Color(Some(0xff0000)), Color(None)],
        }
    );
    assert_eq!(client_back("AS7", n), C::SelectCharacter(CharacterId(7)));
    assert_eq!(client_back("GC1", n), C::CreateGame(1));
    assert_eq!(client_back("GI", n), C::RequestMapContent);
    assert_eq!(client_back("GA001beT", n), C::RequestMove(MovePath::read("beT").unwrap()));
    assert_eq!(client_back("GKK0", n), C::ActionFinished(0));
    assert_eq!(client_back("GKE0|300", n), C::ActionInterrupted { action: 0, cell: CellId(300) });
    assert_eq!(client_back("ping", n), C::Ping);
    assert_eq!(client_back("BZ", n), C::Unknown("BZ".into()));
    assert!(C::read("AAsó|8|0", n).is_err());
    assert!(C::read("AATeste|8|2|-1|-1|-1", n).is_err());
}

#[test]
fn messages_seen_on_the_game_server() {
    // the emote mask comes as a signed 32-bit number
    assert_eq!(server_back("eL-2147483648|0"), S::EmoteList { mask: 1 << 31, rest: "0".into() });
    assert_eq!(server_back("eL5|0"), S::EmoteList { mask: 5, rest: "0".into() });
    assert_eq!(server_back("GDO"), S::NoGroundObjects);
    assert_eq!(server_back("cs<b>Bem-vindo</b>"), S::ServerNotice("<b>Bem-vindo</b>".into()));
    assert_eq!(server_back("ILS2000"), S::LifeRegenInterval(2000));
    assert_eq!(server_back("ILF1"), S::LifeRegained(1));
    assert_eq!(server_back("cC+*#%!pi$:?^"), S::ChatChannels { on: true, channels: "*#%!pi$:?^".into() });
    assert_eq!(server_back("cC-?"), S::ChatChannels { on: false, channels: "?".into() });
    let policy = "<?xml version=\"1.0\"?><cross-domain-policy/>";
    assert_eq!(server_back(policy), S::Policy(policy.into()));
}

#[test]
fn more_messages_seen_on_the_game_server() {
    assert_eq!(server_back("AR6bk"), S::AccountRights("6bk".into()));
    assert_eq!(server_back("FO+"), S::FriendNotices(true));
    assert_eq!(server_back("FO-"), S::FriendNotices(false));
    assert_eq!(server_back("Rx0"), S::MountExperienceShare(0));
    assert_eq!(server_back("ECK16|1:10:x;2:11:y~"), S::StableOpened("1:10:x;2:11:y~".into()));
    assert_eq!(server_back("ECK16|~"), S::StableOpened("~".into()));
    assert_eq!(server_back("Ee+5:10:x"), S::StableEntry { kind: '+', text: "5:10:x".into() });
    assert_eq!(server_back("Ee-5"), S::StableEntry { kind: '-', text: "5".into() });
    assert_eq!(server_back("Ef+5:10:x"), S::PenEntry { kind: '+', text: "5:10:x".into() });
    assert_eq!(server_back("Ef-5"), S::PenEntry { kind: '-', text: "5".into() });
    assert_eq!(server_back("Rv"), S::MountPanelClosed);
    assert_eq!(server_back("ZS0"), S::AlignmentSide(0));
    assert_eq!(server_back("al|0;0|512;1|513;-1"), S::SubareaSides(vec![(0, 0), (512, 1), (513, -1)]));
    assert_eq!(server_back("am512|1|1"), S::SubareaSide { subarea: 512, side: 1, n: 1 });
    assert_eq!(server_back("am512|-1|0"), S::SubareaSide { subarea: 512, side: -1, n: 0 });
    assert_eq!(server_back("aM12|2"), S::AreaSide { area: 12, side: 2 });
    let gie = server_back("GIE101;2;1;;;;1;249");
    assert_eq!(
        gie,
        S::FighterEffect {
            effect: 101,
            fighter: 2,
            fields: ["1", "", "", "", "1", "249"].iter().map(|s| s.to_string()).collect()
        }
    );
    assert_eq!(
        server_back("Gd47;0;;106;0;106;0;"),
        S::ChallengeShown { challenge: 47, rest: "0;;106;0;106;0;".into() }
    );
    assert_eq!(server_back("GdOK47"), S::ChallengeResult { challenge: 47, met: true });
    assert_eq!(server_back("GdKO47"), S::ChallengeResult { challenge: 47, met: false });
    assert_eq!(server_back("Gf-2|432"), S::FighterPointed { fighter: -2, cell: 432 });
}

#[test]
fn the_death_and_the_ghost_request_are_read_and_written_as_the_game_has_them() {
    assert_eq!(server_back("M112"), S::Dead);
    assert_eq!(server_back("AR3K"), S::AccountRights("3K".into()));
    assert_eq!(server_back("IH2;-12|5;-9"), S::PhoenixList("2;-12|5;-9".into()));
    assert_eq!(server_back("IH"), S::PhoenixList(String::new()));
    assert_eq!(C::read("F", ClientPhase::Normal).unwrap(), C::Release);
    assert_eq!(C::Release.write(), "F");
}

#[test]
fn the_mount_messages_read_and_write_back() {
    let packet = "12:3:?,?:,,0:Rex:0:5,0,1000:1:1:100:0:0,10000:0,3000:0,1000:0,-10000,10000:0,10000:-1:0::0,240:0,20:";
    assert_eq!(server_back(&format!("Re+{packet}")), S::MountEquipped(packet.into()));
    assert_eq!(server_back("Re-"), S::MountOff);
    assert_eq!(server_back("ReEr"), S::MountError);
    assert_eq!(server_back("RnRex"), S::MountName("Rex".into()));
    assert_eq!(server_back("Rr+"), S::MountRiding(true));
    assert_eq!(server_back("Rr-"), S::MountRiding(false));
    assert_eq!(server_back(&format!("Rd{packet}")), S::MountDescription(packet.into()));
    assert_eq!(server_back("Rp0;800000;20;5;;"), S::PaddockNotice("0;800000;20;5;;".into()));
    let phase = ClientPhase::Normal;
    assert_eq!(client_back("Rr", phase), C::MountRide);
    assert_eq!(client_back("Rf", phase), C::MountRelease);
    assert_eq!(client_back("Rc", phase), C::MountCastrate);
    assert_eq!(client_back("ErC123", phase), C::StableMove { action: 'C', id: 123 });
    assert_eq!(client_back("Erp7", phase), C::StableMove { action: 'p', id: 7 });
    assert_eq!(client_back("Rx25", phase), C::MountShare(25));
    assert_eq!(client_back("RnBig Rex", phase), C::MountRename("Big Rex".into()));
    assert_eq!(client_back("Rd12", phase), C::MountDescribe(12));
    assert_eq!(client_back("Rb", phase), C::MountBuyPark);
    assert_eq!(client_back("Rv", phase), C::MountClosePanel);
    assert_eq!(client_back("Rp12", phase), C::MountDescribeInPark(12));
    assert_eq!(C::read("Rp12|3", phase).unwrap(), C::MountDescribeInPark(12), "the tail of the pen is not kept");
    assert_eq!(client_back("Rs500000", phase), C::MountSellPark(500_000));
    assert_eq!(client_back("Ro321", phase), C::MountRemoveObject(321));
    assert_eq!(client_back("Efp9", phase), C::PenMove { action: 'p', id: 9 });
    assert_eq!(client_back("Efg9", phase), C::PenMove { action: 'g', id: 9 });
}

#[test]
fn the_chat_extras_read_and_write_back() {
    let phase = ClientPhase::Normal;
    assert_eq!(client_back("BD", phase), C::AskDate);
    assert_eq!(client_back("BWFulano", phase), C::WhoIs("Fulano".into()));
    assert_eq!(client_back("BW", phase), C::WhoIs(String::new()));
    assert_eq!(client_back("BYA", phase), C::SetState('A'));
    assert_eq!(client_back("BYI", phase), C::SetState('I'));
    assert_eq!(client_back("BS12", phase), C::Smiley(12));
    assert_eq!(client_back("cC+%", phase), C::Channel { on: true, channel: '%' });
    assert_eq!(client_back("cC-:", phase), C::Channel { on: false, channel: ':' });
    assert_eq!(server_back("BD2026|11|17"), S::ServerDate { year: 2026, month: 11, day: 17 });
    assert_eq!(server_back("BT1790000000000"), S::ServerTime(1_790_000_000_000));
    assert_eq!(
        server_back("BWKana|1|Fulano|45"),
        S::WhoIsAnswer { nickname: "ana".into(), name: "Fulano".into(), area: 45 }
    );
    assert_eq!(server_back("cS7|3"), S::SmileyShown { actor: 7, smiley: 3 });
    assert!(S::read("BD2026").is_err());
}

#[test]
fn the_alignment_and_conquest_messages_read_and_write_back() {
    let phase = ClientPhase::Normal;
    assert_eq!(client_back("Cb", phase), C::ConquestBalance);
    assert_eq!(client_back("CB", phase), C::ConquestBonus);
    assert_eq!(client_back("CWJ", phase), C::ConquestWorld('J'));
    assert_eq!(client_back("CWV", phase), C::ConquestWorld('V'));
    assert_eq!(client_back("CIJ", phase), C::PrismInfo);
    assert_eq!(client_back("CFJ", phase), C::PrismJoin);
    assert_eq!(client_back("GP*", phase), C::Wings('*'));
    assert_eq!(client_back("GP+", phase), C::Wings('+'));
    assert_eq!(client_back("GP-", phase), C::Wings('-'));
    assert_eq!(server_back("ZC2"), S::AlignmentChanged(2));
    assert_eq!(server_back("GIP125"), S::WingsCost(125));
    assert_eq!(server_back("Cb12;40"), S::ConquestBalance { world: 12, area: 40 });
    assert_eq!(S::read("Cb12.0;40.0").unwrap(), S::ConquestBalance { world: 12, area: 40 }, "the game writes decimals");
    assert_eq!(server_back("CB5,5,5;3,3,3;5,5,5"), S::ConquestBonus { world: 5, rank: 3 });
    assert_eq!(server_back("CW1|3|2|a"), S::ConquestWorld("1|3|2|a".into()));
    assert_eq!(server_back("CIJ-3"), S::PrismState("-3".into()));
    assert_eq!(server_back("CA10294|5|-3"), S::PrismNotice("A10294|5|-3".into()));
    assert_eq!(server_back("CP+-9|2;1111"), S::PrismNotice("P+-9|2;1111".into()));
    assert!(S::read("Cb12").is_err());
    assert!(S::read("CB5,5,5").is_err());
    assert!(S::read("ZCx").is_err());
}

#[test]
fn market_packets_round_trip() {
    use retro_protocol::market::{MarketLine, MarketListingEntry};
    let info = "1,10,100;1,9;1;2000;200;-1;1500";
    assert_eq!(server_back(&format!("ECK11|{info}")), S::MarketOpened { kind: 11, info: info.into() });
    assert_eq!(server_back("ECK10|x"), S::MarketOpened { kind: 10, info: "x".into() });
    assert_eq!(server_back("EHL1|9101;9102"), S::MarketCategory { category: 1, models: vec![9101, 9102] });
    assert_eq!(server_back("EHL9|"), S::MarketCategory { category: 9, models: vec![] });
    let line = MarketLine { line: 2, model: 9101, effects: "7e#1#2#3".into(), prices: [50, 0, 900] };
    assert_eq!(
        server_back("EHl9101|2;7e#1#2#3;50;;900;9101"),
        S::MarketLines { model: 9101, lines: vec![line.clone()] }
    );
    assert_eq!(server_back("EHm+2|9101|7e#1#2#3|50||900"), S::MarketLineAdd(line));
    assert_eq!(server_back("EHm-2"), S::MarketLineDel(2));
    assert_eq!(server_back("EHP9101|45"), S::MarketAverage { model: 9101, price: 45 });
    assert_eq!(server_back("EHSK"), S::MarketSearch(true));
    assert_eq!(server_back("EHS"), S::MarketSearch(false));
    let mine = MarketListingEntry { id: 5, quantity: 10, model: 9101, effects: "7e#1".into(), price: 300, hours: 72 };
    assert_eq!(server_back("EL5;10;9101;7e#1;300;72"), S::MarketMine(vec![mine]));
    assert_eq!(
        server_back("EmK+88|10|9101|7e#1|300|72"),
        S::MarketMoved { add: true, text: "88|10|9101|7e#1|300|72".into() }
    );
    assert_eq!(server_back("EmK-5"), S::MarketMoved { add: false, text: "5".into() });

    let p = ClientPhase::Normal;
    assert_eq!(client_back("EHT3", p), C::MarketCategory(3));
    assert_eq!(client_back("EHl9101", p), C::MarketLines(9101));
    assert_eq!(client_back("EHP9101", p), C::MarketAverage(9101));
    assert_eq!(client_back("EHS3|9101", p), C::MarketSearch { category: 3, model: 9101 });
    assert_eq!(client_back("EHB2|2|900", p), C::MarketBuy { line: 2, lot: 2, price: 900 });
    assert_eq!(client_back("EMO+88|3|1500", p), C::MarketPut { item: 88, lot: 3, price: 1500 });
    assert_eq!(client_back("EMO-5|1", p), C::TradeItem { add: false, item: 5, quantity: 1 });
    assert_eq!(client_back("EMO+88|3", p), C::TradeItem { add: true, item: 88, quantity: 3 });
    assert_eq!(C::read("ER11|", p).unwrap(), C::ExchangeRequest { kind: 11, target: 0 });
}

#[test]
fn merchants_book_shortcuts_and_obvijevans() {
    assert_eq!(server_back("Eq1|1|42"), S::MerchantTax(42));
    assert_eq!(
        server_back("EL7;3;9101;7e#1;500|8;1;9102;;60"),
        S::StoreList(vec![
            StoreLine { id: 7, quantity: 3, model: 9101, effects: "7e#1".into(), price: 500 },
            StoreLine { id: 8, quantity: 1, model: 9102, effects: String::new(), price: 60 },
        ])
    );
    assert_eq!(server_back("EW+"), S::PublicMode("+".into()));
    assert_eq!(server_back("EW-5"), S::PublicMode("-5".into()));
    assert_eq!(server_back("Ej+2"), S::BookJob("+2".into()));
    assert_eq!(
        server_back("EJ+2;5;Ana;40;1001;0;3;1;1,2,3;;0,0"),
        S::BookEntry("+2;5;Ana;40;1001;0;3;1;1,2,3;;0,0".into())
    );
    assert_eq!(server_back("OrA4;9101;7e#1"), S::ShortcutAdded { place: 4, model: 9101, effects: "7e#1".into() });
    assert_eq!(server_back("OrR4"), S::ShortcutRemoved(4));

    let p = ClientPhase::Normal;
    assert_eq!(client_back("Eq", p), C::MerchantTax);
    assert_eq!(client_back("EQ", p), C::MerchantConfirm);
    assert_eq!(client_back("EW+", p), C::PublicMode(true));
    assert_eq!(client_back("EW-", p), C::PublicMode(false));
    assert_eq!(client_back("EJF11", p), C::BookSearch(11));
    assert_eq!(client_back("EMO+88|300|1500", p), C::StoreAdd { item: 88, quantity: 300, price: 1500 });
    assert_eq!(C::read("ER6|", p).unwrap(), C::ExchangeRequest { kind: 6, target: 0 });
    assert_eq!(client_back("ER4|9", p), C::ExchangeRequest { kind: 4, target: 9 });
    assert_eq!(client_back("OD5|2", p), C::DropItem { id: 5, quantity: 2 });
    assert_eq!(client_back("Ox5|-1", p), C::ObviDissociate { id: 5, position: -1 });
    assert_eq!(client_back("Of5|1|9", p), C::ObviFeed { id: 5, position: 1, victim: 9 });
    assert_eq!(client_back("Os5|1|12", p), C::ObviSkin { id: 5, position: 1, skin: 12 });
    assert_eq!(client_back("OrA3;88", p), C::ShortcutAdd { place: 3, item: 88 });
    assert_eq!(client_back("OrM3;4", p), C::ShortcutMove { from: 3, to: 4 });
    assert_eq!(client_back("OrR3", p), C::ShortcutRemove(3));
}

#[test]
fn account_packets_of_the_character_list() {
    use retro_protocol::server::GiftEntry;
    let n = ClientPhase::Normal;
    assert_eq!(client_back("AFamigo", n), C::FriendServers("amigo".into()));
    assert_eq!(client_back("Agpt", n), C::Gifts("pt".into()));
    assert_eq!(client_back("AG9101|7", n), C::GiftAttribute { model: 9101, character: CharacterId(7) });
    assert!(C::read("AG9101", n).is_err(), "a gift needs its character");
    assert_eq!(client_back("Ai12ab", n), C::Identity("12ab".into()));
    assert_eq!(client_back("Ak1f", n), C::KeyIndex("1f".into()));
    assert_eq!(client_back("AR5", n), C::Revive(CharacterId(5)));
    assert_eq!(client_back("AP", n), C::RandomName);
    assert_eq!(client_back("AEi1|10|11", n), C::MimibioteAssociate { keep: 10, eat: 11 });
    assert_eq!(client_back("AEi0|10", n), C::MimibioteDissociate(10));
    assert!(C::read("AEi1|10", n).is_err());
    assert_eq!(client_back("HS", n), C::SwitchCharacter);

    assert_eq!(server_back("AF601,2;602,1;"), S::FriendServers(vec![(ServerId(601), 2), (ServerId(602), 1)]));
    assert_eq!(server_back("AF"), S::FriendServers(vec![]));
    assert_eq!(
        server_back("Ag1|9101|Titulo|Texto|DOFUS|1~2385~2~~7d#1#2#3#0d0+3;1~2386~1~~"),
        S::Gifts {
            first: 9101,
            title: "Titulo".into(),
            text: "Texto".into(),
            gifts: vec![
                GiftEntry { model: 0x2385, quantity: 2, effects: "7d#1#2#3#0d0+3".into() },
                GiftEntry { model: 0x2386, quantity: 1, effects: String::new() },
            ],
        }
    );
    assert_eq!(server_back("AG"), S::GiftsDone);
    assert_eq!(server_back("APKBraselor"), S::RandomName("Braselor".into()));
    assert_eq!(server_back("HSabcDEF123"), S::SwitchToken("abcDEF123".into()));
}

#[test]
fn the_prism_menu_request_and_the_menu_are_read_and_written() {
    assert_eq!(C::read("GA512", ClientPhase::Normal).unwrap(), C::PrismMenu);
    assert_eq!(C::PrismMenu.write(), "GA512");
    assert_eq!(server_back("Wp10294|10294;0|7411;*"), S::PrismMenu("10294|10294;0|7411;*".into()));
}

#[test]
fn the_wedding_answers_are_read_and_written() {
    assert_eq!(C::read("GA6181", ClientPhase::Normal).unwrap(), C::WeddingAnswer(true));
    assert_eq!(C::read("GA6180", ClientPhase::Normal).unwrap(), C::WeddingAnswer(false));
    assert_eq!(C::read("GA619", ClientPhase::Normal).unwrap(), C::WeddingAnswer(false));
    assert_eq!(C::WeddingAnswer(true).write(), "GA6181");
    assert_eq!(C::WeddingAnswer(false).write(), "GA619");
}

#[test]
fn the_prism_attack_the_challenge_target_and_the_flag_are_read_and_written() {
    assert_eq!(C::read("GA91277", ClientPhase::Normal).unwrap(), C::PrismAttack(77));
    assert_eq!(C::PrismAttack(77).write(), "GA91277");
    assert_eq!(C::read("GA912-105", ClientPhase::Normal).unwrap(), C::PrismAttack(-105));
    assert_eq!(C::PrismAttack(-105).write(), "GA912-105");
    assert_eq!(C::read("Gdi12", ClientPhase::Normal).unwrap(), C::ChallengeTarget(12));
    assert_eq!(C::ChallengeTarget(12).write(), "Gdi12");
    assert_eq!(C::read("Gf310", ClientPhase::Normal).unwrap(), C::FlagCell(CellId(310)));
    assert_eq!(C::FlagCell(CellId(310)).write(), "Gf310");
    assert_eq!(C::read("GF", ClientPhase::Normal).unwrap(), C::Release);
}
