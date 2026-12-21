//! Light window (`window` feature): winit + softbuffer. Shows the software compositor frame scaled to the window size
//! (keeping the aspect ratio) and forwards mouse and keyboard to the application. No graphics card involved.

use crate::app::App;
use retro_game::shortcut_keys::KeyPress;
use retro_game::ui::{Event, HEIGHT, WIDTH};
use std::num::NonZeroU32;
use std::rc::Rc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;
use winit::window::{Window, WindowId};

/// What drives the window without hands (`--script`, `--enter`, `--record`): the same loop the windowless run has.
#[derive(Default)]
pub struct Drive {
    pub script: Option<crate::script::Script>,
    pub enter: bool,
    pub recorder: Option<crate::record::Recorder>,
    pub confirmed: Option<(retro_game::ui::Screen, u64)>,
    pub outcome: Option<crate::script::Outcome>,
    /// Milliseconds between frames (`--fps`): 0 means the default, about 60 frames a second.
    pub frame_ms: u64,
}

struct Shell {
    drive: Drive,
    app: App,
    start: Instant,
    window: Option<Rc<Window>>,
    surface: Option<softbuffer::Surface<Rc<Window>, Rc<Window>>>,
    mouse: PhysicalPosition<f64>,
    mods: ModifiersState,
    error: Option<String>,
    exit_code: Option<u8>,
    /// When the last frame was asked for (milliseconds since the start).
    last_frame_ms: Option<u64>,
}

/// The press of a key as the shortcuts of the screens read it: the key without its modifiers, and the modifiers held.
fn shortcut_of(event: &winit::event::KeyEvent, mods: ModifiersState) -> Option<KeyPress> {
    let key = match event.key_without_modifiers() {
        Key::Named(NamedKey::Escape) => KeyPress::plain(retro_game::shortcut_keys::code::ESCAPE),
        Key::Named(named) => {
            let n = (1..=12).find(|n| named_function(*n) == Some(named))?;
            KeyPress::function(n)?
        }
        Key::Character(text) => KeyPress::from_char(text.chars().next()?)?,
        _ => return None,
    };
    Some(key.with(mods.control_key() || mods.super_key(), mods.shift_key(), mods.alt_key()))
}

/// The named key of the function key `n`.
fn named_function(n: u32) -> Option<NamedKey> {
    Some(match n {
        1 => NamedKey::F1,
        2 => NamedKey::F2,
        3 => NamedKey::F3,
        4 => NamedKey::F4,
        5 => NamedKey::F5,
        6 => NamedKey::F6,
        7 => NamedKey::F7,
        8 => NamedKey::F8,
        9 => NamedKey::F9,
        10 => NamedKey::F10,
        11 => NamedKey::F11,
        12 => NamedKey::F12,
        _ => return None,
    })
}

/// Where the frame lands in the window: scale and margin (keep the aspect ratio).
fn attachment(l: u32, a: u32) -> (f64, f64, f64) {
    let e = (f64::from(l) / f64::from(WIDTH)).min(f64::from(a) / f64::from(HEIGHT)).max(0.01);
    let dx = (f64::from(l) - f64::from(WIDTH) * e) / 2.0;
    let dy = (f64::from(a) - f64::from(HEIGHT) * e) / 2.0;
    (e, dx, dy)
}

impl Shell {
    /// One step of the hands-free drive: confirms the entry screens, records a frame, advances the script.
    fn drive(&mut self, now: u64) {
        let d = &mut self.drive;
        let again = d.confirmed.is_none_or(|(s, at)| s != self.app.ui.screen || now >= at + 3000);
        if d.enter && again && crate::record::enters(self.app.ui.screen) {
            d.confirmed = Some((self.app.ui.screen, now));
            self.app.event(Event::Confirm);
        }
        if let Some(r) = &mut d.recorder {
            if let Err(e) = r.tick(&mut self.app, now) {
                eprintln!("{e}");
            }
        }
        if let Some(s) = &mut d.script {
            if self.app.ui.screen == retro_game::ui::Screen::Game
                && d.outcome.as_ref().is_none_or(|o| *o == crate::script::Outcome::Running)
            {
                let outcome = s.tick(&mut self.app, now);
                if outcome != crate::script::Outcome::Running {
                    for line in &s.log {
                        println!("{line}");
                    }
                    println!("{}", retro_game::texts::script_outcome(&format!("{outcome:?}")));
                }
                self.exit_code = crate::record::exit_code(&outcome);
                d.outcome = Some(outcome);
            }
        }
    }

    fn redraw(&mut self) -> Result<(), String> {
        let (Some(window), Some(sup)) = (&self.window, &mut self.surface) else { return Ok(()) };
        let size = window.inner_size();
        let (Some(l), Some(a)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else { return Ok(()) };
        sup.resize(l, a).map_err(|e| e.to_string())?;
        let img = self.app.frame();
        let (e, dx, dy) = attachment(size.width, size.height);
        let mut buf = sup.buffer_mut().map_err(|e| e.to_string())?;
        for y in 0..size.height {
            let sy = ((f64::from(y) - dy) / e).floor();
            for x in 0..size.width {
                let sx = ((f64::from(x) - dx) / e).floor();
                let color = if sx >= 0.0 && sy >= 0.0 { img.point(sx as u32, sy as u32) } else { None };
                buf[(y * size.width + x) as usize] = match color {
                    Some([r, g, b, _]) => (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b),
                    None => 0,
                };
            }
        }
        buf.present().map_err(|e| e.to_string())
    }

    fn frame_point(&self) -> Option<(f32, f32)> {
        let size = self.window.as_ref()?.inner_size();
        let (e, dx, dy) = attachment(size.width, size.height);
        Some((((self.mouse.x - dx) / e) as f32, ((self.mouse.y - dy) / e) as f32))
    }
}

impl ApplicationHandler for Shell {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let stats = Window::default_attributes()
            .with_title(retro_game::texts::WINDOW_TITLE)
            .with_inner_size(LogicalSize::new(f64::from(WIDTH), f64::from(HEIGHT)));
        let window = match el.create_window(stats) {
            Ok(j) => Rc::new(j),
            Err(e) => {
                self.error = Some(e.to_string());
                el.exit();
                return;
            }
        };
        let sup = softbuffer::Context::new(window.clone()).and_then(|c| softbuffer::Surface::new(&c, window.clone()));
        match sup {
            Ok(s) => self.surface = Some(s),
            Err(e) => {
                self.error = Some(e.to_string());
                el.exit();
                return;
            }
        }
        self.window = Some(window);
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, ev: WindowEvent) {
        match ev {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::RedrawRequested => {
                if let Err(e) = self.redraw() {
                    self.error = Some(e);
                    el.exit();
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.mouse = position;
                if let Some((x, y)) = self.frame_point() {
                    self.app.event(Event::Pointer { x, y });
                }
            }
            WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } => {
                if let Some((x, y)) = self.frame_point() {
                    self.app.event(Event::Click { x, y });
                }
            }
            WindowEvent::ModifiersChanged(m) => self.mods = m.state(),
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                if let Some(key) = shortcut_of(&event, self.mods) {
                    if self.app.key(key) {
                        return;
                    }
                }
                let e = match &event.logical_key {
                    Key::Named(NamedKey::Enter) => Some(Event::Confirm),
                    Key::Named(NamedKey::Backspace) => Some(Event::Backspace),
                    Key::Named(NamedKey::Tab) => Some(Event::NextField),
                    Key::Named(NamedKey::Space) => Some(Event::Text(' ')),
                    _ => None,
                };
                match e {
                    Some(e) => self.app.event(e),
                    None => {
                        if let Some(t) = &event.text {
                            for c in t.chars().filter(|c| !c.is_control()) {
                                self.app.event(Event::Text(c));
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let now = self.start.elapsed().as_millis() as u64;
        self.app.step(now);
        self.drive(now);
        if self.exit_code.is_some() || self.app.quit {
            el.exit();
            return;
        }
        // one frame per period at most: the loop also wakes for input and network, which must not draw more often
        let period = if self.drive.frame_ms == 0 { 16 } else { self.drive.frame_ms };
        if self.last_frame_ms.is_none_or(|t| now >= t + period) {
            self.last_frame_ms = Some(now);
            if let Some(j) = &self.window {
                j.request_redraw();
            }
        }
        el.set_control_flow(ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(period)));
    }
}

/// Opens the window and runs until it is closed or the script ends; returns the exit code (0 unless the script failed).
pub fn run(app: App, drive: Drive) -> Result<u8, String> {
    let el = EventLoop::new().map_err(|e| e.to_string())?;
    let mut shell = Shell {
        drive,
        app,
        start: Instant::now(),
        window: None,
        surface: None,
        mouse: PhysicalPosition::new(0.0, 0.0),
        mods: ModifiersState::default(),
        error: None,
        exit_code: None,
        last_frame_ms: None,
    };
    el.run_app(&mut shell).map_err(|e| e.to_string())?;
    match shell.error {
        Some(e) => Err(e),
        None => Ok(shell.exit_code.unwrap_or(0)),
    }
}
