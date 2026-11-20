//! Round trip of the character messages (`17-personagem.md`), with hand-built protocol texts.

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
