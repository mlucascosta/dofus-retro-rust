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
