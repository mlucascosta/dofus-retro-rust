//! Synthetic UI for the synthetic data pack: screen templates in the same format the converter writes from the
//! original program (`leiaute-1` with parameters, sizes, color transforms and art names), a program art sheet with
//! skins, icons and static pieces drawn here in plain blocks, a style table, spell icons and spell effects. The
//! **template and instance names** are the ones of the real pack (structure read from the original program: they are
//! how the engine finds things); **no art, text or layout values** come from the original.

use crate::synthetic::{write_sheet, AnimationBuilder, Screen};
use serde_json::{json, Value};
use std::path::Path;

/// Distinct colors of the synthetic skins, so the tests can find each one in a frame.
pub const LOGIN_BUTTON: [u8; 4] = [200, 120, 40, 255];
pub const NORMAL_BUTTON: [u8; 4] = [150, 110, 70, 255];
pub const NORMAL_BUTTON_DOWN: [u8; 4] = [110, 80, 50, 255];
pub const ROUND_BUTTON: [u8; 4] = [180, 160, 120, 255];
pub const NEXT_TURN_BUTTON: [u8; 4] = [60, 160, 60, 255];
pub const ICON: [u8; 4] = [30, 60, 160, 255];
pub const PANEL: [u8; 4] = [255, 255, 255, 255];
pub const LOGO: [u8; 4] = [240, 200, 40, 255];
pub const SLOT_BACK: [u8; 4] = [90, 70, 110, 255];
pub const CONTAINER: [u8; 4] = [70, 60, 50, 255];
pub const TIMELINE_ITEM: [u8; 4] = [120, 40, 40, 255];
pub const SPELL_ICON: [u8; 4] = [20, 180, 200, 255];
pub const EFFECT: [u8; 4] = [255, 60, 200, 255];
/// Tint of the banner background rectangle (multiply 0, add this color): the tests look for it.
pub const BANNER_TINT: [u8; 3] = [213, 207, 170];
/// Spell animation number used by the synthetic spells (`feiticos/<n>`).
pub const SPELL_EFFECT: u32 = 900;

fn block(w: u32, h: u32, color: [u8; 4]) -> Screen {
    let mut s = Screen::new(w, h);
    s.rect(0, 0, w as i32, h as i32, color, None);
    s
}

/// A frame `thick` pixels wide around a `w` by `h` box, the inside left clear.
fn outline(w: u32, h: u32, thick: u32, color: [u8; 4]) -> Screen {
    let (wi, hi, ti) = (w as i32, h as i32, thick as i32);
    let mut s = Screen::new(w, h);
    s.rect(0, 0, wi, ti, color, None);
    s.rect(0, hi - ti, wi, ti, color, None);
    s.rect(0, 0, ti, hi, color, None);
    s.rect(wi - ti, 0, ti, hi, color, None);
    s
}

fn bordered(w: u32, h: u32, color: [u8; 4], edge: [u8; 4]) -> Screen {
    let mut s = Screen::new(w, h);
    s.rect(0, 0, w as i32, h as i32, edge, None);
    s.rect(1, 1, w as i32 - 2, h as i32 - 2, color, None);
    s
}

fn round(d: u32, color: [u8; 4]) -> Screen {
    let mut s = Screen::new(d, d);
    let r = d as f32 / 2.0;
    s.circle(r, r, r - 0.5, color, None);
    s
}

/// One component in the converter format.
#[allow(clippy::too_many_arguments)]
fn comp(name: Option<&str>, depth: u32, kind: &str, x: f64, y: f64, size: Option<(f64, f64)>, params: Value) -> Value {
    let (w, h) = size.unwrap_or((0.0, 0.0));
    json!({"nome": name, "profundidade": depth, "tipo": kind, "simbolo": 0, "x": x, "y": y, "escala": [1, 1],
           "giro": [0, 0], "caixa": [x, y, x + w, y + h], "largura": w, "altura": h,
           "tamanho": size.map(|(w, h)| json!([w, h])), "parametros": params, "cor": null, "arte": null})
}

/// A static piece (shape or clip) drawn with art `art`.
fn piece(depth: u32, art: &str, x: f64, y: f64, scale: (f64, f64), color: Option<[f64; 8]>) -> Value {
    json!({"nome": null, "profundidade": depth, "tipo": "forma", "simbolo": 0, "x": x, "y": y,
           "escala": [scale.0, scale.1], "giro": [0, 0], "caixa": null, "largura": 0, "altura": 0, "tamanho": null,
           "parametros": {}, "cor": color.map(|c| json!(c)), "arte": art})
}

/// A static clip (kind `clipe`, as the pack's clips are) drawn with art `art` at (x, y), tinted with `color`.
fn clip(depth: u32, art: &str, x: f64, y: f64, color: Option<[f64; 8]>) -> Value {
    let mut v = piece(depth, art, x, y, (1.0, 1.0), color);
    v["tipo"] = json!("clipe");
    v
}

/// A composite component (its kind has its own template).
fn composite(
    name: Option<&str>,
    depth: u32,
    kind: &str,
    x: f64,
    y: f64,
    scale: (f64, f64),
    color: Option<[f64; 8]>,
) -> Value {
    json!({"nome": name, "profundidade": depth, "tipo": kind, "simbolo": 0, "x": x, "y": y,
           "escala": [scale.0, scale.1], "giro": [0, 0], "caixa": null, "largura": 0, "altura": 0, "tamanho": null,
           "parametros": {}, "cor": color.map(|c| json!(c)), "arte": null})
}

#[allow(clippy::too_many_arguments)]
fn button(name: &str, depth: u32, x: f64, y: f64, w: f64, h: f64, up: &str, down: &str, icon: &str) -> Value {
    comp(
        Some(name),
        depth,
        "Button",
        x,
        y,
        Some((w, h)),
        json!({"backgroundUp": up, "backgroundDown": down, "icon": icon, "label": "", "styleName": "none"}),
    )
}

fn label(name: Option<&str>, depth: u32, x: f64, y: f64, w: f64, h: f64, style: &str) -> Value {
    comp(name, depth, "Label", x, y, Some((w, h)), json!({"styleName": style, "text": ""}))
}

fn text_input(name: Option<&str>, depth: u32, x: f64, y: f64, w: f64, h: f64) -> Value {
    comp(name, depth, "TextInput", x, y, Some((w, h)), json!({"styleName": "BrownLeftMediumLabel", "text": ""}))
}

fn template(folder: &Path, file: &str, components: Vec<Value>) -> std::io::Result<()> {
    let screen = file.strip_prefix("UI_").unwrap_or(file);
    let v = json!({"formato": "leiaute-1", "tela": screen, "quadros": 1, "componentes": components});
    std::fs::write(folder.join(format!("{file}.json")), v.to_string())
}

/// Tint that paints a white shape in color `c` (Flash: multiply 0, add the color).
fn paint(c: [u8; 3]) -> Option<[f64; 8]> {
    Some([0.0, 0.0, 0.0, 1.0, f64::from(c[0]), f64::from(c[1]), f64::from(c[2]), 0.0])
}

/// Writes the program art, templates and styles (`interface/programa/loader`), spell icons and spell effects.
pub fn write(root: &Path) -> std::io::Result<()> {
    let program = root.join(crate::resources::PROGRAM_FOLDER);
    let art = |name: &str, anchor: (f64, f64), s: Screen| AnimationBuilder::new(name, anchor, vec![s]);
    let mut anims = vec![
        art("ButtonNormalUp", (0.0, 0.0), bordered(100, 18, NORMAL_BUTTON, [60, 40, 20, 255])),
        art("ButtonNormalDown", (0.0, 0.0), bordered(100, 18, NORMAL_BUTTON_DOWN, [60, 40, 20, 255])),
        art("ButtonLoginUp", (0.0, 0.0), bordered(60, 30, LOGIN_BUTTON, [90, 50, 10, 255])),
        art("ButtonLoginDown", (0.0, 0.0), bordered(60, 30, [160, 90, 30, 255], [90, 50, 10, 255])),
        art("ButtonBannerRoundUp", (0.0, 0.0), round(24, ROUND_BUTTON)),
        art("ButtonBannerRoundDown", (0.0, 0.0), round(24, [140, 120, 90, 255])),
        art("ButtonNextTurnUp", (0.0, 0.0), bordered(40, 24, NEXT_TURN_BUTTON, [20, 80, 20, 255])),
        art("ButtonNextTurnDown", (0.0, 0.0), bordered(40, 24, [40, 120, 40, 255], [20, 80, 20, 255])),
        art("BtnDeleteCharacterUp", (0.0, 0.0), block(12, 12, [200, 40, 40, 255])),
        art("BtnDeleteCharacterDown", (0.0, 0.0), block(12, 12, [120, 20, 20, 255])),
        // static pieces: white square (tinted by the templates), logo, slot backgrounds
        art("simbolo-1", (0.0, 0.0), block(100, 100, PANEL)),
        art("simbolo-2", (0.0, 0.0), block(120, 40, LOGO)),
        art("simbolo-3", (0.0, 0.0), block(110, 200, SLOT_BACK)),
        art("simbolo-4", (0.0, 0.0), block(110, 200, [50, 50, 60, 255])),
        art("simbolo-5", (0.0, 0.0), block(25, 25, CONTAINER)),
        art("simbolo-6", (12.0, 12.0), round(24, [200, 30, 30, 255])),
        // the selection highlight of a server card: a white frame 4 px thick, tinted green where the card shows it
        art("simbolo-7", (0.0, 0.0), outline(120, 151, 4, [255, 255, 255, 255])),
        art("TimelineItem", (0.0, 0.0), bordered(30, 36, TIMELINE_ITEM, [60, 20, 20, 255])),
        art("TimelinePointer", (4.0, 8.0), block(8, 8, [255, 220, 0, 255])),
    ];
    for i in ["Stats", "Spell", "Inventory", "Book", "Map", "Friends"] {
        anims.push(art(&format!("UI_Banner{i}Icon"), (7.0, 7.0), block(14, 14, ICON)));
    }
    write_sheet(&program, "sintetico/programa", 12.0, false, &anims)?;

    let t = program.join("moldes");
    std::fs::create_dir_all(&t)?;
    // composite components
    template(&t, "Rectangle", vec![piece(1, "simbolo-1", 0.0, 0.0, (1.0, 1.0), None)])?;
    template(
        &t,
        "ChooseServerSprite",
        vec![
            clip(1, "simbolo-3", 0.0, 0.0, None),
            label(None, 8, 4.0, 143.0, 104.0, 16.0, "WhiteCenterSmallBoldLabel"),
            comp(None, 5, "GAPILoader", 0.0, 0.0, Some((112.0, 143.0)), json!({})),
            // `clipe#1`: the highlight, a green border around the card; only the chosen card shows it
            clip(3, "simbolo-7", -4.0, -4.0, paint([0, 200, 0])),
            label(None, 10, 17.0, 187.0, 90.0, 12.0, "WhiteRightVerySmallLabel"),
        ],
    )?;
    template(
        &t,
        "ChooseCharacterSprite",
        vec![
            piece(3, "simbolo-3", 0.0, 0.0, (1.0, 1.0), None),
            label(None, 9, 0.0, 150.0, 110.0, 20.0, "WhiteNormalCenterBoldLabel"),
            label(None, 10, 0.0, 170.0, 110.0, 20.0, "WhiteCenterMediumLabel"),
            button("_btnDelete", 11, 94.0, 174.0, 12.0, 12.0, "BtnDeleteCharacterUp", "BtnDeleteCharacterDown", ""),
            comp(None, 12, "GAPILoader", 55.0, 97.0, Some((17.0, 17.0)), json!({})),
            comp(None, 13, "GAPILoader", 30.0, 60.0, Some((52.0, 52.0)), json!({})),
        ],
    )?;
    template(
        &t,
        "Heart",
        vec![
            piece(1, "simbolo-6", 0.0, 0.0, (1.0, 1.0), None),
            comp(None, 14, "texto_editavel", -20.0, -6.0, Some((40.0, 12.0)), json!({})),
        ],
    )?;
    template(
        &t,
        "ActionPointsViewer",
        vec![comp(None, 1, "texto_editavel", -10.0, -6.0, Some((20.0, 12.0)), json!({}))],
    )?;
    template(
        &t,
        "Chat",
        vec![
            comp(
                None,
                3,
                "StylizedRectangle",
                0.0,
                0.0,
                Some((420.0, 100.0)),
                json!({"styleName": "BrownChatStylizedRectangle"}),
            ),
            comp(None, 8, "ChatArea", 0.0, 4.0, Some((350.0, 82.0)), json!({"styleName": "ChatTextArea", "text": ""})),
        ],
    )?;
    let mut shortcuts = Vec::new();
    for n in 1..=14u32 {
        let (col, row) = ((n - 1) % 7, (n - 1) / 7);
        shortcuts.push(comp(
            Some(&format!("_ctr{n}")),
            n,
            "Container",
            f64::from(col) * 28.0,
            7.0 + f64::from(row) * 29.0,
            Some((25.0, 25.0)),
            json!({"styleName": "InventoryGridContainer"}),
        ));
        shortcuts.push(piece(
            100 + n,
            "simbolo-5",
            f64::from(col) * 28.0,
            7.0 + f64::from(row) * 29.0,
            (1.0, 1.0),
            None,
        ));
    }
    // the slots' backgrounds go under the containers
    shortcuts.sort_by_key(|c| {
        let d = c["profundidade"].as_u64().unwrap_or(0);
        if d > 100 {
            (d - 100) * 2
        } else {
            d * 2 + 1
        }
    });
    for (i, c) in shortcuts.iter_mut().enumerate() {
        c["profundidade"] = json!(i + 1);
    }
    template(&t, "MouseShortcuts", shortcuts)?;

    // screens
    // labels are found by their index among the labels (`Label#8` is the ninth): the unnamed ones fill the gap
    let mut login: Vec<Value> =
        (1..8).map(|k| label(None, 20 + k, 80.0, 380.0, 10.0, 10.0, "WhiteCenterMediumBoldLabel")).collect();
    login.extend(vec![
        composite(None, 1, "Rectangle", 0.0, 0.0, (7.42, 5.56), paint([30, 50, 70])),
        piece(2, "simbolo-2", 311.0, 60.0, (1.0, 1.0), None),
        label(None, 3, 80.0, 150.0, 220.0, 20.0, "WhiteCenterBigBoldLabel"),
        text_input(None, 4, 108.0, 180.0, 145.0, 25.0),
        text_input(None, 5, 108.0, 243.0, 160.0, 25.0),
        button("_btnOK", 6, 136.0, 298.0, 60.0, 30.0, "ButtonLoginUp", "ButtonLoginDown", ""),
        // the "Registrar" band and its label, which the login screen hides
        comp(Some("_mcSubscribe"), 7, "forma", 191.85, 295.0, Some((110.0, 43.0)), json!({})),
        label(Some("Label#8"), 30, 205.0, 304.0, 90.0, 20.0, "WhiteCenterMediumBoldLabel"),
    ]);
    template(&t, "UI_Login", login)?;
    let mut servers = vec![composite(None, 1, "Rectangle", 0.0, 0.0, (7.42, 5.56), paint([40, 30, 50]))];
    for i in 0..5u32 {
        let x = 62.0 + f64::from(i) * 127.0;
        servers.push(composite(Some(&format!("_css{i}")), 10 + i, "ChooseServerSprite", x, 194.0, (1.0, 1.0), None));
        servers.push(
            json!({"nome": format!("_mcServerEmpty{i}"), "profundidade": 20 + i, "tipo": "clipe", "simbolo": 0,
            "x": x, "y": 194.0, "escala": [1, 1], "giro": [0, 0], "caixa": null, "largura": 0, "altura": 0,
            "tamanho": null, "parametros": {}, "cor": null, "arte": "simbolo-4"}),
        );
    }
    servers.push(button("_btnCreate", 41, 260.0, 425.0, 120.0, 24.0, "ButtonNormalUp", "ButtonNormalDown", ""));
    servers.push(button("_btnSelect", 40, 428.0, 425.0, 120.0, 24.0, "ButtonNormalUp", "ButtonNormalDown", ""));
    template(&t, "UI_ChooseServer", servers)?;
    let mut chars = vec![composite(None, 1, "Rectangle", 0.0, 0.0, (7.42, 5.56), paint([50, 40, 30]))];
    for i in 0..5u32 {
        let x = 61.0 + f64::from(i) * 127.5;
        chars.push(composite(
            Some(&format!("_cciSprite{i}")),
            10 + i,
            "ChooseCharacterSprite",
            x,
            228.0,
            (1.0, 1.0),
            None,
        ));
    }
    chars.push(button("_btnPlay", 30, 324.0, 431.0, 90.0, 22.0, "ButtonNormalUp", "ButtonNormalDown", ""));
    chars.push(button("_btnCreate", 31, 438.0, 470.0, 120.0, 22.0, "ButtonNormalUp", "ButtonNormalDown", ""));
    chars.push(button("_btnBack", 32, 73.0, 470.0, 120.0, 22.0, "ButtonNormalUp", "ButtonNormalDown", ""));
    template(&t, "UI_ChooseCharacter", chars)?;
    template(
        &t,
        "UI_CreateCharacter",
        vec![
            composite(None, 1, "Rectangle", 0.0, 0.0, (7.42, 5.56), paint([30, 40, 30])),
            comp(None, 2, "ClassSelector", 373.0, 67.0, None, json!({})),
            text_input(Some("_itCharacterName"), 3, 250.0, 458.0, 240.0, 20.0),
            button("_btnValidate", 4, 563.0, 455.0, 90.0, 22.0, "ButtonNormalUp", "ButtonNormalDown", ""),
            button("_btnBack", 5, 91.0, 455.0, 90.0, 22.0, "ButtonNormalUp", "ButtonNormalDown", ""),
        ],
    )?;
    template(
        &t,
        "UI_ChooseNickName",
        vec![
            comp(None, 1, "BackgroundHidder", 0.0, 0.0, Some((742.0, 556.0)), json!({"styleName": "none"})),
            text_input(None, 2, 198.0, 283.0, 340.0, 20.0),
            button("_btnOk", 3, 372.0, 351.0, 100.0, 22.0, "ButtonNormalUp", "ButtonNormalDown", ""),
            button("_btnCancel", 4, 257.0, 351.0, 100.0, 22.0, "ButtonNormalUp", "ButtonNormalDown", ""),
        ],
    )?;
    let mut queue = vec![comp(None, 1, "BackgroundHidder", 0.0, 0.0, Some((742.0, 556.0)), json!({}))];
    for i in 0..13u32 {
        queue.push(label(None, 2 + i, 0.0, 200.0 + f64::from(i), 742.0, 20.0, "WhiteCenterBigBoldLabel"));
    }
    queue.push(button("_btnLeaveQueue", 30, 18.0, 522.0, 187.0, 22.0, "ButtonNormalUp", "ButtonNormalDown", ""));
    template(&t, "UI_WaitingQueue", queue)?;
    let mut banner = vec![
        composite(None, 1, "Rectangle", 0.0, 432.0, (7.42, 1.24), paint(BANNER_TINT)),
        composite(Some("_cChat"), 7, "Chat", 0.0, 432.0, (1.0, 1.0), None),
        comp(Some("_txtConsole"), 8, "texto_editavel", 23.0, 541.0, Some((352.0, 14.0)), json!({})),
        comp(
            None,
            9,
            "CircleChrono",
            362.0,
            442.0,
            Some((100.0, 100.0)),
            json!({"background": "CircleChronoHalfDefault"}),
        ),
        composite(Some("_hHeart"), 10, "Heart", 417.0, 447.0, (1.0, 1.0), None),
        composite(Some("_pvAP"), 11, "ActionPointsViewer", 376.0, 453.0, (1.0, 1.0), None),
        composite(Some("_pvMP"), 12, "ActionPointsViewer", 457.0, 454.0, (1.0, 1.0), None),
        button("_btnNextTurn", 20, 463.0, 521.0, 41.0, 24.0, "ButtonNextTurnUp", "ButtonNextTurnDown", ""),
        button("_btnGiveUp", 21, 395.0, 520.0, 43.0, 14.0, "ButtonNormalUp", "ButtonNormalDown", ""),
        composite(Some("_msShortcuts"), 30, "MouseShortcuts", 518.0, 479.0, (1.0, 1.0), None),
    ];
    for (i, (name, icon)) in [
        ("_btnStatsJob", "Stats"),
        ("_btnSpells", "Spell"),
        ("_btnInventory", "Inventory"),
        ("_btnQuests", "Book"),
        ("_btnMap", "Map"),
        ("_btnFriends", "Friends"),
        ("_btnGuild", "Guild"),
    ]
    .iter()
    .enumerate()
    {
        banner.push(button(
            name,
            40 + i as u32,
            476.0 + 29.25 * i as f64,
            440.0,
            24.0,
            24.0,
            "ButtonBannerRoundUp",
            "ButtonBannerRoundDown",
            &format!("UI_Banner{icon}Icon"),
        ));
    }
    template(&t, "UI_Banner", banner)?;
    template(&t, "UI_Timeline", vec![comp(None, 1, "Timeline", 742.0, 390.0, None, json!({}))])?;

    let styles = json!({"formato": "estilos-1", "estilos": {
        "WhiteCenterBigBoldLabel": {"labelcolor": 0xFFFFFF, "labelalign": "center", "labelsize": 13},
        "WhiteCenterSmallBoldLabel": {"labelcolor": 0xFFFFFF, "labelalign": "center", "labelsize": 10},
        "WhiteRightVerySmallLabel": {"labelcolor": 0xFFFFFF, "labelalign": "right", "labelsize": 9},
        "WhiteNormalCenterBoldLabel": {"labelcolor": 0xFFFFFF, "labelalign": "center", "labelsize": 11},
        "WhiteCenterMediumLabel": {"labelcolor": 0xFFFFFF, "labelalign": "center", "labelsize": 11},
        "BrownLeftMediumLabel": {"labelcolor": 0x514A3C, "labelalign": "left", "labelsize": 11},
        "BrownChatStylizedRectangle": {"bgcolor": 0x8C7A5A},
        "InventoryGridContainer": {"bgcolor": 0x0046_3C32}
    }});
    std::fs::write(program.join("estilos.json"), styles.to_string())?;

    // spell icons and the spell effect animation (a plain "orientado" effect with an end event)
    for s in 1..=3u32 {
        let mut icon = Screen::new(20, 20);
        icon.rect(0, 0, 20, 20, SPELL_ICON, None);
        icon.rect(4, 4, 12, 12, [255, 255, 255, 255], None);
        write_sheet(
            &root.join(format!("feiticos/icons/{s}")),
            "sintetico/icone",
            1.0,
            false,
            &[AnimationBuilder::new("raiz", (10.0, 10.0), vec![icon])],
        )?;
    }
    let frames: Vec<Screen> = (0..6)
        .map(|q| {
            let mut s = Screen::new(30, 30);
            s.circle(15.0, 15.0, 4.0 + 2.0 * q as f32, EFFECT, None);
            s
        })
        .collect();
    let folder = root.join(format!("feiticos/{SPELL_EFFECT}"));
    write_sheet(
        &folder,
        "sintetico/efeito",
        12.0,
        false,
        &[AnimationBuilder::new("raiz", (15.0, 15.0), frames).with("eventos", json!([{"quadro": 5, "tipo": "fim"}]))],
    )?;
    std::fs::write(
        folder.join("efeito.json"),
        json!({"formato": "efeito-1", "tipo": "orientado", "entradas": ["destino"], "sinais": [], "clipes_criados": [],
               "precisa_do_motor": true, "duracao_quadros": 6})
        .to_string(),
    )?;
    Ok(())
}
