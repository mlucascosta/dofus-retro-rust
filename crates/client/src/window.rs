//! Light window (`window` feature): winit + softbuffer. Shows the software compositor frame scaled to the window size
//! (keeping the aspect ratio) and forwards mouse and keyboard to the application. No graphics card involved.

use crate::app::App;
use retro_game::ui::{Event, HEIGHT, WIDTH};
use std::num::NonZeroU32;
use std::rc::Rc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

struct Shell {
    app: App,
    start: Instant,
    window: Option<Rc<Window>>,
    surface: Option<softbuffer::Surface<Rc<Window>, Rc<Window>>>,
    mouse: PhysicalPosition<f64>,
    error: Option<String>,
}

/// Where the frame lands in the window: scale and margin (to keep the aspect ratio).
fn attachment(l: u32, a: u32) -> (f64, f64, f64) {
    let e = (f64::from(l) / f64::from(WIDTH)).min(f64::from(a) / f64::from(HEIGHT)).max(0.01);
    let dx = (f64::from(l) - f64::from(WIDTH) * e) / 2.0;
    let dy = (f64::from(a) - f64::from(HEIGHT) * e) / 2.0;
    (e, dx, dy)
}

impl Shell {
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
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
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
        self.app.step(self.start.elapsed().as_millis() as u64);
        if let Some(j) = &self.window {
            j.request_redraw();
        }
        el.set_control_flow(ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(16)));
    }
}

/// Opens the window and runs until it is closed.
pub fn run(app: App) -> Result<(), String> {
    let el = EventLoop::new().map_err(|e| e.to_string())?;
    let mut shell = Shell {
        app,
        start: Instant::now(),
        window: None,
        surface: None,
        mouse: PhysicalPosition::new(0.0, 0.0),
        error: None,
    };
    el.run_app(&mut shell).map_err(|e| e.to_string())?;
    match shell.error {
        Some(e) => Err(e),
        None => Ok(()),
    }
}
