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
