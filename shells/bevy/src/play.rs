//! Scripted play: a text script of actions that the shell plays on the core, with no window. Each action goes through the
//! same input path as the window: the events that [`crate::forward_input`] reads (cursor, left button, keys). So a
//! script checks the input path too, not only the core.
//!
//! Script lines, one action each (blank lines and lines starting with `#` are skipped):
//! - `wait MS`: runs the game for MS milliseconds (the clock and the network keep going);
//! - `click X Y`: moves the pointer to the frame point (X, Y) and presses the left button there;
//! - `key Enter|Tab|Backspace|Space`: presses one command key;
//! - `type TEXT`: types the characters of TEXT; `$CONTA` and `$SENHA` stand for the account and the password given on
//!   the command line, so the script itself never holds them;
//! - `shot NAME`: writes the core's frame now to `RECORD/NN-NAME.png` (NN counts the frames written).
//!
//! With `--every MS`, a frame is also written every MS milliseconds during `wait` (`NN-tempo-<ms>.png`).

use crate::{CoreHandle, FRAME_HEIGHT, FRAME_WIDTH};
use bevy::input::keyboard::{Key, KeyboardInput, NativeKeyCode};
use bevy::input::mouse::MouseButtonInput;
use bevy::input::ButtonState;
use bevy::prelude::*;
use bevy::window::{CursorMoved, PrimaryWindow};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// One action of the script.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Wait(u64),
    Click { x: f32, y: f32 },
    Key(KeyCode),
    Type(String),
    Shot(String),
}

/// An action with the number of its line in the script (for the messages).
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub line: usize,
    pub action: Action,
}

/// What the run needs besides the script.
#[derive(Debug, Default)]
pub struct Options {
    /// Folder of the frames (`shot`, `--every`).
    pub record: Option<PathBuf>,
    /// Interval in milliseconds of the frames written during `wait`.
    pub every_ms: Option<u64>,
    /// Stands for `$CONTA` in `type`.
    pub account: String,
    /// Stands for `$SENHA` in `type`.
    pub password: String,
}

/// Reads a whole script. The error names the first line that is not valid.
pub fn parse(script: &str) -> Result<Vec<Step>, String> {
    let mut steps = Vec::new();
    for (index, raw) in script.lines().enumerate() {
        let line = index + 1;
        let text = raw.trim();
        if text.is_empty() || text.starts_with('#') {
            continue;
        }
        let action = parse_line(text).map_err(|e| format!("linha {line}: {e}"))?;
        steps.push(Step { line, action });
    }
    Ok(steps)
}

fn parse_line(text: &str) -> Result<Action, String> {
    let (verb, rest) = match text.split_once(char::is_whitespace) {
        Some((verb, rest)) => (verb, rest.trim()),
        None => (text, ""),
    };
    match verb {
        "wait" => rest
            .parse::<u64>()
            .map(Action::Wait)
            .map_err(|_| format!("espera inválida (use milissegundos): '{rest}'")),
        "click" => {
            let mut parts = rest.split_whitespace();
            let x = frame_coordinate(parts.next(), "X", FRAME_WIDTH)?;
            let y = frame_coordinate(parts.next(), "Y", FRAME_HEIGHT)?;
            if parts.next().is_some() {
                return Err("click leva só X e Y".into());
            }
            Ok(Action::Click { x, y })
        }
        "key" => match rest {
            "Enter" => Ok(Action::Key(KeyCode::Enter)),
            "Tab" => Ok(Action::Key(KeyCode::Tab)),
            "Backspace" => Ok(Action::Key(KeyCode::Backspace)),
            "Space" => Ok(Action::Key(KeyCode::Space)),
            _ => Err(format!("tecla desconhecida: '{rest}' (use Enter, Tab, Backspace ou Space)")),
        },
        "type" if rest.is_empty() => Err("type sem texto".into()),
        "type" => Ok(Action::Type(rest.to_owned())),
        "shot" if rest.is_empty() => Err("shot sem nome".into()),
        "shot" if !rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') => {
            Err(format!("nome de quadro inválido: '{rest}' (use letras, números, - e _)"))
        }
        "shot" => Ok(Action::Shot(rest.to_owned())),
        _ => Err(format!("ação desconhecida: '{verb}'")),
    }
}

fn frame_coordinate(part: Option<&str>, name: &str, size: u32) -> Result<f32, String> {
    let text = part.ok_or_else(|| format!("falta {name}"))?;
    let value: f32 = text.parse().map_err(|_| format!("coordenada {name} inválida: '{text}'"))?;
    if (0.0..size as f32).contains(&value) {
        Ok(value)
    } else {
        Err(format!("{name} = {text} está fora do quadro (0 a {})", size - 1))
    }
}

/// Runs the steps on the app built by [`build_app`] (headless). Returns how many frames were written.
/// `out` gets one line per action (never the typed text).
pub fn run(app: &mut App, steps: &[Step], options: &Options, out: &mut dyn FnMut(String)) -> Result<usize, String> {
    if options.every_ms.is_some() && options.record.is_none() {
        return Err("--every pede --record PASTA".into());
    }
    if let Some(dir) = &options.record {
        std::fs::create_dir_all(dir).map_err(|e| format!("pasta dos quadros: {e}"))?;
    }
    let window = app
        .world_mut()
        .spawn((
            Window { resolution: (FRAME_WIDTH as f32, FRAME_HEIGHT as f32).into(), ..default() },
            PrimaryWindow,
        ))
        .id();
    let mut frames = Frames::new(options);
    for step in steps {
        let line = step.line;
        match &step.action {
            Action::Wait(ms) => {
                wait(app, *ms, &mut frames)?;
                out(format!("linha {line}: espera {ms} ms"));
            }
            Action::Click { x, y } => {
                let world = app.world_mut();
                world.send_event(CursorMoved { window, position: Vec2::new(*x, *y), delta: None });
                world.send_event(MouseButtonInput { button: MouseButton::Left, state: ButtonState::Pressed, window });
                app.update();
                out(format!("linha {line}: clique em {x} {y}"));
            }
            Action::Key(code) => {
                let logical = match *code {
                    KeyCode::Enter => Key::Enter,
                    KeyCode::Tab => Key::Tab,
                    KeyCode::Backspace => Key::Backspace,
                    _ => Key::Character(" ".into()),
                };
                send_key(app, window, *code, logical);
                app.update();
                out(format!("linha {line}: tecla {code:?}"));
            }
            Action::Type(text) => {
                let typed = expand(text, options)?;
                for c in typed.chars() {
                    send_key(app, window, KeyCode::Unidentified(NativeKeyCode::Unidentified), Key::Character(c.to_string().into()));
                }
                app.update();
                out(format!("linha {line}: digitados {} caracteres", typed.chars().count()));
            }
            Action::Shot(name) => {
                let file = frames.save(app, name)?;
                out(format!("linha {line}: quadro {}", file.display()));
            }
        }
    }
    Ok(frames.count)
}

/// Runs the game for `ms` milliseconds, writing a frame every `--every` interval if there is one.
fn wait(app: &mut App, ms: u64, frames: &mut Frames) -> Result<(), String> {
    let start = Instant::now();
    let end = start + Duration::from_millis(ms);
    let mut next = frames.every.map(|every| start + every);
    loop {
        app.update();
        let now = Instant::now();
        if let (Some(at), Some(every)) = (next, frames.every) {
            if now >= at {
                frames.save(app, &format!("tempo-{}", now.duration_since(start).as_millis()))?;
                next = Some(at + every);
            }
        }
        if now >= end {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(16));
    }
}

fn send_key(app: &mut App, window: Entity, code: KeyCode, logical_key: Key) {
    app.world_mut().send_event(KeyboardInput { key_code: code, logical_key, state: ButtonState::Pressed, repeat: false, window });
}

/// Replaces `$CONTA` and `$SENHA`. A placeholder with no value given on the command line is an error.
fn expand(text: &str, options: &Options) -> Result<String, String> {
    let mut out = text.to_owned();
    for (placeholder, value, flag) in [("$CONTA", &options.account, "--account"), ("$SENHA", &options.password, "--password")] {
        if out.contains(placeholder) {
            if value.is_empty() {
                return Err(format!("{placeholder} pede {flag} na linha de comando"));
            }
            out = out.replace(placeholder, value);
        }
    }
    Ok(out)
}

/// Writes the frames of a run, numbered in order.
struct Frames {
    dir: Option<PathBuf>,
    every: Option<Duration>,
    count: usize,
}

impl Frames {
    fn new(options: &Options) -> Self {
        Frames {
            dir: options.record.clone(),
            every: options.every_ms.map(Duration::from_millis),
            count: 0,
        }
    }

    /// Writes the core's current frame as `NN-label.png` and returns the path.
    fn save(&mut self, app: &mut App, label: &str) -> Result<PathBuf, String> {
        let dir = self.dir.clone().ok_or("shot pede --record PASTA na linha de comando")?;
        let image = app.world_mut().non_send_resource_mut::<CoreHandle>().0.frame().clone();
        self.count += 1;
        let file = dir.join(format!("{:02}-{label}.png", self.count));
        std::fs::write(&file, retro_data::png::write(&image)).map_err(|e| format!("quadro {}: {e}", file.display()))?;
        Ok(file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{build_app, Core};
    use retro_game::ui::Event;
    use std::cell::RefCell;
    use std::rc::Rc;

    /// A core that only records the events it gets.
    struct Recording {
        frame: retro_data::png::Image,
        events: Rc<RefCell<Vec<Event>>>,
    }

    impl Core for Recording {
        fn step(&mut self, _now_ms: u64) {}
        fn event(&mut self, event: Event) {
            self.events.borrow_mut().push(event);
        }
        fn frame(&mut self) -> &retro_data::png::Image {
            &self.frame
        }
    }

    fn app_with_events() -> (App, Rc<RefCell<Vec<Event>>>) {
        let events = Rc::new(RefCell::new(Vec::new()));
        let core = Recording { frame: retro_data::png::Image::new(FRAME_WIDTH, FRAME_HEIGHT), events: events.clone() };
        (build_app(true, Box::new(core)), events)
    }

    fn run_text(app: &mut App, text: &str, options: &Options) -> Result<Vec<String>, String> {
        let steps = parse(text)?;
        let mut lines = Vec::new();
        run(app, &steps, options, &mut |l| lines.push(l))?;
        Ok(lines)
    }

    fn temp_folder(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("bevy-shell-play-{}-{name}", std::process::id()))
    }

    #[test]
    fn parses_every_kind_of_action_and_skips_blank_and_comment_lines() {
        let text = "# passeio\n\nwait 500\nclick 371 278\nkey Enter\nkey Space\ntype ab c\ntype $CONTA\nshot entrada-1\n";
        let steps = parse(text).unwrap();
        let actions: Vec<Action> = steps.iter().map(|s| s.action.clone()).collect();
        assert_eq!(
            actions,
            vec![
                Action::Wait(500),
                Action::Click { x: 371.0, y: 278.0 },
                Action::Key(KeyCode::Enter),
                Action::Key(KeyCode::Space),
                Action::Type("ab c".into()),
                Action::Type("$CONTA".into()),
                Action::Shot("entrada-1".into()),
            ]
        );
        assert_eq!(steps[0].line, 3, "the line number counts the comments and blank lines");
    }

    #[test]
    fn invalid_lines_name_their_line() {
        let cases = [
            ("wait x", "linha 1: espera inválida"),
            ("click 10", "linha 1: falta Y"),
            ("click 10 20 30", "linha 1: click leva só X e Y"),
            ("click 742 10", "linha 1: X = 742 está fora do quadro"),
            ("click 10 -1", "linha 1: Y = -1 está fora do quadro"),
            ("key A", "linha 1: tecla desconhecida"),
            ("type", "linha 1: type sem texto"),
            ("shot", "linha 1: shot sem nome"),
            ("shot ../x", "linha 1: nome de quadro inválido"),
            ("jump 1", "linha 1: ação desconhecida: 'jump'"),
        ];
        for (text, message) in cases {
            let err = parse(text).unwrap_err();
            assert!(err.starts_with(message), "{text}: {err}");
        }
        let err = parse("wait 1\n\nbogus").unwrap_err();
        assert!(err.starts_with("linha 3:"), "{err}");
    }

    #[test]
    fn a_click_reaches_the_core_at_its_frame_point() {
        let (mut app, events) = app_with_events();
        run_text(&mut app, "click 371 278", &Options::default()).unwrap();
        assert_eq!(
            *events.borrow(),
            vec![Event::Pointer { x: 371.0, y: 278.0 }, Event::Click { x: 371.0, y: 278.0 }]
        );
    }

    #[test]
    fn keys_and_typed_text_reach_the_core() {
        let (mut app, events) = app_with_events();
        let options = Options { account: "conta-x".into(), password: "senha-y".into(), ..Options::default() };
        run_text(&mut app, "key Enter\nkey Tab\nkey Backspace\nkey Space\ntype a$CONTA", &options).unwrap();
        assert_eq!(
            *events.borrow(),
            vec![
                Event::Confirm,
                Event::NextField,
                Event::Backspace,
                Event::Text(' '),
                Event::Text('a'),
                Event::Text('c'),
                Event::Text('o'),
                Event::Text('n'),
                Event::Text('t'),
                Event::Text('a'),
                Event::Text('-'),
                Event::Text('x'),
            ]
        );
    }

    #[test]
    fn a_placeholder_without_its_flag_is_an_error() {
        let (mut app, events) = app_with_events();
        let err = run_text(&mut app, "type $SENHA", &Options::default()).unwrap_err();
        assert!(err.contains("--password"), "{err}");
        assert!(events.borrow().is_empty());
    }

    #[test]
    fn wait_runs_the_game_for_about_the_time_asked() {
        let (mut app, _events) = app_with_events();
        let start = Instant::now();
        run_text(&mut app, "wait 120", &Options::default()).unwrap();
        assert!(start.elapsed() >= Duration::from_millis(120));
    }

    #[test]
    fn shot_writes_a_numbered_png_and_every_writes_timed_frames() {
        let (mut app, _events) = app_with_events();
        let folder = temp_folder("shots");
        let options = Options { record: Some(folder.clone()), every_ms: Some(20), ..Options::default() };
        let lines = run_text(&mut app, "shot inicio\nwait 100", &options).unwrap();
        assert!(lines[0].starts_with("linha 1: quadro "), "{lines:?}");
        let names: Vec<String> = std::fs::read_dir(&folder)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert!(names.contains(&"01-inicio.png".to_string()), "{names:?}");
        assert!(names.iter().any(|n| n.starts_with("02-tempo-")), "{names:?}");
        let png = std::fs::read(folder.join("01-inicio.png")).unwrap();
        assert_eq!(&png[1..4], b"PNG");
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn shot_without_a_folder_is_an_error() {
        let (mut app, _events) = app_with_events();
        let err = run_text(&mut app, "shot x", &Options::default()).unwrap_err();
        assert!(err.contains("--record"), "{err}");
        let err = run_text(&mut app, "wait 1", &Options { every_ms: Some(10), ..Options::default() }).unwrap_err();
        assert!(err.contains("--every pede --record"), "{err}");
    }
}
