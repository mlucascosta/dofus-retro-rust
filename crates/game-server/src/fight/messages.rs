//! Packet builders of the fight: the fighters' lines (`GM`), the buff lines (`GIE`) and the refusals.

use super::*;

/// `GA<n>;<kind>;...` for a fight action.
pub(super) fn game(action: Option<u32>, fight_action: FightAction) -> ServerMessage {
    let (kind, fields) = fight_action.write();
    ServerMessage::GameAction { action, kind, fields }
}

/// The four fields of a `GIE` body, each followed by its `;` (the last one is empty).
pub(super) fn fields4(a: &str, b: &str, c: &str) -> [String; 4] {
    [a.to_owned(), b.to_owned(), c.to_owned(), String::new()]
}

/// The lowest and highest value of a dice as the game's and give them, not the range
/// of a draw: `count + add` and `count * faces + add`. No dice gives `0;0`.
pub(super) fn jet_bounds(dice: Option<spells::Dice>) -> (i64, i64) {
    dice.map_or((0, 0), |d| (d.count + d.add, d.count * d.faces + d.add))
}

/// The fields of the `GIE` packet after the target (its switch on the effect). `line` is the effect of
/// the spell's line, whose raw arguments some packets read; None takes the drawn value of the buff (the losses and gains of
/// AP and MP). Specification: `42-formulas.md`, R7-G1 and R8-N2.
pub(super) fn gie_fields(b: &Buff, spell: u32, line: Option<&Effect>) -> [String; 4] {
    let Some(e) = line else { return fields4(&b.value.to_string(), "", "") };
    match e.id {
        106 => fields4("-1", &b.value.to_string(), "10"),
        79 => fields4(&e.min.to_string(), &e.max.to_string(), &e.third.to_string()),
        950 => fields4(&e.third.to_string(), "", &e.third.to_string()),
        108 | 606..=609 | 611 => {
            let (low, high) = jet_bounds(e.dice);
            fields4(&low.to_string(), &high.to_string(), &high.to_string())
        }
        788 => fields4("", &e.max.to_string(), &e.third.to_string()),
        91..=100 | 107 | 114 | 165 | 781 | 782 if e.max == -1 || matches!(spell, 82 | 94) => {
            fields4(&e.min.to_string(), "", "")
        }
        91..=100 | 107 | 114 | 165 | 781 | 782 => fields4(&e.min.to_string(), &e.max.to_string(), ""),
        _ => fields4(&b.value.to_string(), "", ""),
    }
}

/// The `GIE` packet of a buff: the fields of [`gie_fields`] and the turns left after the local
/// change of `local_buff_turns`. Specification: `42-formulas.md`, R7-G1 and R8-N2.
pub(super) fn gie_packet(b: &Buff, holder: i64, caster: i64, spell: u32, line: Option<&Effect>) -> BuffPacket {
    BuffPacket {
        effect: b.effect as i32,
        target: holder,
        fields: gie_fields(b, spell, line).to_vec(),
        duration: i64::from(local_buff_turns(b.turns, holder, caster, b.effect, spell)),
        spell,
    }
}

/// The `GIE108` that the effect 788 sends on its own when its first argument is 125: the value
/// `max`, and the stored turns less one. None for the other lines.
pub(super) fn gie_side_packet(b: &Buff, holder: i64, spell: u32, line: &Effect) -> Option<BuffPacket> {
    (line.id == 788 && line.min == 125).then(|| BuffPacket {
        effect: 108,
        target: holder,
        fields: fields4(&line.max.to_string(), "", "").to_vec(),
        duration: i64::from(b.turns) - 1,
        spell,
    })
}

pub(super) fn refused() -> Vec<ServerMessage> {
    vec![ServerMessage::ActionRefused]
}

/// An `Im<code>;<params>` message of the fight (the game's information line about the fight).
pub(super) fn info(code: &str, params: String) -> ServerMessage {
    ServerMessage::Info { code: code.to_owned(), params: Some(params) }
}

/// A refused action. With its `Im` message (`code`, and the params after `;`), the game then sends the caster's
/// `GA;102` with `-0` AP instead of `GA;0` (spec 43, launch rules). Without a message, `GA;0`.
pub(super) fn refusal(caster: i64, info: Option<(&str, String)>) -> Vec<ServerMessage> {
    let Some((code, params)) = info else { return refused() };
    let params = (!params.is_empty()).then_some(params);
    vec![
        ServerMessage::Info { code: code.to_owned(), params },
        ServerMessage::GameAction { action: None, kind: 102, fields: vec![caster.to_string(), format!("{caster},-0")] },
    ]
}

/// `GA;105;<caster>;<target>,<armour>` when the target's armours took something off a hit (the game sends it before
/// the life change), nothing otherwise.
pub(super) fn armour_message(caster: i64, target: i64, armour: i64, n: u32) -> Vec<ServerMessage> {
    if armour > 0 {
        vec![game(Some(n), FightAction::Armour { caster, target, amount: armour })]
    } else {
        Vec::new()
    }
}

/// A monster's fighter line, without `GM|`: cell, 1, 0, id, monster, -2, figure^size,
/// grade, colours, `0,0,0,0`, life, PA, PM, team (the layout is ours, not checked against the client).
pub(super) fn monster_line(f: &Fighter, look: &Look) -> String {
    [
        format!("+{}", f.cell),
        "1".to_owned(),
        "0".to_owned(),
        f.id.to_string(),
        look.monster.to_string(),
        "-2".to_owned(),
        format!("{}^{}", look.figure, look.size),
        look.grade.to_string(),
        look.colors.join(";"),
        "0,0,0,0".to_owned(),
        f.max_life.to_string(),
        f.max_ap.to_string(),
        f.max_mp.to_string(),
        f.team.to_string(),
    ]
    .join(";")
}

impl Fight {
    /// `GTM`: life, AP, MP and cell of every fighter; a fighter at 0 life is dead.
    pub fn states(&self) -> ServerMessage {
        ServerMessage::FighterStates(
            self.fighters
                .iter()
                .map(|f| {
                    if f.life <= 0 {
                        FighterTurnState::Dead(f.id)
                    } else {
                        FighterTurnState::Alive {
                            id: f.id,
                            life: f.life,
                            ap: f.ap,
                            mp: f.mp,
                            cell: (!is_hidden(f)).then_some(CellId(f.cell as u16)),
                            max_life: f.max_life,
                        }
                    }
                })
                .collect(),
        )
    }

    /// Starts the fight: the positions, `GS`, the turn order, the states and the first turn (`GTS`). Used when every
    /// character is ready and when the placement time is up (spec 41 §19).
    pub(super) fn start_messages(&mut self) -> Vec<ServerMessage> {
        self.started = true;
        if self.by_initiative {
            self.draw_order();
        }
        if self.start_cells.is_empty() {
            self.start_cells = self.fighters.iter().map(|f| (f.id, f.cell)).collect();
        }
        let mut messages =
            vec![self.positions(), ServerMessage::FightStarted, ServerMessage::TurnOrder(self.order.clone())];
        messages.push(self.states());
        messages.extend(self.begin_challenges());
        if let Some(first) = self.order.first().copied() {
            messages.extend(self.challenges_turn_start(first));
            messages.push(ServerMessage::TurnStarted { id: first, time_ms: TURN_MS });
            self.opening_pending = !self.heroes.contains(&first);
        }
        messages
    }

    /// `GM|+...|+...`: the `+` line of every fighter with life, in the order of their cells (the game walks the
    /// cells of the map). A character's line carries its cell, id, team and life now;
    /// a monster's is the summon's line (`monster_line`). Spec 43, R8-O2.
    pub fn gm_packet(&self) -> ServerMessage {
        let mut alive: Vec<&Fighter> = self.fighters.iter().filter(|f| f.life > 0).collect();
        alive.sort_by_key(|f| f.cell);
        let lines = alive
            .into_iter()
            .filter_map(|f| {
                if let Some(hero) = self.hero_lines.get(&f.id) {
                    let line = HeroLine { cell: f.cell, id: f.id, team: f.team, life: f.life, ..hero.clone() };
                    Some(write_hero_line(&line, '+', false))
                } else if let Some(foe) = self.prism.as_ref().filter(|_| f.team == 1 && f.id < 0) {
                    Some(foe.line(f))
                } else if let Some(foe) = self.collector.as_ref().filter(|_| f.team == 1) {
                    Some(foe.line(f))
                } else {
                    self.monster_looks.get(&f.id).map(|look| monster_line(f, look))
                }
            })
            .map(retro_protocol::map::ActorChange::Raw)
            .collect();
        ServerMessage::MapActors(lines)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fight::test_support::*;

    use crate::monsters::Look;

    #[test]
    fn the_gm_list_gives_every_fighter_its_plus_line_in_cell_order_and_a_joiner_is_in_it() {
        let g = grid();
        let mut foes = members();
        foes[0].2.look =
            Look { monster: 39, grade: 2, figure: 1044, size: 100, colors: ["ff0000".into(), "".into(), "".into()] };
        let mut fight = Fight::new(&g, 1, 200, 150, hero(), &foes, &cells()).unwrap();
        let line = HeroLine {
            name: "Brisa".into(),
            class: 3,
            figure: 31,
            size: 100,
            sex: 1,
            level: 12,
            colors: [None, None, None],
            life: 50,
            ..HeroLine::default()
        };
        let joiner = Hero { line: line.clone(), ..hero() };
        // a character who joins during the placement: it gets a cell of team 0 and its line in the list
        let before = fight.gm_packet().write();
        assert_eq!(before.matches('|').count(), 3, "the first character and the two monsters");
        let cell = fight.join_hero(2, joiner);
        assert!(cell.is_some(), "a free cell of team 0 is left");
        let text = fight.gm_packet().write();
        assert!(text.starts_with("GM|+"), "one GM, then the lines with `+`: {text}");
        let lines: Vec<&str> = text.trim_start_matches("GM|").split('|').collect();
        assert_eq!(lines.len(), 4, "two characters and two monsters: {text}");
        let cells: Vec<i32> =
            lines.iter().map(|l| l.split(';').next().unwrap().trim_start_matches('+').parse().unwrap()).collect();
        assert!(cells.windows(2).all(|w| w[0] <= w[1]), "in the order of the cells: {cells:?}");
        assert!(
            lines.iter().any(|l| l.contains(";1;0;1;Brisa;") || l.contains(";1;0;1;")),
            "the first character: {text}"
        );
        assert!(
            lines.iter().any(|l| l.starts_with(&format!("+{};1;0;2;Brisa;3;31^100;1;", cell.unwrap()))),
            "the joiner's line with its cell and its class and figure: {text}"
        );
        assert!(lines.iter().any(|l| l.contains(";1044^100;2;ff0000;;;0,0,0,0;")), "the monster's look: {text}");
        // a fighter with no life is not in the list
        fight.fighters.iter_mut().find(|f| f.id == FIRST_MONSTER_ID).unwrap().life = 0;
        assert_eq!(
            fight.gm_packet().write().matches('|').count(),
            3,
            "the dead monster leaves the list: three lines left"
        );
    }

    #[test]
    fn the_gie_body_of_each_family_reads_the_raw_arguments_of_its_line() {
        let buff = |effect: u32| Buff {
            effect,
            value: 7,
            turns: 3,
            caster: 1,
            spell: 900,
            spell_level: 0,
            debuffable: true,
            over_time: None,
            on_hit: None,
            state: None,
        };
        // the body as the game writes it: each field followed by its `;`
        let body = |b: &Buff, spell: u32, line: Option<&Effect>| -> String {
            gie_fields(b, spell, line).iter().map(|f| format!("{f};")).collect()
        };
        let line = |id: u32, min: i64, max: i64, third: i64| Effect { third, ..Effect::new(id, min, max) };
        assert_eq!(body(&buff(79), 900, Some(&line(79, 10, 20, 30))), "10;20;30;;", "79: value;max;chance");
        assert_eq!(body(&buff(91), 900, Some(&line(91, 5, 9, 0))), "5;9;;;", "91: value;max");
        assert_eq!(body(&buff(91), 900, Some(&line(91, 5, -1, 0))), "5;;;;", "a max of -1 leaves the max out");
        assert_eq!(body(&buff(96), 82, Some(&line(96, 5, 9, 0))), "5;;;;", "spell 82 leaves the max out");
        assert_eq!(body(&buff(107), 94, Some(&line(107, 5, 9, 0))), "5;;;;", "spell 94 leaves the max out");
        assert_eq!(body(&buff(114), 900, Some(&line(114, 4, 6, 0))), "4;6;;;");
        let dice = |text: &str| Effect { dice: spells::Dice::parse(text), ..Effect::new(108, 0, 0) };
        assert_eq!(body(&buff(108), 900, Some(&dice("2d6+3"))), "5;15;15;;", "108: min, max, max");
        assert_eq!(body(&buff(606), 900, Some(&dice("2d6+3"))), "5;15;15;;");
        assert_eq!(body(&buff(611), 900, Some(&Effect::new(611, 0, 0))), "0;0;0;;", "no dice gives 0;0");
        assert_eq!(body(&buff(608), 900, Some(&dice("3d0+0"))), "3;0;0;;", "getMinJet and getMaxJet, not the draw");
        assert_eq!(body(&buff(950), 900, Some(&line(950, 1, 2, 7))), "7;;7;;", "950 writes its third value twice");
        assert_eq!(body(&buff(788), 900, Some(&line(788, 125, 4, 9))), ";4;9;;", "788 starts with an empty field");
        assert_eq!(body(&buff(106), 900, Some(&line(106, 2, 10, 0))), "-1;7;10;;", "106 keeps the drawn value");
        assert_eq!(body(&buff(117), 900, Some(&line(117, 2, 2, 0))), "7;;;;", "the default takes the drawn value");
        assert_eq!(body(&buff(101), 900, None), "7;;;;", "a loss of AP or MP has no line");
    }

    #[test]
    fn the_788_gives_life_with_the_game_packet_and_the_life_stops_at_the_maximum() {
        let (_g, mut fight) = started();
        monster_with_life(&mut fight, 48);
        fight.put_reacting(1, MONSTER, &line_788(125, 20), 900);
        let (_, out) = fight.on_hit_buffs(1, MONSTER, 7, 1, 900, 10);
        let life = game(Some(1), FightAction::Points { kind: 110, actor: 1, target: MONSTER, delta: 5, turns: None });
        assert!(out.contains(&life), "the packet carries the whole gain, as the game's");
        assert_eq!(life_of(&fight, MONSTER), 50);
        assert_eq!(fight.punishment_of(MONSTER, 125), 5, "the total of the gain is kept as the game keeps it");
        assert!(
            !fight.fighters.iter().any(|f| f.id == MONSTER && f.buffs.iter().any(|b| b.effect == 125 && b.turns == 5)),
            "a gain of life puts no buff"
        );
    }

    #[test]
    fn the_788_with_125_sends_a_gie108_with_one_turn_less_and_only_then() {
        let b = Buff {
            effect: 788,
            value: 0,
            turns: 3,
            caster: 1,
            spell: 900,
            spell_level: 0,
            debuffable: true,
            over_time: None,
            on_hit: None,
            state: None,
        };
        let with = Effect { third: 9, ..Effect::new(788, 125, 4) };
        assert_eq!(
            gie_side_packet(&b, 5, 900, &with),
            Some(BuffPacket {
                effect: 108,
                target: 5,
                fields: vec!["4".into(), "".into(), "".into(), "".into()],
                duration: 2,
                spell: 900
            })
        );
        assert_eq!(gie_side_packet(&b, 5, 900, &Effect::new(788, 12, 4)), None, "another first argument sends none");
        assert_eq!(gie_side_packet(&b, 5, 900, &Effect::new(79, 125, 4)), None, "only the effect 788");
    }

    #[test]
    fn a_disconnected_character_that_is_not_playing_only_gets_the_message() {
        let (g, mut fight) = started_two();
        let table = SpellTable::default();
        assert_eq!(fight.disconnect(2, "Beta", &g, &table), vec![info_of("1182", "Beta~20")]);
        assert_eq!(fight.current, 0, "the first character still plays");
    }
}
