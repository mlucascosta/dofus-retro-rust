//! C9: typed lang. Synthetic here; real counts behind `DOFUS_RETRO_IDIOMA` (folder with `versions_pt.txt` and
//! `swf/`), checked against the client dossier.

use retro_data::destination::lang_from_json;
use retro_data::lang::{read_versions, LangFile};
use retro_data::typed_lang::*;

fn lang(json: &str) -> LangFile {
    lang_from_json(&format!(r#"{{"formato":"idioma-1","variaveis":{json}}}"#)).unwrap()
}

#[test]
fn a_subarea_name_loses_the_internal_double_slash_mark() {
    let m = Maps::read(&lang(
        r#"{"MA":{"m":{"9":{"x":0,"y":3,"sa":4},"10":{"x":1,"y":3,"sa":5}},
            "sa":{"4":{"n":"//Sala do Templo","a":1},"5":{"n":"Vale","a":1}},
            "a":{"1":{"n":"Incarnam","sua":0}},"sua":{"0":"Mundo"}}}"#,
    ));
    assert_eq!(m.subareas[&4].name, "Sala do Templo");
    assert_eq!(m.describe(9), Some(("Incarnam (Sala do Templo)".into(), 0, 3)));
    assert_eq!(m.subareas[&5].name, "Vale", "a name without the mark does not change");
}

#[test]
fn synthetic_kinds() {
    let m = Maps::read(&lang(
        r#"{"MA":{"m":{"7":{"x":-3,"y":4,"sa":2},"8":{"x":1}},"sa":{"2":{"n":"Vale","a":1,"m":[5]}},
            "a":{"1":{"n":"Terra","sua":0}},"sua":{"0":"Mundo"}}}"#,
    ));
    assert_eq!(m.maps[&7], WorldMap { id: 7, x: -3, y: 4, subarea: 2 });
    assert_eq!(m.ignored, 1);
    assert_eq!(m.subareas[&2].musics, vec![5]);
    assert_eq!(m.describe(7), Some(("Terra (Vale)".into(), -3, 4)));

    let a = Audio::read(&lang(
        r#"{"AUM":[null,{"f":"a.mp3","l":true,"v":80,"o":0,"s":false}],"AUE":[null,null,{"f":"b","l":false,"v":200}],
            "AUA":[null,{"bg":[2],"n":[1,3],"mind":5,"maxd":9}],"AUMC":{"FIGHT_X":1},"AUEC":{},"AUAC":{"E":1}}"#,
    ));
    assert!(a.musics[&1].looped);
    assert_eq!(a.effects[&2].volume, 100);
    assert_eq!(a.ambiences[&1].sporadic, vec![1, 3]);
    assert_eq!(a.music_names["FIGHT_X"], 1);

    let c = breeds(&lang(r#"{"G":{"3":{"sn":"Curto","ln":"Longo","d":"Desc","s":[1,2]}}}"#));
    assert_eq!(c[&3].spells, vec![1, 2]);
    let i = Items::read(&lang(r#"{"I":{"u":{"10":{"n":"Hat","t":16,"g":44,"l":3}},"t":{"16":{"n":"Hats"}}}}"#));
    assert_eq!((i.items[&10].gfx, i.kinds[&16].as_str()), (44, "Hats"));
    let f = spells(&lang(r#"{"S":{"1":{"n":"Golpe","d":"Bate"}}}"#));
    assert_eq!(f[&1].name, "Golpe");
    assert!(f[&1].levels.is_empty());
}

#[test]
fn synthetic_spell_levels() {
    // made-up spell with two levels; the second one is broken (20 positions) and is skipped and counted
    let ok = r#"[[[91,2,4,null,0,0,"","1d3+1"],[100,1,null,null,2,25,"","0d0+1"]],null,3,1,5,40,0,false,true,true,
                 false,0,2,1,3,"PaCb",[],[7,8],5,true,321]"#;
    let short = r#"[[],null,3,1,5,40,0,false,true,true,false,0,2,1,3,"Pa",[],[],5,true]"#;
    let (s, ignored) =
        spells_counted(&lang(&format!(r#"{{"S":{{"9":{{"n":"Faisca","d":"","l1":{ok},"l2":{short}}}}}}}"#)));
    assert_eq!(ignored, 1);
    let l = s[&9].level(1).expect("level 1");
    assert_eq!(s[&9].levels.len(), 1);
    assert_eq!((l.ap_cost, l.range_min, l.range_max, l.critical_hit, l.critical_failure), (3, 1, 5, 40, 0));
    assert!(!l.line_only && l.line_of_sight && l.free_cell && !l.boostable_range && l.failure_ends_turn);
    assert_eq!((l.casts_per_turn, l.casts_per_target, l.cooldown, l.required_level, l.id), (2, 1, 3, 5, 321));
    assert_eq!(l.effects.len(), 2);
    assert!(l.critical_effects.is_empty());
    assert_eq!(l.effects[0].params, [Some(2), Some(4), None]);
    assert_eq!((l.effects[1].effect, l.effects[1].turns, l.effects[1].chance), (100, 2, 25));
    assert_eq!(l.effects[0].dice, "1d3+1");
    assert_eq!((l.zone(0), l.zone(1), l.zone(2)), (Some("Pa"), Some("Cb"), None));
    assert_eq!(l.forbidden_states, vec![7, 8]);
}

#[test]
fn synthetic_monsters_dialogs_npcs() {
    let m = Monsters::read(&lang(
        r#"{"M":{"31":{"n":"Bloco Bravo","g":12,"b":2,"a":-1,"d":false,"k":true,"s":false,
                 "g1":{"l":1,"r":[1,2,3,4,5,6,7]},"g2":{"l":3,"r":[0,0,0,0,0,0,0],"lp":40,"ap":6,"mp":3}},
                 "32":{"g":12}},
            "MR":{"-1":{"n":"No race","s":"0"},"2":{"n":"Blocks","s":"1"}},"MSR":{"1":{"n":"Shapes","s":"1"}}}"#,
    ));
    assert_eq!(m.ignored, 1, "no name: skipped");
    let b = &m.monsters[&31];
    assert_eq!((b.sprite, b.race, b.alignment, b.undeciphered_flags), (12, 2, -1, [false, true, false]));
    assert_eq!(b.grades.len(), 2);
    assert_eq!(b.grades[0].resistances, [1, 2, 3, 4, 5, 6, 7]);
    assert_eq!((b.grades[1].level, b.grades[1].life, b.grades[1].ap, b.grades[1].mp), (3, Some(40), Some(6), Some(3)));
    assert_eq!(b.grades[0].life, None);
    assert_eq!(m.races[&-1].parent, Some(0));
    assert_eq!(m.races[&2].parent, Some(1));
    assert_eq!(m.super_races[&1].name, "Shapes");

    let d = Dialogs::read(&lang(r#"{"D":{"q":{"5":"Want a block?"},"a":{"7":"Yes","8":"No"}}}"#));
    assert_eq!((d.questions[&5].as_str(), d.answers.len()), ("Want a block?", 2));
    let n = Npcs::read(&lang(
        r#"{"N":{"d":{"4":{"n":"Vendedor de Blocos","a":[1,3]},"5":{"n":"Mudo"}},"a":{"1":"Comprar","3":"Falar"}}}"#,
    ));
    assert_eq!(n.npcs[&4].actions, vec![1, 3]);
    assert!(n.npcs[&5].actions.is_empty());
    assert_eq!(n.actions[&3], "Falar");
}

#[test]
fn real_counts() {
    let Some(folder) = std::env::var_os("DOFUS_RETRO_IDIOMA").map(std::path::PathBuf::from) else {
        eprintln!("DOFUS_RETRO_IDIOMA not set: skipped");
        return;
    };
    let versions = read_versions(&std::fs::read_to_string(folder.join("versions_pt.txt")).unwrap());
    let open = |kind: &str| {
        let v = versions.iter().find(|v| v.kind == kind && v.language == "pt").expect(kind);
        LangFile::open(folder.join("swf").join(v.file_name())).unwrap()
    };
    let m = Maps::read(&open("maps"));
    let a = Audio::read(&open("audio"));
    let c = breeds(&open("classes"));
    let i = Items::read(&open("items"));
    let (f, bad_levels) = spells_counted(&open("spells"));
    let mo = Monsters::read(&open("monsters"));
    let d = Dialogs::read(&open("dialog"));
    let n = Npcs::read(&open("npc"));
    let levels: usize = f.values().map(|s| s.levels.len()).sum();
    eprintln!(
        "spell levels {levels} (skipped {bad_levels}); monsters {} (ignored {}), grades {}, races {}, super races {}; \
         questions {}, answers {}; npcs {}, npc actions {}",
        mo.monsters.len(),
        mo.ignored,
        mo.monsters.values().map(|m| m.grades.len()).sum::<usize>(),
        mo.races.len(),
        mo.super_races.len(),
        d.questions.len(),
        d.answers.len(),
        n.npcs.len(),
        n.actions.len()
    );
    eprintln!(
        "maps {} (ignored {}), subareas {}, areas {}, superareas {}; musics {}, effects {}, ambiences {}; \
         breeds {}; items {}, kinds {}; spells {}",
        m.maps.len(),
        m.ignored,
        m.subareas.len(),
        m.areas.len(),
        m.superareas.len(),
        a.musics.len(),
        a.effects.len(),
        a.ambiences.len(),
        c.len(),
        i.items.len(),
        i.kinds.len(),
        f.len()
    );
    // client dossier (03, chapter 4): ~9,350 maps, 373 subareas, 48 areas, 12 breeds, ~11,640 items,
    // 124 item kinds, ~1,790 spells; sounds (07): 42 musics in the file, 766 numbered effects
    assert!((9300..9400).contains(&m.maps.len()));
    assert_eq!((m.subareas.len(), m.areas.len(), c.len(), i.kinds.len()), (373, 48, 12, 124));
    assert!((11600..11700).contains(&i.items.len()));
    assert!((1750..1800).contains(&f.len()));
    assert_eq!(a.effects.len(), 766);
    assert!(c.values().all(|k| !k.short_name.is_empty() && !k.spells.is_empty()));
    // client dossier: 1,553 monsters, 78 races, 20 super races, 1,190 NPCs (+1 empty entry 0), 8 NPC actions;
    // the dialog counts of the dossier (7,365 / 6,842) are from an older reading: the current file has more
    assert_eq!((mo.monsters.len(), mo.ignored, mo.races.len(), mo.super_races.len()), (1553, 0, 78, 20));
    assert!(mo.monsters.values().all(|m| m.grades.len() >= 5));
    assert_eq!(bad_levels, 0);
    assert!(f.values().all(|s| !s.levels.is_empty()));
    assert!(d.questions.len() > 7000 && d.answers.len() > 6500);
    assert_eq!((n.npcs.len(), n.actions.len()), (1191, 8));
}

#[test]
fn shortcuts_read_actions_groups_keyboards_and_keys() {
    let s = Shortcuts::read(&lang(
        r#"{"SH":{"CHARAC":{"c":5,"d":"Características","k":"","s":true},"CODE_CLEAR":{"c":7,"d":"Apagar","k":"","s":false}},
            "SSC":[null,{"d":"Menus","i":5,"o":5},{"d":"Porta","i":7,"o":7}],
            "SST":[null,null,null,{"d":"Teclado B","i":3}],
            "SSK":{"3|CHARAC":{"c":0,"d":"CHARAC","k":67,"o":true,"s":"c"},
                   "3|CODE_CLEAR":{"c":0,"c2":0,"d":"CODE_CLEAR","k":32,"k2":46,"s":"Espaço","s2":"Del"},
                   "bad":{"k":1}}}"#,
    ));
    assert_eq!(
        s.actions["CHARAC"],
        ShortcutAction { name: "CHARAC".into(), description: "Características".into(), category: 5, special: true }
    );
    assert!(!s.actions["CODE_CLEAR"].special);
    assert_eq!(s.categories[&7], ("Porta".to_owned(), 7));
    assert_eq!(s.keyboards[&3], "Teclado B");
    let clear = &s.keys[&(3, "CODE_CLEAR".to_owned())];
    assert_eq!(clear.codes, [Some(32), Some(46)]);
    assert_eq!(clear.labels, ["Espaço".to_owned(), "Del".to_owned()]);
    assert_eq!(s.keys[&(3, "CHARAC".to_owned())].codes, [Some(67), None]);
    assert_eq!(s.keys.len(), 2, "a key that does not name a keyboard is skipped");
}
