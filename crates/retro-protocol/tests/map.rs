//! Map messages (C7): round trip with hand-built synthetic samples, tolerant parsing, and parsing of a real capture
//! (behind `DOFUS_RETRO_CAPTURA`: file with one server message per line, optionally prefixed with `<< `, as the step
//! probe prints).

use retro_protocol::ids::*;
use retro_protocol::map::*;
use retro_protocol::ServerMessage as S;

fn back(text: &str) -> S {
    let m = S::read(text).unwrap_or_else(|e| panic!("{text}: {e}"));
    assert_eq!(m.write(), text, "write(read(x)) != x");
    m
}

#[test]
fn character_on_map() {
    let t = "GM|+212;3;0;77;Fulano;9;90^100;1;0,0,0,78;ff0000;-1;a0b0c;1f4,2a,,,;0;;;;;0;;0;";
    let S::MapActors(v) = back(t) else { panic!() };
    let ActorChange::Enter(a) = &v[0] else { panic!() };
    assert_eq!(a.cell(), Some(CellId(212)));
    assert_eq!(a.direction(), Some(3));
    assert_eq!(a.id(), Some(77));
    assert_eq!(a.name(), "Fulano");
    assert_eq!(a.kind(), Some(ActorKind::Character { breed: 9 }));
    assert_eq!(a.sprite().unwrap().sprite, SpriteId(90));
    assert_eq!(a.gender(), Some(1));
    assert_eq!(a.colors(), Some([Color(Some(0xff0000)), Color(None), Color(Some(0xa0b0c))]));
    assert_eq!(a.accessories(), vec![Some(0x1f4), Some(0x2a), None, None, None]);
    assert_eq!(a.mount(), None);
}

#[test]
fn constructors_match_parsing() {
    let colors = [Color(Some(0x123456)), Color(None), Color(Some(1))];
    let p = Actor::character(5, "Bloco", 8, 0, CellId(300), 1, SpriteId(80), colors, &[None, Some(0x10)]);
    let m = S::MapActors(vec![ActorChange::Enter(p.clone()), ActorChange::Leave(9)]);
    let S::MapActors(v) = back(&m.write()) else { panic!() };
    assert_eq!(v[0], ActorChange::Enter(p.clone()));
    assert_eq!(v[1], ActorChange::Leave(9));
    assert_eq!(p.colors(), Some(colors));
    assert_eq!(p.accessories(), vec![None, Some(0x10), None, None, None]);
    assert_eq!(p.cell(), Some(CellId(300)));

    let n = Actor::npc(-1, 33, CellId(100), 2, SpriteId(9001));
    assert_eq!(n.kind(), Some(ActorKind::Npc));
    assert_eq!(n.name(), "33");
    assert_eq!(n.colors(), Some([Color(None); 3]));

    let g = Actor::monster_group(-2, CellId(150), 4, &[(31, SpriteId(1001), 3), (32, SpriteId(1002), 5)]);
    assert_eq!(g.kind(), Some(ActorKind::MonsterGroup));
    let f: Vec<u32> = g.sprites().iter().map(|f| f.sprite.0).collect();
    assert_eq!(f, vec![1001, 1002]);
    let t = S::MapActors(vec![ActorChange::Enter(n), ActorChange::Change(g)]).write();
    back(&t);
}

#[test]
fn different_scale_and_unknown_kinds() {
    let f = ScaledSprite::read("1234^80x120").unwrap();
    assert_eq!(f.scale, (80, 120));
    assert_eq!(f.write(), "1234^80x120");
    let S::MapActors(v) = back("GM|+10;0;0;-5;x;-9;77^100;a;b;c|qualquer coisa||-12") else { panic!() };
    let ActorChange::Enter(a) = &v[0] else { panic!() };
    assert_eq!(a.kind(), Some(ActorKind::Other(-9)));
    assert_eq!(a.colors(), None);
    assert_eq!(v[1], ActorChange::Raw("qualquer coisa".into()));
    assert_eq!(v[2], ActorChange::Raw(String::new()));
    assert_eq!(v[3], ActorChange::Leave(12));
    // unreadable fields do not break the message
    let S::MapActors(v) = back("GM|+x;y;z") else { panic!() };
    let ActorChange::Enter(a) = &v[0] else { panic!() };
    assert_eq!((a.cell(), a.direction(), a.kind()), (None, None, None));
}

#[test]
fn map_objects() {
    assert_eq!(
        back("GDF|120;2;1|133;3;0|140;1"),
        S::MapObjects(vec![
            InteractiveState { cell: CellId(120), state: 2, interactive: Some(true) },
            InteractiveState { cell: CellId(133), state: 3, interactive: Some(false) },
            InteractiveState { cell: CellId(140), state: 1, interactive: None },
        ])
    );
    let S::GroundObject(o) = back("GDO+201;2411;0") else { panic!() };
    assert!(o.placed);
    assert_eq!((o.cell, o.model()), (CellId(201), Some(2411)));
    let S::GroundObject(o) = back("GDO-201") else { panic!() };
    assert!(!o.placed && o.rest.is_empty());
    assert_eq!(back("GDFxyz"), S::Unknown("GDFxyz".into()));
    assert_eq!(back("fC2"), S::FightsOnMap(2));
    let flag = "Gc+1;4|1;120;0;-1|-3;150;1;-1";
    let side = |id, cell, look: &str| retro_protocol::map::FlagSide { id, cell, look: look.into() };
    assert_eq!(back(flag), S::FightFlag { kind: 4, chief: side(1, 120, "0;-1"), other: side(-3, 150, "1;-1") });
    assert_eq!(back("Gc-1"), S::FightFlagGone(1));
}

#[test]
fn cell_change() {
    assert_eq!(
        back("GDC98;Hhaaeaaaaa800;1"),
        S::CellChange { cell: CellId(98), data: "Hhaaeaaaaa800".into(), permanent: true }
    );
    assert_eq!(back("GDCx;Hhaaeaaaaa0;1"), S::Unknown("GDCx;Hhaaeaaaaa0;1".into()));
}

#[test]
fn stats_pods_spells() {
    let a = Stats::minimal((55, 60), 6, 3, 1234);
    let S::Stats(b) = back(&S::Stats(a.clone()).write()) else { panic!() };
    assert_eq!(b, a);
    assert_eq!(b.life(), Some((55, 60)));
    assert_eq!(b.ap().unwrap().value(), 6);
    assert_eq!(b.mp().unwrap().value(), 3);
    assert_eq!(b.kamas(), Some(1234));
    assert_eq!(b.experience(), Some((0, 0, 110)));
    assert_eq!(b.traits().len(), 6);
    // extra groups (resistances) stay as they came
    let S::Stats(c) = back("As1,0,2|5|0|0|0~0,0,0,0,0,0|10,20|1,2|3|4|6,1,0,0,7|3,0,0,0,3|1,1,1,1|9,9,9,9,9") else {
        panic!()
    };
    assert_eq!(c.ap().unwrap().value(), 7);
    assert_eq!(c.traits()[1].value(), 9); // the fifth number, when present, is the total
    assert_eq!(c.traits()[0].value(), 4);

    assert_eq!(back("Ow120|1000"), S::Pods { used: 120, max: 1000 });
    let S::Spells(f) = back("SL161~1~1;162~2~2;163~1~7e") else { panic!() };
    assert_eq!(f.len(), 3);
    assert_eq!((f[0].id, f[0].level, f[0].in_bar()), (161, 1, Some(1)));
    assert_eq!(f[2].in_bar(), None);
    assert_eq!(back("SL"), S::Spells(vec![]));
}

#[test]
fn info_and_chat() {
    assert_eq!(back("Im0153;1.2.3.4"), S::Info { code: "0153".into(), params: Some("1.2.3.4".into()) });
    assert_eq!(back("Im189"), S::Info { code: "189".into(), params: None });
    assert_eq!(
        back("cMK|77|Fulano|olá, mundo|"),
        S::Chat(ChatMessage {
            channel: String::new(),
            id: 77,
            name: "Fulano".into(),
            text: "olá, mundo".into(),
            extra: vec![String::new()]
        })
    );
    let S::Chat(c) = back("cMK?|9|Outro|vendo coisas") else { panic!() };
    assert_eq!((c.channel.as_str(), c.text.as_str()), ("?", "vendo coisas"));
    assert!(S::read("cMK|x|y").is_err());
}

#[test]
fn real_capture() {
    let Some(file) = std::env::var_os("DOFUS_RETRO_CAPTURA") else {
        eprintln!("DOFUS_RETRO_CAPTURA not set: skipped");
        return;
    };
    let text = std::fs::read_to_string(file).expect("captura");
    let (mut read, mut unknown) = (0, 0);
    for line in text.lines() {
        let l = line.strip_prefix("<< ").unwrap_or(line).trim_end_matches('\r');
        if l.is_empty() || l.starts_with(">>") {
            continue;
        }
        let m = S::read(l).unwrap_or_else(|e| panic!("{l}: {e}"));
        assert_eq!(m.write(), l);
        read += 1;
        if matches!(m, S::Unknown(_)) {
            unknown += 1;
        }
    }
    eprintln!("capture: {read} messages read without error ({unknown} unknown)");
}

#[test]
fn worn_equipment_shows_in_each_stat_part_and_totals() {
    let sheet = Stats::minimal((60, 60), 6, 3, 0).with_equipment(&Equipment {
        ap: 2,
        mp: 1,
        initiative: 5,
        prospecting: 20,
        traits: [0, 7, 0, 0, 0, 3],
    });
    assert_eq!(sheet.ap().map(|s| (s.base, s.equipment, s.value())), Some((6, 2, 8)));
    assert_eq!(sheet.mp().map(|s| s.value()), Some(4));
    assert_eq!(sheet.initiative(), Some(105));
    assert_eq!(sheet.prospecting(), Some(120));
    let traits = sheet.traits();
    assert_eq!((traits[1].equipment, traits[5].equipment, traits[0].value()), (7, 3, 0));
    assert_eq!(back(&format!("As{}", sheet.write())), S::Stats(sheet));
}

#[test]
fn base_traits_show_in_the_base_part_and_keep_the_equipment() {
    let sheet = Stats::minimal((60, 60), 6, 3, 0)
        .with_equipment(&Equipment { traits: [0, 0, 0, 0, 0, 3], ..Equipment::default() })
        .with_base_traits(&[0, 0, 0, 0, 0, 20]);
    let traits = sheet.traits();
    assert_eq!((traits[5].base, traits[5].equipment, traits[5].value()), (20, 3, 23));
    assert_eq!(traits[0].value(), 0);
}

#[test]
fn the_alignment_of_the_sheet_and_of_the_actor_read_and_write_back() {
    let plain = Stats::minimal((55, 60), 6, 3, 0);
    assert_eq!(plain.alignment(), Some(SheetAlignment::default()));
    let given = SheetAlignment { side: 2, level: 1, grade: 4, honor: 3100, dishonor: 1, wings: true };
    let sheet = plain.with_alignment(&given);
    assert_eq!(sheet.groups[4], "2~2,1,4,3100,1,1");
    let S::Stats(back_again) = back(&S::Stats(sheet).write()) else { panic!() };
    assert_eq!(back_again.alignment(), Some(given));
    assert_eq!(Stats::read("As0|0|0|0|oops").alignment(), None);

    let mut actor = Actor::character(5, "Bloco", 8, 0, CellId(300), 1, SpriteId(80), [Color::NONE; 3], &[]);
    assert_eq!(actor.alignment(), Some((0, 0, false)));
    actor.set_alignment(1, 3, true);
    assert_eq!(actor.fields[8], "1,0,3,0,1");
    assert_eq!(actor.alignment(), Some((1, 3, true)));
    actor.set_alignment(1, 0, false);
    assert_eq!(actor.fields[8], "1,0,0,0");
}

#[test]
fn a_character_actor_takes_and_loses_the_look_of_its_mount() {
    let mut a = Actor::character(1, "Bow", 2, 0, CellId(10), 1, SpriteId(20), [Color::NONE; 3], &[]);
    assert_eq!(a.mount(), None);
    a.set_mount("10,-1,-1,-1");
    assert_eq!(a.mount(), Some("10,-1,-1,-1"));
    assert_eq!(Actor::read(&a.write()).mount(), Some("10,-1,-1,-1"));
    a.set_mount("");
    assert_eq!(a.mount(), None);
}
