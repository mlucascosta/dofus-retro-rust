//! Bevy shell over the windowless core. It keeps the core alive as a non-send resource: each tick it gives the core the
//! clock, copies the core's frame into the one image that is already on screen, and sends the player's mouse and
//! keyboard back to the core. It adds no game logic; the core is the one the light shell (`client`) runs.
//!
//! Still missing: sound, the map opened locally (the shell opens the login screen), and the per-page atlas. See
//! `ESPECIFICACOES/33-casca-bevy.md`.

use bevy::asset::{AssetApp, AssetPlugin};
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::mouse::MouseButtonInput;
use bevy::input::{ButtonState, InputPlugin};
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::window::{CursorMoved, PrimaryWindow};
use retro_data::png::Image as Frame;
use retro_game::resources::Resources;
use retro_game::shot::{frames, ShotOptions};
use retro_game::ui::Event;
use std::path::Path;

pub mod play;

/// Width and height of the original client screen, in pixels (the core's frame size).
pub const FRAME_WIDTH: u32 = retro_game::ui::WIDTH;
pub const FRAME_HEIGHT: u32 = retro_game::ui::HEIGHT;

/// What the shell needs from the core: the clock, the player's input, and the frame to show.
pub trait Core {
    fn step(&mut self, now_ms: u64);
    fn event(&mut self, event: Event);
    fn frame(&mut self) -> &Frame;
}

impl Core for client::app::App {
    fn step(&mut self, now_ms: u64) {
        client::app::App::step(self, now_ms);
    }
    fn event(&mut self, event: Event) {
        client::app::App::event(self, event);
    }
    fn frame(&mut self) -> &Frame {
        client::app::App::frame(self)
    }
}

/// Marker of the entity that shows the core's frame.
#[derive(Component)]
pub struct FrameSprite;

/// The core, kept on the main thread (the light client's app is not `Send`).
pub struct CoreHandle(pub Box<dyn Core>);

/// The one image that shows the frame; it is updated in place, never replaced.
#[derive(Resource)]
pub struct FrameImage(pub Handle<Image>);

/// Converts the core's frame (8-bit RGBA, top to bottom) into a Bevy image.
pub fn frame_to_image(frame: &Frame) -> Image {
    Image::new(
        Extent3d { width: frame.width, height: frame.height, depth_or_array_layers: 1 },
        TextureDimension::D2,
        frame.rgba.clone(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// Copies a new frame into an image that already exists, reusing its buffer.
pub fn copy_frame(source: &Frame, image: &mut Image) {
    let size = Extent3d { width: source.width, height: source.height, depth_or_array_layers: 1 };
    if image.texture_descriptor.size != size {
        image.resize(size);
    }
    image.data.clear();
    image.data.extend_from_slice(&source.rgba);
}

/// Where a point of the window lands in the frame, when the frame fits the window with its aspect ratio (scaled to
/// the largest size that fits, centred, with bars on the sides or top and bottom). `None` on a bar or outside.
/// All the sizes and the point are in the same unit (logical pixels of the window).
pub fn window_to_frame(cursor: (f32, f32), window: (f32, f32), frame: (f32, f32)) -> Option<(f32, f32)> {
    let (window_w, window_h) = window;
    let (frame_w, frame_h) = frame;
    if window_w <= 0.0 || window_h <= 0.0 || frame_w <= 0.0 || frame_h <= 0.0 {
        return None;
    }
    let scale = (window_w / frame_w).min(window_h / frame_h);
    let margin_x = (window_w - frame_w * scale) / 2.0;
    let margin_y = (window_h - frame_h * scale) / 2.0;
    let x = (cursor.0 - margin_x) / scale;
    let y = (cursor.1 - margin_y) / scale;
    (x >= 0.0 && x < frame_w && y >= 0.0 && y < frame_h).then_some((x, y))
}

/// Keys the core reads as commands. Other keys send the characters they type (see [`forward_input`]).
pub fn key_event(code: KeyCode) -> Option<Event> {
    match code {
        KeyCode::Enter | KeyCode::NumpadEnter => Some(Event::Confirm),
        KeyCode::Backspace => Some(Event::Backspace),
        KeyCode::Tab => Some(Event::NextField),
        KeyCode::Space => Some(Event::Text(' ')),
        _ => None,
    }
}

/// Draws a pack map with the core (no server, no window), as `--shot` does, and returns its `mapa-<id>.png` frame.
pub fn frame_from_pack(pack: &Path, map: u32) -> Result<Frame, String> {
    let mut resources = Resources::open(pack, "pt").map_err(|e| format!("data pack: {e}"))?;
    let options = ShotOptions { map, cell: None, sprite: None, fight: false, now_ms: 0 };
    let name = format!("mapa-{map}.png");
    frames(&mut resources, &options)?
        .into_iter()
        .find(|(file, _)| *file == name)
        .map(|(_, image)| image)
        .ok_or_else(|| format!("the core did not draw {name}"))
}

/// Sends the window's mouse and keyboard to the core: the pointer (moves), the left button (press) and the keys.
pub fn forward_input(
    mut core: NonSendMut<CoreHandle>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut last_cursor: Local<Option<Vec2>>,
    mut moved: EventReader<CursorMoved>,
    mut buttons: EventReader<MouseButtonInput>,
    mut keys: EventReader<KeyboardInput>,
) {
    let frame = (FRAME_WIDTH as f32, FRAME_HEIGHT as f32);
    let to_frame = |p: Vec2| {
        let window = windows.get_single().ok()?;
        window_to_frame((p.x, p.y), (window.width(), window.height()), frame)
    };
    for ev in moved.read() {
        *last_cursor = Some(ev.position);
        if let Some((x, y)) = to_frame(ev.position) {
            core.0.event(Event::Pointer { x, y });
        }
    }
    for ev in buttons.read() {
        if ev.button != MouseButton::Left || ev.state != ButtonState::Pressed {
            continue;
        }
        if let Some((x, y)) = last_cursor.and_then(to_frame) {
            core.0.event(Event::Click { x, y });
        }
    }
    for ev in keys.read() {
        if ev.state != ButtonState::Pressed {
            continue;
        }
        if let Some(e) = key_event(ev.key_code) {
            core.0.event(e);
        } else if let Key::Character(text) = &ev.logical_key {
            for c in text.chars().filter(|c| !c.is_control()) {
                core.0.event(Event::Text(c));
            }
        }
    }
}

/// Gives the core the clock, then copies its frame into the image on screen.
pub fn step_and_draw(
    time: Res<Time>,
    mut core: NonSendMut<CoreHandle>,
    target: Res<FrameImage>,
    mut images: ResMut<Assets<Image>>,
) {
    let core = &mut core.0;
    core.step(time.elapsed().as_millis() as u64);
    let source = core.frame();
    if let Some(image) = images.get_mut(&target.0) {
        copy_frame(source, image);
    }
}

/// Builds the app around a core. `headless` gives a test app: no window, no renderer, only the stores the systems need.
/// Otherwise it opens the window, a 2D camera that fits the frame to the window, and the same sprite.
pub fn build_app(headless: bool, mut core: Box<dyn Core>) -> App {
    let first = core.frame().clone();
    let mut app = App::new();
    if headless {
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), InputPlugin));
        app.init_asset::<Image>();
        app.add_event::<CursorMoved>();
    } else {
        app.add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Dofus Retro (Bevy shell)".into(),
                resolution: (FRAME_WIDTH as f32, FRAME_HEIGHT as f32).into(),
                ..default()
            }),
            ..default()
        }));
        app.world_mut().spawn((
            Camera2d,
            Projection::from(OrthographicProjection {
                scaling_mode: bevy::render::camera::ScalingMode::AutoMin {
                    min_width: FRAME_WIDTH as f32,
                    min_height: FRAME_HEIGHT as f32,
                },
                ..OrthographicProjection::default_2d()
            }),
        ));
    }
    let handle = app.world_mut().resource_mut::<Assets<Image>>().add(frame_to_image(&first));
    app.insert_resource(FrameImage(handle.clone()));
    app.insert_non_send_resource(CoreHandle(core));
    app.world_mut().spawn((FrameSprite, Sprite::from_image(handle)));
    app.add_systems(Update, (forward_input, step_and_draw).chain());
    app
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    /// A core that counts what it gets and changes one byte of its frame on every tick.
    struct FakeCore {
        frame: Frame,
        steps: Rc<Cell<u32>>,
        events: Rc<RefCell<Vec<Event>>>,
    }

    impl Core for FakeCore {
        fn step(&mut self, _now_ms: u64) {
            self.steps.set(self.steps.get() + 1);
            self.frame.rgba[0] = self.frame.rgba[0].wrapping_add(1);
        }
        fn event(&mut self, event: Event) {
            self.events.borrow_mut().push(event);
        }
        fn frame(&mut self) -> &Frame {
            &self.frame
        }
    }

    fn fake(steps: &Rc<Cell<u32>>, events: &Rc<RefCell<Vec<Event>>>) -> Box<FakeCore> {
        Box::new(FakeCore {
            frame: Frame::new(FRAME_WIDTH, FRAME_HEIGHT),
            steps: steps.clone(),
            events: events.clone(),
        })
    }

    fn frame_handle(app: &App) -> Handle<Image> {
        app.world().resource::<FrameImage>().0.clone()
    }

    #[test]
    fn headless_app_shows_the_frame_at_its_size() {
        let (steps, events) = (Rc::default(), Rc::default());
        let mut app = build_app(true, fake(&steps, &events));
        for _ in 0..3 {
            app.update();
        }
        let world = app.world_mut();
        let mut query = world.query_filtered::<&Sprite, With<FrameSprite>>();
        let handles: Vec<Handle<Image>> = query.iter(world).map(|sprite| sprite.image.clone()).collect();
        assert_eq!(handles.len(), 1, "exactly one frame entity");
        let images = world.resource::<Assets<Image>>();
        let image = images.get(&handles[0]).expect("the frame image is in the asset store");
        assert_eq!(image.size(), UVec2::new(FRAME_WIDTH, FRAME_HEIGHT));
    }

    #[test]
    fn each_tick_updates_the_same_image_in_place() {
        let (steps, events) = (Rc::default(), Rc::default());
        let mut app = build_app(true, fake(&steps, &events));
        let handle = frame_handle(&app);
        app.update();
        assert_eq!(app.world().resource::<Assets<Image>>().get(&handle).unwrap().data[0], 1);
        app.update();
        let images = app.world().resource::<Assets<Image>>();
        assert_eq!(images.get(&handle).unwrap().data[0], 2, "the second tick shows the second frame");
        assert_eq!(images.len(), 1, "no image is created per tick");
        assert_eq!(steps.get(), 2);
    }

    #[test]
    fn window_to_frame_maps_the_centre_and_the_corners() {
        let frame = (742.0, 556.0);
        assert_eq!(window_to_frame((371.0, 278.0), (742.0, 556.0), frame), Some((371.0, 278.0)));
        assert_eq!(window_to_frame((0.0, 0.0), (742.0, 556.0), frame), Some((0.0, 0.0)));
        assert_eq!(window_to_frame((741.9, 555.9), (742.0, 556.0), frame), Some((741.9, 555.9)));
        assert_eq!(window_to_frame((742.0, 556.0), (742.0, 556.0), frame), None, "the far edge is outside");
        assert_eq!(window_to_frame((-1.0, 10.0), (742.0, 556.0), frame), None);
    }

    #[test]
    fn window_to_frame_has_bars_when_the_window_is_wider() {
        let frame = (742.0, 556.0);
        // 1000 x 556: the frame keeps its size and is centred, with 129 pixels of bar on each side
        assert_eq!(window_to_frame((100.0, 100.0), (1000.0, 556.0), frame), None, "left bar");
        assert_eq!(window_to_frame((900.0, 300.0), (1000.0, 556.0), frame), None, "right bar");
        assert_eq!(window_to_frame((129.0, 0.0), (1000.0, 556.0), frame), Some((0.0, 0.0)));
    }

    #[test]
    fn window_to_frame_scales_with_a_bigger_window() {
        let frame = (742.0, 556.0);
        // twice the size: the scale is 2 and the frame centre is still the window centre
        assert_eq!(window_to_frame((742.0, 556.0), (1484.0, 1112.0), frame), Some((371.0, 278.0)));
        assert_eq!(window_to_frame((100.0, 100.0), (1484.0, 1112.0), frame), Some((50.0, 50.0)));
        assert_eq!(window_to_frame((10.0, 10.0), (0.0, 0.0), frame), None, "a window with no area");
    }

    #[test]
    fn input_reaches_the_core_as_frame_points_and_keys() {
        let (steps, events) = (Rc::default(), Rc::default());
        let mut app = build_app(true, fake(&steps, &events));
        let window = app
            .world_mut()
            .spawn((
                Window { resolution: (FRAME_WIDTH as f32, FRAME_HEIGHT as f32).into(), ..default() },
                PrimaryWindow,
            ))
            .id();
        let world = app.world_mut();
        world.send_event(CursorMoved { window, position: Vec2::new(371.0, 278.0), delta: None });
        world.send_event(MouseButtonInput { button: MouseButton::Left, state: ButtonState::Pressed, window });
        world.send_event(KeyboardInput {
            key_code: KeyCode::Enter,
            logical_key: Key::Enter,
            state: ButtonState::Pressed,
            repeat: false,
            window,
        });
        world.send_event(KeyboardInput {
            key_code: KeyCode::KeyA,
            logical_key: Key::Character("a".into()),
            state: ButtonState::Pressed,
            repeat: false,
            window,
        });
        app.update();
        assert_eq!(
            *events.borrow(),
            vec![
                Event::Pointer { x: 371.0, y: 278.0 },
                Event::Click { x: 371.0, y: 278.0 },
                Event::Confirm,
                Event::Text('a'),
            ]
        );
    }

    #[test]
    fn a_click_on_a_bar_is_not_sent() {
        let (steps, events) = (Rc::default(), Rc::default());
        let mut app = build_app(true, fake(&steps, &events));
        let window = app
            .world_mut()
            .spawn((Window { resolution: (1000.0_f32, 556.0_f32).into(), ..default() }, PrimaryWindow))
            .id();
        let world = app.world_mut();
        world.send_event(CursorMoved { window, position: Vec2::new(20.0, 20.0), delta: None });
        world.send_event(MouseButtonInput { button: MouseButton::Left, state: ButtonState::Pressed, window });
        app.update();
        assert!(events.borrow().is_empty(), "the bar is outside the frame");
    }

    #[test]
    fn key_mapping_covers_the_command_keys() {
        assert_eq!(key_event(KeyCode::Enter), Some(Event::Confirm));
        assert_eq!(key_event(KeyCode::NumpadEnter), Some(Event::Confirm));
        assert_eq!(key_event(KeyCode::Backspace), Some(Event::Backspace));
        assert_eq!(key_event(KeyCode::Tab), Some(Event::NextField));
        assert_eq!(key_event(KeyCode::Space), Some(Event::Text(' ')));
        assert_eq!(key_event(KeyCode::KeyA), None, "letters come from the typed text");
    }
}
