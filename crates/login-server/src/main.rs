//! Runs the login server on 127.0.0.1.
//!
//! Usage: `login-server --store FILE --game ID@HOST:PORT [--game...] [--port 450] [--version 1.39.8]`

use login_server::{Accounts, Config, ServerEntry, Shared};
use retro_protocol::CLIENT_VERSION;
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::Arc;

struct Args {
    port: u16,
    store: PathBuf,
    games: Vec<ServerEntry>,
    version: String,
}

fn parse_args(mut raw: impl Iterator<Item = String>) -> Result<Args, String> {
    let mut args = Args { port: 450, store: PathBuf::new(), games: Vec::new(), version: CLIENT_VERSION.into() };
    let mut has_store = false;
    while let Some(flag) = raw.next() {
        let mut value = || raw.next().ok_or_else(|| format!("{flag} needs a value"));
        match flag.as_str() {
            "--port" => args.port = value()?.parse().map_err(|_| "--port: not a number".to_owned())?,
            "--store" => {
                args.store = value()?.into();
                has_store = true;
            }
            "--game" => args.games.push(ServerEntry::parse(&value()?)?),
            "--version" => args.version = value()?,
            other => return Err(format!("unknown argument {other}")),
        }
    }
    if !has_store {
        return Err("--store FILE is required".into());
    }
    if args.games.is_empty() {
        return Err("at least one --game ID@HOST:PORT is required".into());
    }
    Ok(args)
}

fn main() {
    let args = match parse_args(std::env::args().skip(1)) {
        Ok(args) => args,
        Err(message) => {
            eprintln!("login-server: {message}");
            std::process::exit(2);
        }
    };
    let accounts = match store::Store::open(&args.store)
        .and_then(|store| Accounts::from_store(&store).map(|accounts| accounts.attach(Arc::new(store))))
    {
        Ok(accounts) => accounts,
        Err(message) => {
            eprintln!("login-server: {message}");
            std::process::exit(2);
        }
    };
    let listener = match TcpListener::bind(("127.0.0.1", args.port)) {
        Ok(listener) => listener,
        Err(e) => {
            eprintln!("login-server: cannot bind 127.0.0.1:{}: {e}", args.port);
            std::process::exit(1);
        }
    };
    let config = Config { version: args.version, accounts, servers: args.games };
    println!("login-server listening on 127.0.0.1:{}", args.port);
    login_server::serve(listener, Arc::new(Shared::new(config)));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> impl Iterator<Item = String> + '_ {
        line.split_whitespace().map(str::to_owned)
    }

    #[test]
    fn arguments_are_read_and_checked() {
        let a = parse_args(words("--store a.redb --game 601@127.0.0.1:5555 --port 4500")).unwrap();
        assert_eq!((a.port, a.games.len(), a.version.as_str()), (4500, 1, CLIENT_VERSION));
        assert!(parse_args(words("--game 601@127.0.0.1:5555")).is_err());
        assert!(parse_args(words("--store a.redb")).is_err());
        assert!(parse_args(words("--store a.redb --game 601@127.0.0.1:5555 --host 0.0.0.0")).is_err());
    }
}
