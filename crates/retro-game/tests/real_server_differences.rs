//! Differences found playing against the reference server (`31-tutorial.md`): the server notices become the lang
//! text, and the server list puts the servers that are up first.

use retro_game::state::GameState;
use retro_game::texts::server_notice;
use retro_game::ui::Ui;
use retro_protocol::ids::ServerId;
use retro_protocol::server::ServerStatus;
use retro_protocol::ServerMessage as S;
use std::collections::BTreeMap;

fn templates() -> BTreeMap<String, String> {
    [
        ("INFOS_152", "Última entrada em %3/%2/%1 pelo endereço %6"),
        ("INFOS_153", "Seu endereço atual é %1."),
        ("ERROR_89", "Boas-vindas ao <b>mundo</b>!\nVolte sempre. "),
        ("PVP_1", "Lado %1"),
        ("INFOS_8", "Você ganhou %1 ponto{~ps} de experiência."),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.to_owned()))
    .collect()
}

#[test]
fn the_notice_code_picks_the_kind_and_the_number() {
    let t = templates();
    assert_eq!(
        server_notice(&t, "0152", Some("2026~11~23~12~07~127.0.0.1")),
        "Última entrada em 23/11/2026 pelo endereço 127.0.0.1"
    );
    assert_eq!(server_notice(&t, "0153", Some("127.0.0.1")), "Seu endereço atual é 127.0.0.1.");
    assert_eq!(server_notice(&t, "189", None), "Boas-vindas ao mundo! Volte sempre.");
    assert_eq!(server_notice(&t, "21", Some("3")), "Lado 3");
    // the plural mark follows the number
    assert_eq!(server_notice(&t, "08", Some("105")), "Você ganhou 105 pontos de experiência.");
    assert_eq!(server_notice(&t, "08", Some("1")), "Você ganhou 1 ponto de experiência.");
    assert_eq!(retro_game::texts::lang_marks("um{~sa}{~pb}{~fc}{~xd}", true), "umbd");
    // no template, unknown kind or no number: the raw code stays, so nothing is lost
    assert_eq!(server_notice(&t, "0999", Some("x")), "0999 (x)");
    assert_eq!(server_notice(&t, "9001", None), "9001");
    assert_eq!(server_notice(&t, "0", None), "0");
}

#[test]
fn the_notice_goes_through_the_game_state() {
    let mut g = GameState::new(1);
    g.notice_texts = templates();
    g.apply(&S::Info { code: "0153".into(), params: Some("10.0.0.2".into()) });
    assert_eq!(g.infos.last().map(String::as_str), Some("Seu endereço atual é 10.0.0.2."));
}

#[test]
fn the_servers_that_are_up_come_first_and_are_chosen() {
    let mut ui = Ui::new(None);
    let mut g = GameState::new(1);
    let status = |id: u16, state: u8| ServerStatus { id: ServerId(id), state, completeness: 0, can_enter: true };
    let list = vec![status(612, 0), status(613, 0), status(614, 0), status(616, 0), status(617, 0), status(601, 1)];
    ui.message(&S::ServerStatuses(list), &mut g);
    ui.message(&S::AccountServers { subscription_ms: 0, servers: vec![(ServerId(601), 1)] }, &mut g);
    let ids: Vec<u16> = ui.servers.iter().map(|s| s.id.0).collect();
    assert_eq!(ids, [601, 612, 613, 614, 616, 617]);
    assert_eq!(ui.servers[ui.selected].id, ServerId(601));
}

#[test]
fn the_extra_clip_of_an_npc_comes_with_it_and_changes() {
    use retro_protocol::map::ActorChange;
    // an NPC with the quest mark 4 in the field after the accessories, and one without
    let m = S::read(
        "GM|+214;1;0;-1;7;-4;30^100;0;ff0000;2d0000;130000;0,0,0,0,0;4;0|+300;1;0;-2;8;-4;30^100;0;0;0;0;,,,,;;0",
    )
    .unwrap();
    let S::MapActors(v) = &m else { panic!("{m:?}") };
    let clips: Vec<Option<u32>> = v
        .iter()
        .map(|c| match c {
            ActorChange::Enter(a) => a.extra_clip(),
            _ => None,
        })
        .collect();
    assert_eq!(clips, [Some(4), None]);

    for (text, clip, actor) in [("GX-|-2", None, -2), ("GX3|-1", Some(3), -1)] {
        let read = S::read(text).unwrap();
        assert_eq!(read, S::NpcExtraClip { clip, actor });
        assert_eq!(read.write(), text);
    }

    let mut g = GameState::new(1);
    g.apply(&m);
    assert_eq!(g.actors[&-1].extra_clip, Some(4));
    g.apply(&S::read("GX-|-1").unwrap());
    assert_eq!(g.actors[&-1].extra_clip, None);
    g.apply(&S::read("GX6|-2").unwrap());
    assert_eq!(g.actors[&-2].extra_clip, Some(6));
}

/// The chat area of the HUD shows the newest lines: with more lines than fit, the oldest scroll out (the notice of a
/// quest started arrived as the fifth line and was cut off).
#[test]
fn the_chat_area_keeps_the_newest_lines_in_view() {
    use retro_game::resources::{Resources, PROGRAM_FOLDER};
    use retro_game::scene::{Drawing, Scene};
    use retro_game::template::{draw, Fill, Fills};
    use serde_json::json;
    let p = std::env::temp_dir().join(format!("retro-chat-area-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    retro_game::synthetic::write_pack(&p).unwrap();
    let folder = p.join(PROGRAM_FOLDER).join("moldes");
    std::fs::create_dir_all(&folder).unwrap();
    let area = |name: &str, kind: &str| {
        json!({"formato": "leiaute-1", "tela": name, "quadros": 1, "componentes": [
            {"nome": "_taChat", "profundidade": 1, "tipo": kind, "simbolo": 1, "x": 0.0, "y": 0.0, "escala": [1.0, 1.0],
             "giro": [0.0, 0.0], "caixa": [0.0, 0.0, 200.0, 30.0], "largura": 200.0, "altura": 30.0,
             "tamanho": [200.0, 30.0], "parametros": {}, "cor": null, "arte": null}]})
    };
    std::fs::write(folder.join("ChatTest.json"), area("ChatTest", "ChatArea").to_string()).unwrap();
    std::fs::write(folder.join("BoxTest.json"), area("BoxTest", "TextArea").to_string()).unwrap();
    let mut rec = Resources::open(&p, "pt").unwrap();
    let lines: Vec<String> = (1..=5).map(|n| format!("linha {n}")).collect();
    let mut fills = Fills::default();
    fills.set("_taChat", Fill::Lines { lines, selected: None });
    let shown = |rec: &mut Resources, name: &str| {
        let mut scene = Scene::new(742, 556, [0, 0, 0, 255]);
        draw(&mut scene, rec, name, (0.0, 0.0), &fills, 0).expect("template");
        scene
            .items()
            .into_iter()
            .filter_map(|(_, d)| if let Drawing::Label { text, .. } = d { Some(text.clone()) } else { None })
            .collect::<Vec<_>>()
    };
    let chat = shown(&mut rec, "ChatTest");
    assert!(!chat.is_empty() && chat.len() < 5, "{chat:?}");
    assert_eq!(chat.last().map(String::as_str), Some("linha 5"), "{chat:?}");
    assert!(!chat.contains(&"linha 1".to_owned()));
    // other boxes of lines still start at the first one
    let other = shown(&mut rec, "BoxTest");
    assert_eq!(other.first().map(String::as_str), Some("linha 1"), "{other:?}");
    let _ = std::fs::remove_dir_all(&p);
}

#[test]
fn a_long_chat_line_breaks_inside_the_chat_box() {
    use retro_game::font::width;
    use retro_game::resources::{Resources, PROGRAM_FOLDER};
    use retro_game::scene::{Drawing, Scene};
    use retro_game::template::{draw, Fill, Fills};
    use serde_json::json;
    let p = std::env::temp_dir().join(format!("retro-chat-wrap-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    retro_game::synthetic::write_pack(&p).unwrap();
    let folder = p.join(PROGRAM_FOLDER).join("moldes");
    std::fs::create_dir_all(&folder).unwrap();
    // a chat box 200 px wide and 100 px tall: five rows of 20 px
    let chat = json!({"formato": "leiaute-1", "tela": "ChatWrap", "quadros": 1, "componentes": [
        {"nome": "_taChat", "profundidade": 1, "tipo": "ChatArea", "simbolo": 1, "x": 0.0, "y": 0.0, "escala": [1.0, 1.0],
         "giro": [0.0, 0.0], "caixa": [0.0, 0.0, 200.0, 100.0], "largura": 200.0, "altura": 100.0,
         "tamanho": [200.0, 100.0], "parametros": {}, "cor": null, "arte": null}]});
    std::fs::write(folder.join("ChatWrap.json"), chat.to_string()).unwrap();
    let mut rec = Resources::open(&p, "pt").unwrap();
    let newest = "uma frase bem comprida que nao cabe numa linha da caixa de chat ate o fim";
    let mut fills = Fills::default();
    fills.set("_taChat", Fill::Lines { lines: vec!["primeira".to_owned(), newest.to_owned()], selected: None });
    let mut scene = Scene::new(742, 556, [0, 0, 0, 255]);
    draw(&mut scene, &mut rec, "ChatWrap", (0.0, 0.0), &fills, 0).expect("template");
    let labels: Vec<(f32, String)> = scene
        .items()
        .into_iter()
        .filter_map(
            |(_, d)| if let Drawing::Label { rect, text, .. } = d { Some((rect.2, text.clone())) } else { None },
        )
        .collect();
    // the newest line took more than one row, and no row is wider than the box
    let rows_of_newest: Vec<&String> = labels.iter().skip(1).map(|(_, t)| t).collect();
    assert!(rows_of_newest.len() > 1, "{labels:?}");
    assert!(labels.iter().all(|(w, t)| *w <= 200.0 && width(t) <= 200.0), "{labels:?}");
    // the rows put the newest line back together, and its end is the last row shown
    let joined = rows_of_newest.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(" ");
    assert_eq!(joined, newest);
    assert!(labels.last().is_some_and(|(_, t)| t.ends_with("fim")), "{labels:?}");
    let _ = std::fs::remove_dir_all(&p);
}

#[test]
fn a_new_level_is_kept_and_told() {
    let m = S::read("AN2").unwrap();
    assert_eq!(m, S::LevelUp(2));
    assert_eq!(m.write(), "AN2");
    let mut g = GameState::new(1);
    g.notice_texts.insert("NEW_LEVEL".into(), "Você foi para o nível %1.\n\nGanha pontos.".into());
    g.apply(&m);
    assert_eq!(g.level, 2);
    assert_eq!(g.infos.last().map(String::as_str), Some("Você foi para o nível 2. Ganha pontos."));
}

#[test]
fn a_new_level_opens_a_box_that_its_ok_button_closes() {
    use retro_game::dialog::draw_level_up;
    use retro_game::scene::Scene;
    use retro_game::ui::{Event, Screen, Ui};
    let mut g = GameState::new(1);
    g.notice_texts.insert("NEW_LEVEL".into(), "Você foi para o nível %1.\n\nGanha pontos.".into());
    assert!(draw_level_up(&mut Scene::new(742, 600, [0, 0, 0, 255]), &g).is_none(), "no box without a level");
    g.apply(&S::LevelUp(201));
    assert_eq!(g.level_up, Some(201));
    let ok = draw_level_up(&mut Scene::new(742, 600, [0, 0, 0, 255]), &g).expect("the box of the level");
    let mut ui = Ui::new(None);
    ui.screen = Screen::Game;
    *ui.level_up_ok.borrow_mut() = Some(ok);
    // a click out of the button leaves the box open
    let _ = ui.event_at(Event::Click { x: 1.0, y: 1.0 }, &mut g, 0);
    assert_eq!(g.level_up, Some(201));
    // the OK button closes it
    let _ = ui.event_at(Event::Click { x: ok.x + 2.0, y: ok.y + 2.0 }, &mut g, 0);
    assert_eq!(g.level_up, None);
}

#[test]
fn the_admin_console_line_goes_as_typed() {
    use retro_protocol::ClientMessage as C;
    let m = C::AdminCommand("LEVEL 200 Fulano".into());
    assert_eq!(m.write(), "BALEVEL 200 Fulano");
    assert_eq!(
        C::read("BAITEM 1 1 jp", retro_protocol::client::ClientPhase::Normal).ok(),
        Some(C::AdminCommand("ITEM 1 1 jp".into()))
    );
}

#[test]
fn a_console_answer_goes_to_the_chat() {
    let m = S::read("BAT0|12||Vous avez ajoute un groupe.").unwrap();
    assert_eq!(m, S::AdminOutput { kind: 0, rest: "|12||Vous avez ajoute un groupe.".into() });
    assert_eq!(m.write(), "BAT0|12||Vous avez ajoute un groupe.");
    let mut g = GameState::new(1);
    g.apply(&m);
    g.apply(&S::read("BAT2<b>Feito</b>").unwrap());
    assert_eq!(g.infos, ["Vous avez ajoute un groupe.", "Feito"]);
}

#[test]
fn the_item_set_bonus_is_kept_by_set() {
    for (text, set, worn) in [
        ("OS+6|2469|", 6, Some((vec![2469], String::new()))),
        ("OS+5|100;101|7d#1e#0#0,76#a#0#0", 5, Some((vec![100, 101], "7d#1e#0#0,76#a#0#0".to_owned()))),
        ("OS-5", 5, None),
    ] {
        let m = S::read(text).unwrap();
        assert_eq!(m, S::ItemSet { set, worn: worn.clone() });
        assert_eq!(m.write(), text);
    }
    let mut g = GameState::new(1);
    g.apply(&S::read("OS+5|100;101|7d#1e#0#0").unwrap());
    g.apply(&S::read("OS+6|2469|").unwrap());
    assert_eq!(g.item_sets.keys().copied().collect::<Vec<_>>(), [5, 6]);
    g.apply(&S::read("OS-5").unwrap());
    assert_eq!(g.item_sets.keys().copied().collect::<Vec<_>>(), [6]);
}

#[test]
fn notices_name_the_items_and_quests_they_carry() {
    let mut g = GameState::new(1);
    g.notice_texts.insert("INFOS_21".into(), "Você recebeu %1 '%2'.".into());
    g.notice_texts.insert("INFOS_55".into(), "Missão atualizada : %1".into());
    g.notice_names.insert("item:8535".into(), "Anel de Teste".into());
    g.notice_names.insert("quest:180".into(), "Milícia Popular".into());
    g.apply(&S::Info { code: "021".into(), params: Some("1~8535".into()) });
    g.apply(&S::Info { code: "055".into(), params: Some("180".into()) });
    // a number without a known name stays
    g.apply(&S::Info { code: "055".into(), params: Some("9999".into()) });
    assert_eq!(
        g.infos,
        ["Você recebeu 1 'Anel de Teste'.", "Missão atualizada : Milícia Popular", "Missão atualizada : 9999"]
    );
}

/// Life with four digits did not fit the counter of the bar: a label takes the largest smaller font that fits.
#[test]
fn a_label_too_wide_for_its_box_takes_a_smaller_size() {
    use retro_game::compositor::fit_size;
    // each glyph as wide as the size: "3311" is 4 × size pixels
    let width = |s: u16| Some(4.0 * f32::from(s));
    assert_eq!(fit_size(10, 40.0, width), 10, "fits as it is");
    assert_eq!(fit_size(10, 30.0, width), 7, "7 × 4 = 28 fits");
    assert_eq!(fit_size(10, 10.0, width), 10, "nothing down to 6 fits: the size stays");
    // sizes the pack lacks are skipped
    assert_eq!(fit_size(10, 30.0, |s| if s == 7 { None } else { Some(4.0 * f32::from(s)) }), 6);
    assert_eq!(fit_size(10, 30.0, |_| None), 10);
}

/// The life number of the heart: its box (60.8 px) is wider than the heart art (43.6 px), so a four-digit life spilled
/// over the heart. Narrowed to the art, the same number takes a smaller size that fits it.
#[test]
fn the_life_number_is_kept_within_the_heart_art() {
    use retro_game::compositor::fit_size;
    use retro_game::template::narrow;
    // a digit about 0.7 times the size as wide: "3311" is 2.8 × size pixels
    let width = |s: u16| Some(2.8 * f32::from(s));
    let heart_box = (386.6, 430.0, 60.8, 26.5);
    assert_eq!(fit_size(18, heart_box.2, width), 18, "50.4 px fit the wide box: the size stays");
    let art = narrow(heart_box, 43.6);
    assert!((art.2 - 43.6).abs() < 1e-4, "the box takes the width of the art");
    assert!((art.0 + art.2 / 2.0 - (heart_box.0 + heart_box.2 / 2.0)).abs() < 1e-4, "and stays centred on the heart");
    assert_eq!(fit_size(18, art.2, width), 15, "42 px fit the art: the number shrinks to 15");
    // a width not smaller than the box leaves it as it is
    assert_eq!(narrow(heart_box, 80.0), heart_box);
    assert_eq!(narrow(heart_box, 0.0), heart_box);
}

/// The heart's fill: its art starts at the base (origin) and goes up 36 px (negative scale). A life share takes the far
/// edge down to the base; the base does not move, nothing shows at 0 and the whole art shows at 100.
#[test]
fn the_heart_fill_grows_from_its_base() {
    use retro_game::resources::SheetId;
    use retro_game::scene::Piece;
    use retro_game::template::gauge_piece;
    const BASE: f32 = 465.1554;
    // the art is 100 sheet rows tall and drawn at -0.36: 36 px on screen
    const SHEET_ROWS: f32 = 100.0;
    const H: f32 = 36.0108;
    // the vertical span of the piece on screen (anchored at its origin, the base)
    let span = |p: &Piece| {
        let (a, b) = (p.y, p.y + p.scale.1 * SHEET_ROWS);
        (a.min(b), a.max(b))
    };
    let fill = |g: f32| {
        let mut p = Piece {
            sheet: SheetId(0),
            page: 0,
            crop: (0, 0, 40, 100),
            anchor: (0.0, 0.0),
            zoom: 1.0,
            x: 397.0,
            y: BASE,
            scale: (1.0, -0.36010802),
            rotation: 0,
            colors: None,
            alpha: 1.0,
            tint: None,
            key: None,
            tone: None,
            clip: None,
            shape: None,
        };
        gauge_piece(&mut p, BASE, g);
        p
    };
    let (top, bottom) = span(&fill(1.0));
    assert!((bottom - BASE).abs() < 1e-3 && (bottom - top - H).abs() < 1e-2, "100%: the whole art, from the base");
    let half = fill(0.5);
    let (top, bottom) = span(&half);
    assert!((bottom - BASE).abs() < 1e-3, "50%: the base stays where it was");
    assert!((bottom - top - H / 2.0).abs() < 1e-2, "50%: half the height");
    assert!((top - (BASE - H / 2.0)).abs() < 1e-2, "50%: the top comes down");
    assert_eq!(fill(0.0).scale.1, 0.0, "0%: nothing is drawn");
}

#[test]
fn the_compass_points_to_a_map_and_goes_away() {
    for (text, c) in [("IC1|3", Some((1, 3))), ("IC-4|12", Some((-4, 12))), ("IC|", None)] {
        let m = S::read(text).unwrap();
        assert_eq!(m, S::Compass(c));
        assert_eq!(m.write(), text);
    }
    let mut g = GameState::new(1);
    g.apply(&S::read("IC1|3").unwrap());
    assert_eq!(g.compass, Some((1, 3)));
    g.apply(&S::read("IC|").unwrap());
    assert_eq!(g.compass, None);
}

#[test]
fn the_public_craftsman_mode_and_job_options_are_read_and_written_back() {
    for (text, on, job, rest) in [("EW+2|", true, 2, ""), ("EW-2|", false, 2, ""), ("EW+7|a|b", true, 7, "a|b")] {
        let m = S::read(text).unwrap();
        assert_eq!(m, S::PublicCraftsman { on, job, rest: rest.to_owned() });
        assert_eq!(m.write(), text);
    }
    for (text, position, options, slots) in [("JO0|0|0", 0, 0, 0), ("JO3|12|2", 3, 12, 2)] {
        let m = S::read(text).unwrap();
        assert_eq!(m, S::JobOptions { position, options, slots });
        assert_eq!(m.write(), text);
    }
    let mut g = GameState::new(1);
    g.apply(&S::read("EW+2|").unwrap());
    assert_eq!(g.public_craftsman.get(&2), Some(&true));
    g.apply(&S::read("EW-2|").unwrap());
    assert_eq!(g.public_craftsman.get(&2), Some(&false));
    g.apply(&S::read("JO3|12|2").unwrap());
    assert_eq!(g.job_options.get(&3), Some(&(12, 2)));
}

#[test]
fn the_job_tool_in_hand_is_read_and_written_back() {
    for (text, tool) in [("OT", None), ("OT12", Some(12))] {
        let m = S::read(text).unwrap();
        assert_eq!(m, S::JobTool(tool));
        assert_eq!(m.write(), text);
    }
    let mut g = GameState::new(1);
    g.apply(&S::read("OT12").unwrap());
    assert_eq!(g.job_tool, Some(12));
    g.apply(&S::read("OT").unwrap());
    assert_eq!(g.job_tool, None);
}

#[test]
fn the_accessories_of_an_actor_change_as_a_map_change_gives_them() {
    let text = "Oa2|,24f5,22ac,,";
    let m = S::read(text).unwrap();
    assert_eq!(m, S::ActorAccessories { actor: 2, accessories: ",24f5,22ac,,".to_owned() });
    assert_eq!(m.write(), text);

    // the same actor, once by a map change with these accessories and once by `Oa`
    let npc = |accessories: &str| {
        S::read(&format!("GM|+214;1;0;-1;7;-4;30^100;0;ff0000;2d0000;130000;{accessories};4;0")).unwrap()
    };
    let mut by_map = GameState::new(1);
    by_map.apply(&npc(",24f5,22ac,,"));
    let mut by_change = GameState::new(1);
    by_change.apply(&npc("0,0,0,0,0"));
    by_change.apply(&S::read("Oa-1|,24f5,22ac,,").unwrap());
    assert_eq!(by_change.actors[&-1].accessories, by_map.actors[&-1].accessories);
    assert_eq!(by_change.actors[&-1].accessories, [None, Some(0x24f5), Some(0x22ac), None, None]);
}
