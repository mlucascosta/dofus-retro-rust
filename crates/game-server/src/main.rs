//! Runs the game server alone on 127.0.0.1. Its ticket store is empty: a ticket only comes from a login in the same
//! process, so run `crates/server` (login and game together) to play. Here every ticket is refused.
//!
//! Usage: `game-server --characters FILE [--server 601] [--port 5555]`

use game_server::{Characters, Shared};
use retro_protocol::ids::ServerId;
use server_common::new_shared_tickets;
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::Arc;

struct Args {
    port: u16,
    server: ServerId,
    characters: PathBuf,
}

fn parse_args(mut raw: impl Iterator<Item = String>) -> Result<Args, String> {
    let mut args = Args { port: 5555, server: ServerId(601), characters: PathBuf::new() };
    let mut has_characters = false;
    while let Some(flag) = raw.next() {
        let mut value = || raw.next().ok_or_else(|| format!("{flag} needs a value"));
        match flag.as_str() {
            "--port" => args.port = value()?.parse().map_err(|_| "--port: not a number".to_owned())?,
            "--server" => args.server = value()?.parse().map_err(|_| "--server: not a number".to_owned())?,
            "--characters" => {
                args.characters = value()?.into();
                has_characters = true;
            }
            other => return Err(format!("unknown argument {other}")),
        }
    }
    if !has_characters {
        return Err("--characters FILE is required".into());
    }
    Ok(args)
}

fn main() {
    let args = match parse_args(std::env::args().skip(1)) {
        Ok(args) => args,
        Err(message) => {
            eprintln!("game-server: {message}");
            std::process::exit(2);
        }
    };
    let characters = match Characters::from_file(&args.characters) {
        Ok(characters) => characters,
        Err(message) => {
            eprintln!("game-server: {message}");
            std::process::exit(2);
        }
    };
    let listener = match TcpListener::bind(("127.0.0.1", args.port)) {
        Ok(listener) => listener,
        Err(e) => {
            eprintln!("game-server: cannot bind 127.0.0.1:{}: {e}", args.port);
            std::process::exit(1);
        }
    };
    println!(
        "game-server listening on 127.0.0.1:{} (server {}), no login: no ticket is accepted",
        args.port, args.server
    );
    game_server::serve(listener, Arc::new(Shared::new(args.server, characters, new_shared_tickets())));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> impl Iterator<Item = String> + '_ {
        line.split_whitespace().map(str::to_owned)
    }

    #[test]
    fn arguments_are_read_and_checked() {
        let a = parse_args(words("--characters c.txt --port 5600 --server 602")).unwrap();
        assert_eq!((a.port, a.server.0), (5600, 602));
        assert!(parse_args(words("--port 5600")).is_err());
        assert!(parse_args(words("--characters c.txt --host 0.0.0.0")).is_err());
    }
}
