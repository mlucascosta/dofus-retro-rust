//! headless-client: proves over the network that it is possible to log in and reach the first map.
//! Exits with 0 if every step passed and with 1 on the first failure (2 for an invalid argument).

use headless_client::{probe, Options, StepTarget};
use retro_game::texts;
use retro_protocol::ids::{BreedId, Gender, ServerId};
use std::process::ExitCode;
use std::time::Duration;

fn read_options() -> Result<Options, String> {
    let mut o = Options { pack: retro_data::destination::data_dir(), ..Options::default() };
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut value = || args.next().ok_or_else(|| texts::option_needs_value(&a));
        match a.as_str() {
            "--login" => o.login = value()?,
            "--account" => o.account = value()?,
            "--password" => o.password = value()?,
            "--name" => o.name = value()?,
            "--breed" => o.breed = BreedId(value()?.parse().map_err(|_| texts::INVALID_BREED)?),
            "--gender" => {
                o.gender = Gender::from_number(value()?.parse().map_err(|_| texts::INVALID_GENDER)?)
                    .ok_or(texts::GENDER_RANGE)?
            }
            "--server" => o.server = ServerId(value()?.parse().map_err(|_| texts::INVALID_SERVER)?),
            "--version" => o.version = value()?,
            "--client-dir" => o.client_dir = Some(value()?.into()),
            "--timeout" => o.timeout = Duration::from_secs_f64(value()?.parse().map_err(|_| texts::INVALID_TIME)?),
            "--wait" => {
                let s = Duration::from_secs_f64(value()?.parse().map_err(|_| texts::INVALID_WAIT)?);
                o.retry_delay = s;
                o.wait_before_game = s;
            }
            "--use-login-host" => o.use_login_host = true,
            "--pack" => o.pack = Some(value()?.into()),
            "--walk" => o.targets.push(StepTarget::read(&value()?).ok_or(texts::INVALID_TARGET)?),
            "--fight" => o.fight = true,
            "--admin" => o.admin.push(value()?),
            "--fight-time" => {
                o.fight_time = Duration::from_secs_f64(value()?.parse().map_err(|_| texts::INVALID_TIME)?)
            }
            "--time-per-cell" => {
                o.time_per_cell = Duration::from_millis(value()?.parse().map_err(|_| texts::INVALID_TIME)?)
            }
            "-h" | "--help" => return Err(String::new()),
            other => return Err(texts::unknown_option(other)),
        }
    }
    Ok(o)
}

fn main() -> ExitCode {
    let o = match read_options() {
        Ok(o) => o,
        Err(e) => {
            if !e.is_empty() {
                eprintln!("{e}");
            }
            eprintln!("{}", texts::HEADLESS_HELP);
            return ExitCode::from(2);
        }
    };
    let mut out = std::io::stdout();
    match probe(&o, &mut out) {
        Ok(r) => {
            for (head, n, sample) in &r.unknown {
                println!("{}", texts::probe_unknown(head, *n, sample));
            }
            println!("{}", texts::probe_passed(r.steps.len()));
            ExitCode::SUCCESS
        }
        Err(e) => {
            println!("{}", texts::probe_failed(&e));
            ExitCode::from(1)
        }
    }
}
