//! Fight messages (C19): parsing and writing with synthetic samples in the game format.

use retro_protocol::fight::{FightAction, FightJoin, FightPlaces, FighterTurnState};
use retro_protocol::ids::CellId;
use retro_protocol::path::encode_cell;
use retro_protocol::ServerMessage as S;

fn round_trip(t: &str) -> S {
    let m = S::read(t).unwrap_or_else(|e| panic!("{t}: {e}"));
    assert!(!matches!(m, S::Unknown(_)), "{t} stayed unknown");
    assert_eq!(m.write(), t, "write of {m:?}");
    m
}

#[test]
fn placement_messages() {
    let m = round_trip("GJK2|1|0|0|45000|4");
    assert_eq!(
        m,
        S::FightJoined(FightJoin {
            state: 2,
            cancel_button: true,
            duel: false,
            spectator: false,
            time_ms: 45000,
            kind: 4
        })
    );
    let places = format!("GP{}{}|{}|1", encode_cell(CellId(200)), encode_cell(CellId(229)), encode_cell(CellId(300)));
    let S::FightPlaces(FightPlaces { teams, my_team }) = round_trip(&places) else { panic!() };
    assert_eq!((teams[0].clone(), teams[1].clone(), my_team), (vec![CellId(200), CellId(229)], vec![CellId(300)], 1));
    assert_eq!(round_trip("GIC|5;214;1|-2;300;1"), S::FightCells(vec![(5, CellId(214)), (-2, CellId(300))]));
    assert_eq!(round_trip("GR15"), S::FighterReady { ready: true, id: 5 });
    assert_eq!(round_trip("GR0-2"), S::FighterReady { ready: false, id: -2 });
    assert_eq!(round_trip("GS"), S::FightStarted);
}

#[test]
fn turn_messages() {
    assert_eq!(round_trip("GTL|5|-2"), S::TurnOrder(vec![5, -2]));
    assert_eq!(round_trip("GTS5|29000"), S::TurnStarted { id: 5, time_ms: 29000 });
    // the server may add the turn number after the time
    assert_eq!(S::read("GTS5|29000|3").unwrap(), S::TurnStarted { id: 5, time_ms: 29000 });
    assert_eq!(round_trip("GTF5"), S::TurnFinished(5));
    assert_eq!(round_trip("GTR-2"), S::TurnReady(-2));
    assert_eq!(
        round_trip("Gt5|+7;Breeze;12"),
        S::FightTeamMember { leader: 5, id: 7, name: "Breeze".to_owned(), level: 12 }
    );
    let S::FighterStates(v) = round_trip("GTM|5;0;55;6;3;214;;55|-2;1|-3;0;10;4;2;-1;;12") else { panic!() };
    assert_eq!(v[0], FighterTurnState::Alive { id: 5, life: 55, ap: 6, mp: 3, cell: Some(CellId(214)), max_life: 55 });
    assert_eq!(v[1], FighterTurnState::Dead(-2));
    assert!(matches!(v[2], FighterTurnState::Alive { cell: None, .. }), "hidden fighter");
    assert_eq!(round_trip("GAS5"), S::ActionStarted(5));
    assert_eq!(round_trip("GAF2|5"), S::ActionFinishedBy { n: 2, id: 5 });
    let S::FightEnded { duration_ms, .. } = round_trip("GE12345|5|0|2;5;Eu;1;0") else { panic!() };
    assert_eq!(duration_ms, Some(12345));
}

#[test]
fn fight_end_entries_read_back_in_both_forms() {
    use retro_protocol::fight::{read_fight_end, FightEndEntry};
    // the short form (13 fields) and the long one with the figure (14 fields); empty fields are zero
    let raw = "9000|5|0|2;5;Prova;4;0;100;250;500;40;;;;70|2;-2000;Monstro;3;1;0;0;0;0;;;;0|";
    let end = read_fight_end(raw).expect("reads");
    assert_eq!((end.duration_ms, end.me, end.kind, end.entries.len()), (9000, 5, 0, 2));
    assert_eq!(
        end.entries[0],
        FightEndEntry {
            situation: 2,
            id: 5,
            name: "Prova".into(),
            level: 4,
            dead: false,
            xp_min: 100,
            xp: 250,
            xp_max: 500,
            xp_won: 40,
            kamas_won: 70,
            items: String::new(),
            pvp: None,
        }
    );
    assert!(end.entries[1].dead);
    let long = read_fight_end("9|5|0|2;5;Prova;4;21;0;100;250;500;40;;;;70|").expect("the figure form reads");
    assert_eq!((long.entries[0].xp, long.entries[0].kamas_won), (250, 70));
    assert!(read_fight_end("9|5|0|2;5;Prova;4;0|").is_err(), "a short entry is an error");
    // the loser of a duel has no figure and no gains
    let duel = read_fight_end("9|5|0|2;5;Prova;4;21;0;100;250;500;0;;;;0|0;6;Rival;3;;1;10;20;30;;;;|").unwrap();
    let loser = &duel.entries[1];
    assert_eq!(
        (loser.situation, loser.dead, loser.xp_min, loser.xp, loser.xp_max, loser.kamas_won),
        (0, true, 10, 20, 30, 0)
    );
}

#[test]
fn an_alignment_fight_entry_reads_the_honor_bar_and_the_marks() {
    use retro_protocol::fight::{read_fight_end, PvpEnd};
    // a winner with the grade 2 and a dishonor taken off, then a loser who lost honor
    let raw =
        "5000|5|1|2;5;Alfa;40;21;0;500;900;1500;120;2;3;-1;;0;0;0;0;0|0;6;Beta;38;22;1;0;300;500;-95;1;0;0;;0;0;0;0;0|";
    let end = read_fight_end(raw).expect("reads");
    assert_eq!((end.kind, end.entries.len()), (1, 2));
    let win = &end.entries[0];
    assert_eq!((win.situation, win.xp_min, win.xp, win.xp_max, win.xp_won), (2, 500, 900, 1500, 120));
    assert_eq!(win.pvp, Some(PvpEnd { grade: 2, dishonor: 3, dishonor_won: -1 }));
    let lose = &end.entries[1];
    assert_eq!((lose.situation, lose.dead, lose.xp_won), (0, true, -95));
}

#[test]
fn fight_actions() {
    let read = |t: &str| {
        let S::GameAction { kind, fields, .. } = S::read(t).unwrap() else { panic!("{t}") };
        FightAction::read(kind, &fields)
    };
    assert_eq!(
        read("GA;300;5;3,229,0,2,"),
        Some(FightAction::SpellCast {
            caster: 5,
            spell: 3,
            cell: CellId(229),
            animation: 0,
            level: 2,
            critical: false,
            infos: String::new(),
        })
    );
    assert!(matches!(read("GA;301;5;3,229,0,2,"), Some(FightAction::SpellCast { critical: true, .. })));
    assert_eq!(read("GA;302;5;3"), Some(FightAction::SpellFailed { caster: 5, spell: 3 }));
    assert!(matches!(read("GA;300;5;3,229,1104,2,"), Some(FightAction::SpellCast { animation: 1104, .. })));
    assert_eq!(read("GA;100;5;-2,-17"), Some(FightAction::Life { source: 5, target: -2, delta: -17 }));
    assert_eq!(read("GA;100;5;5,+8"), Some(FightAction::Life { source: 5, target: 5, delta: 8 }));
    assert_eq!(read("GA;102;5;5,-3"), Some(FightAction::Ap { target: 5, delta: -3 }));
    assert_eq!(read("GA;129;5;5,-2"), Some(FightAction::Mp { target: 5, delta: -2 }));
    assert_eq!(read("GA;950;5;5,8,1"), Some(FightAction::State { caster: 5, target: 5, state: 8, on: true }));
    assert_eq!(read("GA;951;5;5,8,0"), None, "other actions stay generic");
    for a in [
        FightAction::SpellCast {
            caster: 5,
            spell: 3,
            cell: CellId(229),
            animation: 7,
            level: 2,
            critical: false,
            infos: String::new(),
        },
        FightAction::Life { source: 5, target: -2, delta: -17 },
        FightAction::Ap { target: 5, delta: -3 },
        FightAction::Mp { target: 5, delta: -2 },
    ] {
        let (kind, fields) = a.write();
        assert_eq!(FightAction::read(kind, &fields), Some(a));
    }
}

#[test]
fn weapon_strike_actions() {
    let read = |t: &str| {
        let S::GameAction { kind, fields, .. } = S::read(t).unwrap() else { panic!("{t}") };
        FightAction::read(kind, &fields)
    };
    assert_eq!(read("GA;303;5;229"), Some(FightAction::WeaponStrike { caster: 5, cell: CellId(229) }));
    assert_eq!(read("GA;301;5;0"), Some(FightAction::WeaponCritical { caster: 5 }));
    assert_eq!(read("GA;305;5;"), Some(FightAction::WeaponFumble { caster: 5 }));
    assert!(matches!(read("GA;301;5;3,229,0,2,"), Some(FightAction::SpellCast { critical: true, .. })));
    for a in [
        FightAction::WeaponStrike { caster: 5, cell: CellId(229) },
        FightAction::WeaponCritical { caster: 5 },
        FightAction::WeaponFumble { caster: 5 },
    ] {
        let (kind, fields) = a.write();
        assert_eq!(FightAction::read(kind, &fields), Some(a));
    }
}

#[test]
fn fight_list_details_and_options() {
    use retro_protocol::fight::{FightDetails, FightListing, TeamListing};
    let t = |kind, alignment, size| TeamListing { kind, alignment, size };
    let S::FightList(list) = round_trip("fL3;-1;0,0,2;1,0,3|4;1700000;0,1,1;0,2,1") else { panic!() };
    assert_eq!(list[0], FightListing { id: 3, started: None, teams: [t(0, 0, 2), t(1, 0, 3)] });
    assert_eq!(list[1].started, Some(1_700_000));
    assert_eq!(round_trip("fL"), S::FightList(Vec::new()));
    assert!(S::read("fL3;x").is_err());
    let S::FightDetails(d) = round_trip("fD3|Ana~12;Bia~9;|42~5;") else { panic!() };
    assert_eq!(d, FightDetails { id: 3, teams: [vec![("Ana".into(), 12), ("Bia".into(), 9)], vec![("42".into(), 5)]] });
    assert_eq!(round_trip("Go+A77"), S::FightOption { on: true, option: 'A', owner: 77 });
    assert_eq!(round_trip("Go-S77"), S::FightOption { on: false, option: 'S', owner: 77 });
    assert!(S::read("Go+Z77").is_err());
    assert_eq!(round_trip("GV"), S::FightLeft);
}

#[test]
fn fight_option_requests() {
    use retro_protocol::ClientMessage as C;
    for (text, message) in [
        ("fD12", C::FightDetails(12)),
        ("fL", C::FightList),
        ("fN", C::FightBlockJoiners),
        ("fP", C::FightPartyOnly),
        ("fH", C::FightAskHelp),
        ("fS", C::FightBlockSpectators),
        ("GQ", C::LeaveFight(None)),
        ("GQ77", C::LeaveFight(Some(77))),
    ] {
        let read = C::read(text, retro_protocol::ClientPhase::Normal).unwrap();
        assert_eq!(read, message);
        assert_eq!(read.write(), text);
    }
}
