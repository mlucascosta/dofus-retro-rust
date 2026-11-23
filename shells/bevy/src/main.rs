//! Bevy shell. Without arguments it opens the window: the core starts on the login screen, with no server; mouse and
//! keyboard go to it, and the frame comes from it every tick. Needs the data pack folder in `DOFUS_RETRO_DADOS`.
//!
//! `--play ROTEIRO` runs a script with no window (see `bevy_shell::play`), against the server of `--login`:
//!   DOFUS_RETRO_DADOS=~/DofusDados cargo run --release -- --play passeio.txt --record PASTA --every 150 \
//!     --account CONTA --password SENHA

use bevy_shell::build_app;
use bevy_shell::play;
use client::app::{App, SilentPlayer};
use retro_game::resources::Resources;
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "uso: bevy-shell (janela)\n     bevy-shell --play ROTEIRO [--record PASTA] [--every MS] [--login ENDERECO] [--account CONTA] [--password SENHA]";

/// The options of `--play`.
#[derive(Debug, Default, PartialEq)]
struct PlayArgs {
    script: PathBuf,
    record: Option<PathBuf>,
    every_ms: Option<u64>,
    login: String,
    account: String,
    password: String,
}

fn read_play_args(args: &[String]) -> Result<PlayArgs, String> {
    let mut play = PlayArgs { login: "127.0.0.1:450".into(), ..PlayArgs::default() };
    let mut script = None;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let mut value = || it.next().cloned().ok_or_else(|| format!("{arg} pede um valor"));
        match arg.as_str() {
            "--play" => script = Some(PathBuf::from(value()?)),
            "--record" => play.record = Some(PathBuf::from(value()?)),
            "--every" => play.every_ms = Some(value()?.parse().map_err(|_| "--every pede milissegundos".to_string())?),
            "--login" => play.login = value()?,
            "--account" => play.account = value()?,
            "--password" => play.password = value()?,
            other => return Err(format!("opção desconhecida: {other}")),
        }
    }
    play.script = script.ok_or("falta --play ROTEIRO")?;
    Ok(play)
}

fn pack() -> Result<Resources, ExitCode> {
    let Some(pack) = std::env::var_os("DOFUS_RETRO_DADOS").map(PathBuf::from) else {
        eprintln!("set DOFUS_RETRO_DADOS to the data pack folder");
        return Err(ExitCode::from(2));
    };
    Resources::open(&pack, "pt").map_err(|e| {
        eprintln!("data pack: {e}");
        ExitCode::from(1)
    })
}

fn play(args: &[String]) -> ExitCode {
    let options = match read_play_args(args) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("{e}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let script = match std::fs::read_to_string(&options.script) {
        Ok(text) => text,
        Err(e) => {
            eprintln!("roteiro {}: {e}", options.script.display());
            return ExitCode::from(1);
        }
    };
    let steps = match play::parse(&script) {
        Ok(steps) => steps,
        Err(e) => {
            eprintln!("roteiro: {e}");
            return ExitCode::from(2);
        }
    };
    let resources = match pack() {
        Ok(r) => r,
        Err(code) => return code,
    };
    let mut core = App::new(Some(resources), options.login.clone(), Box::new(SilentPlayer::default()));
    core.ui.account = options.account.clone();
    core.ui.password = options.password.clone();
    let mut app = build_app(true, Box::new(core));
    let run = play::Options {
        record: options.record.clone(),
        every_ms: options.every_ms,
        account: options.account.clone(),
        password: options.password.clone(),
    };
    match play::run(&mut app, &steps, &run, &mut |line| println!("{line}")) {
        Ok(frames) => {
            println!("quadros gravados: {frames}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("roteiro: {e}");
            ExitCode::from(1)
        }
    }
}

fn window() -> ExitCode {
    let resources = match pack() {
        Ok(r) => r,
        Err(code) => return code,
    };
    let core = App::new(Some(resources), String::new(), Box::new(SilentPlayer::default()));
    build_app(false, Box::new(core)).run();
    ExitCode::SUCCESS
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        window()
    } else {
        play(&args)
    }
}
