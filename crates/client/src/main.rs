//! `client`: the game with a window.
//!
//! On the Mac, with the data pack and the server running:
//!   DOFUS_RETRO_DADOS=~/DofusDados cargo run --release -p client --features window,sound
//! Without data pack and server (synthetic world, to see the window working):
//!   cargo run --release -p client --features window,sound -- --synthetic

use client::app::{App, SilentPlayer, SoundPlayer};
use retro_game::resources::Resources;
use retro_game::texts;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant};

struct Options {
    login: String,
    account: String,
    password: String,
    server: Option<u16>,
    pack: Option<PathBuf>,
    client: Option<PathBuf>,
    synthetic: bool,
    headless: Option<f64>,
    capture: Option<PathBuf>,
    record: Option<PathBuf>,
    enter: bool,
    script: Option<String>,
    character: Option<String>,
    from: usize,
    every_ms: u64,
    /// `--volume N`: master sound volume, 0 to 100.
    volume: u8,
    /// `--fps N`: frames a second of the window (a lower rate keeps the machine cool on long unattended runs).
    fps: u32,
    shot: Option<PathBuf>,
    /// `--only NAME[,NAME]`: with `--shot`, writes only the frames whose file name has one of these words.
    only: Vec<String>,
    shot_options: retro_game::shot::ShotOptions,
}

fn read_options() -> Result<Options, String> {
    let mut o = Options {
        login: "127.0.0.1:450".into(),
        account: String::new(),
        password: String::new(),
        server: None,
        pack: retro_data::destination::data_dir(),
        client: None,
        synthetic: false,
        headless: None,
        capture: None,
        record: None,
        enter: false,
        script: None,
        character: None,
        from: 1,
        every_ms: 1000,
        volume: 100,
        fps: 60,
        shot: None,
        only: Vec::new(),
        shot_options: retro_game::shot::ShotOptions {
            map: 0,
            cell: None,
            sprite: None,
            fight: false,
            now_ms: 0,
            effect: None,
            classes: false,
        },
    };
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut value = || args.next().ok_or_else(|| texts::option_needs_value(&a));
        match a.as_str() {
            "--login" => o.login = value()?,
            "--account" => o.account = value()?,
            "--password" => o.password = value()?,
            "--server" => o.server = Some(value()?.parse().map_err(|_| texts::INVALID_SERVER)?),
            "--pack" => o.pack = Some(value()?.into()),
            "--client-dir" => o.client = Some(value()?.into()),
            "--synthetic" => o.synthetic = true,
            "--headless" => o.headless = Some(value()?.parse().map_err(|_| texts::INVALID_SECONDS)?),
            "--capture" => o.capture = Some(value()?.into()),
            "--enter" => o.enter = true,
            "--script" => o.script = Some(value()?),
            "--character" => o.character = Some(value()?),
            "--from" => o.from = value()?.parse().map_err(|_| texts::INVALID_NUMBER)?,
            "--record" => o.record = Some(value()?.into()),
            "--fps" => {
                o.fps = value()?.parse::<u32>().ok().filter(|v| (1..=60).contains(v)).ok_or(texts::INVALID_NUMBER)?
            }
            "--volume" => o.volume = value()?.parse::<u8>().ok().filter(|v| *v <= 100).ok_or(texts::INVALID_NUMBER)?,
            "--every" => o.every_ms = value()?.parse().map_err(|_| texts::INVALID_NUMBER)?,
            "--shot" => o.shot = Some(value()?.into()),
            "--only" => o.only = value()?.split(',').map(str::to_owned).filter(|w| !w.is_empty()).collect(),
            "--map" => o.shot_options.map = value()?.parse().map_err(|_| texts::INVALID_NUMBER)?,
            "--cell" => o.shot_options.cell = Some(value()?.parse().map_err(|_| texts::INVALID_NUMBER)?),
            "--sprite" => o.shot_options.sprite = Some(value()?.parse().map_err(|_| texts::INVALID_NUMBER)?),
            "--time" => o.shot_options.now_ms = value()?.parse().map_err(|_| texts::INVALID_NUMBER)?,
            "--fight" => o.shot_options.fight = true,
            "--classes" => o.shot_options.classes = true,
            "--efeito" => o.shot_options.effect = Some(value()?.parse().map_err(|_| texts::INVALID_NUMBER)?),
            "-h" | "--help" => return Err(String::new()),
            other => return Err(texts::unknown_option(other)),
        }
    }
    Ok(o)
}

/// The script `--script` names (None without it); the error is the exit code after the message was printed.
fn build_script(o: &Options) -> Result<Option<client::script::Script>, ExitCode> {
    let script = match o.script.as_deref() {
        None => None,
        Some("tutorial") => {
            let mut s = client::script::Script::new(client::script::tutorial_start());
            s.start_at(o.from);
            Some(s)
        }
        Some("incarnam200-dungeon") => {
            let mut s = client::script::Script::new(client::script::incarnam_200_dungeon());
            s.start_at(o.from);
            Some(s)
        }
        Some("incarnam200") => {
            let mut s = client::script::Script::new(client::script::incarnam_200());
            s.start_at(o.from);
            Some(s)
        }
        Some(other) if other.starts_with("fight:") => match client::script::fight_script(other) {
            Ok(goals) => Some(client::script::Script::new(goals)),
            Err(message) => {
                eprintln!("{message}");
                return Err(ExitCode::from(2));
            }
        },
        Some(other) if other.starts_with("steps:") => match client::script::steps_script(other) {
            Ok(goals) => Some(client::script::Script::new(goals)),
            Err(message) => {
                eprintln!("{message}");
                return Err(ExitCode::from(2));
            }
        },
        Some(other) if other.starts_with("exit:") => match client::script::exit_script(other) {
            Ok(goals) => Some(client::script::Script::new(goals)),
            Err(message) => {
                eprintln!("{message}");
                return Err(ExitCode::from(2));
            }
        },
        Some(other)
            if other.split('+').all(|p| {
                p == "inventory"
                    || p == "close"
                    || p.starts_with("wear:")
                    || p.starts_with("shop:")
                    || p.starts_with("buy:")
                    || p.starts_with("sell:")
                    || p == "accept"
                    || p == "ready"
                    || p.starts_with("trade:")
                    || p.starts_with("offer:")
                    || p.starts_with("kamas:")
            }) =>
        {
            match client::script::item_script(other) {
                Ok(goals) => Some(client::script::Script::new(goals)),
                Err(message) => {
                    eprintln!("{message}");
                    return Err(ExitCode::from(2));
                }
            }
        }
        Some(other) => {
            eprintln!("{}", texts::unknown_script(other));
            return Err(ExitCode::from(2));
        }
    };
    Ok(script)
}

fn player(volume: u8) -> Box<dyn SoundPlayer> {
    #[cfg(feature = "sound")]
    {
        match client::audio::RodioPlayer::new(f32::from(volume) / 100.0) {
            Ok(t) => return Box::new(t),
            Err(e) => eprintln!("{}", texts::no_sound(&e)),
        }
    }
    #[cfg(not(feature = "sound"))]
    let _ = volume; // without sound there is nothing to set the volume of
    Box::new(SilentPlayer::default())
}

/// `--shot`: frames of a pack map (fight) without server or window.
fn shot(o: &Options, folder: &std::path::Path) -> ExitCode {
    let Some(pack) = &o.pack else {
        eprintln!("{}", texts::SHOT_NEEDS_PACK);
        return ExitCode::from(2);
    };
    if o.shot_options.map == 0 {
        eprintln!("{}", texts::SHOT_NEEDS_MAP);
        return ExitCode::from(2);
    }
    let mut rec = match Resources::open(pack, "pt") {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{}", texts::data_pack_error(&pack.display().to_string(), &e));
            return ExitCode::from(1);
        }
    };
    let frames = match retro_game::shot::frames(&mut rec, &o.shot_options) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("{}", texts::shot_error(&e));
            return ExitCode::from(1);
        }
    };
    if let Err(e) = std::fs::create_dir_all(folder) {
        eprintln!("{}", texts::shot_error(&e));
        return ExitCode::from(1);
    }
    for (name, img) in
        frames.into_iter().filter(|(name, _)| o.only.is_empty() || o.only.iter().any(|w| name.contains(w.as_str())))
    {
        let file = folder.join(name);
        if let Err(e) = std::fs::write(&file, retro_data::png::write(&img)) {
            eprintln!("{}", texts::shot_error(&e));
            return ExitCode::from(1);
        }
        println!("{}", texts::shot_written(&file.display().to_string()));
    }
    ExitCode::SUCCESS
}

fn main() -> ExitCode {
    let mut o = match read_options() {
        Ok(o) => o,
        Err(e) => {
            if !e.is_empty() {
                eprintln!("{e}");
            }
            eprintln!("{}", texts::CLIENT_HELP);
            return ExitCode::from(2);
        }
    };
    if o.synthetic {
        let folder = std::env::temp_dir().join(format!("dofus-retro-sintetico-{}", std::process::id()));
        if let Err(e) = retro_game::synthetic::write_pack(&folder) {
            eprintln!("{}", texts::synthetic_pack_not_written(&e));
            return ExitCode::from(1);
        }
        let cfg = headless_client::fake_server::WorldConfig::default();
        let (account, password) = (cfg.account.clone(), cfg.password.clone());
        match headless_client::fake_server::FakeServer::start(cfg) {
            Ok(s) => o.login = format!("127.0.0.1:{}", s.login_port),
            Err(e) => {
                eprintln!("{}", texts::fake_server_not_started(&e));
                return ExitCode::from(1);
            }
        }
        o.pack = Some(folder);
        o.account = account;
        o.password = password;
        let pack = o.pack.as_ref().map(|p| p.display().to_string()).unwrap_or_default();
        println!("{}", texts::synthetic_world(&pack, &o.login));
    }
    if let Some(folder) = &o.shot {
        return shot(&o, folder);
    }
    let resources = match &o.pack {
        Some(p) => match Resources::open(p, "pt") {
            Ok(r) => Some(r),
            Err(e) => {
                eprintln!("{}", texts::data_pack_error(&p.display().to_string(), &e));
                return ExitCode::from(1);
            }
        },
        None => {
            eprintln!("{}", texts::NO_DATA_PACK);
            None
        }
    };
    let mut app = App::new(resources, o.login.clone(), player(o.volume));
    app.client_dir = o.client.clone();
    // what the client keeps for itself (equipment sets, custom keys): next to the other settings of the user
    if let Some(home) = std::env::var_os("HOME") {
        app.use_store(std::path::Path::new(&home).join(".retro-client").join("client-store.json"));
    }
    app.ui.account = o.account.clone();
    app.ui.password = o.password.clone();
    app.ui.preferred_server = o.server.map(retro_protocol::ids::ServerId);
    if let Some(name) = &o.character {
        app.ui.new_name = name.clone();
    }

    if let Some(secs) = o.headless {
        let start = Instant::now();
        let mut recorder = o.record.as_deref().map(|f| client::record::Recorder::new(f, o.every_ms));
        let mut confirmed = None;
        let mut script = match build_script(&o) {
            Ok(s) => s,
            Err(code) => return code,
        };
        let mut outcome = client::script::Outcome::Running;
        while start.elapsed().as_secs_f64() < secs {
            let now = start.elapsed().as_millis() as u64;
            app.step(now);
            // confirms on entering an entry screen and again every 3 s while still there (server still starting)
            let again = confirmed.is_none_or(|(s, at)| s != app.ui.screen || now >= at + 3000);
            if o.enter && again && client::record::enters(app.ui.screen) {
                confirmed = Some((app.ui.screen, now));
                if app.ui.screen == retro_game::ui::Screen::Characters && app.ui.characters.is_empty() {
                    // with no character, Confirm only says so: the Create button is clicked (its centre, `ui.rs`)
                    app.event(retro_game::ui::Event::Click { x: 540.0, y: 463.0 });
                } else {
                    app.event(retro_game::ui::Event::Confirm);
                }
            }
            if let Some(r) = &mut recorder {
                if let Err(e) = r.tick(&mut app, now) {
                    eprintln!("{}", texts::capture_error(&e));
                    return ExitCode::from(1);
                }
            }
            if let Some(s) = &mut script {
                if app.ui.screen == retro_game::ui::Screen::Game {
                    outcome = s.tick(&mut app, now);
                    if outcome != client::script::Outcome::Running {
                        break;
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(16));
        }
        if let Some(s) = &script {
            for line in &s.log {
                println!("{line}");
            }
            println!("{}", texts::script_outcome(&format!("{outcome:?}")));
        }
        for (prefix, (count, sample)) in &app.unknown {
            println!("{}", texts::probe_unknown(prefix, *count, sample));
        }
        if let Some(r) = &mut recorder {
            let step = format!("{}-end", client::record::step_name(&app));
            if let Err(e) = r.write(&mut app, &step) {
                eprintln!("{}", texts::capture_error(&e));
                return ExitCode::from(1);
            }
            let folder = o.record.as_ref().map(|f| f.display().to_string()).unwrap_or_default();
            println!("{}", texts::frames_recorded(r.written.len(), &folder));
        }
        if let Some(file) = &o.capture {
            let img = app.frame().clone();
            if let Err(e) = std::fs::write(file, retro_data::png::write(&img)) {
                eprintln!("{}", texts::capture_error(&e));
                return ExitCode::from(1);
            }
        }
        println!("{}", texts::final_screen(&app.ui.screen, &app.ui.notice));
        return ExitCode::SUCCESS;
    }

    #[cfg(feature = "window")]
    {
        let drive = client::window::Drive {
            script: match build_script(&o) {
                Ok(s) => s,
                Err(code) => return code,
            },
            enter: o.enter,
            frame_ms: u64::from(1000 / o.fps),
            recorder: o.record.as_deref().map(|f| client::record::Recorder::new(f, o.every_ms)),
            ..Default::default()
        };
        match client::window::run(app, drive) {
            Ok(code) => ExitCode::from(code),
            Err(e) => {
                eprintln!("{}", texts::window_error(&e));
                ExitCode::from(1)
            }
        }
    }
    #[cfg(not(feature = "window"))]
    {
        let _ = app;
        eprintln!("{}", texts::BUILT_WITHOUT_WINDOW);
        ExitCode::from(2)
    }
}
