//! 2D translation of the logical scene (C23): sheets, pages, crops and screen pixels. Used by the 2D shells (the
//! software compositor and the light window); a 3D shell would replace this module and keep [`crate::logical`].
//! Rules in `ESPECIFICACOES/13-cena-e-desenho.md` (§2 to §6) and `08-graficos-de-mapa.md`.

use crate::actors::ACCESSORY_SLOT;
use crate::animation::{select, Animator};
use crate::grid::Grid;
use crate::logical::{ActorPlace, CellRole, LogicalActor, LogicalScene};
use crate::resources::{Resources, SheetId};
use crate::scene::{self, actor_depth, layer, slot_colors, DrawOrder, Drawing, Piece, Scene};
use retro_data::destination::PlainMap;
use retro_protocol::map::ActorKind;
use std::collections::HashSet;

/// Background color of the map scene.
pub const MAP_BACKGROUND: [u8; 4] = [16, 16, 20, 255];
/// Path highlight color.
pub const HIGHLIGHT: [u8; 4] = [255, 230, 120, 200];
/// Placement cells of my team (blue) and of the other team (red); walkable cells (green); spell range (orange).
pub const PLACEMENT_MINE: [u8; 4] = [80, 140, 255, 170];
pub const PLACEMENT_ENEMY: [u8; 4] = [255, 80, 80, 170];
pub const REACHABLE: [u8; 4] = [90, 220, 110, 150];
pub const RANGE: [u8; 4] = [255, 150, 40, 170];

/// The colour a shell paints for a highlight role.
pub fn role_color(role: CellRole) -> [u8; 4] {
    match role {
        CellRole::Path => HIGHLIGHT,
        CellRole::PlacementMine => PLACEMENT_MINE,
        CellRole::PlacementEnemy => PLACEMENT_ENEMY,
        CellRole::Reachable => REACHABLE,
        CellRole::Range => RANGE,
    }
}
/// Marker for an actor whose sprite is missing from the pack.
pub const MISSING_SPRITE: [u8; 4] = [230, 60, 60, 255];

/// Screen point (map origin at 0, 0) of a logical place: the cell center, or the straight line between two centers.
pub fn screen_point(grid: &Grid, p: &ActorPlace) -> (f32, f32) {
    match *p {
        ActorPlace::On(c) => grid.center(c),
        ActorPlace::Between { from, to, progress } => {
            let (ax, ay) = grid.center(from);
            let (bx, by) = grid.center(to);
            (ax + (bx - ax) * progress, ay + (by - ay) * progress)
        }
    }
}

/// The map scene in 2D: map graphics, path highlight, actors (or a marker when the sprite is missing) and the names of
/// the player characters, with the map origin at `offset`.
pub fn render(
    logical: &LogicalScene,
    plain: &PlainMap,
    grid: &Grid,
    rec: &mut Resources,
    width: u32,
    height: u32,
    offset: (f32, f32),
) -> Scene {
    let mut c = Scene::new(width, height, MAP_BACKGROUND);
    let Some(map) = logical.map else { return c };
    scene::for_map(&mut c, rec, plain, logical.now_ms, map.seed, offset);
    let mut seen: HashSet<i32> = HashSet::new();
    for &(cell, role) in &logical.highlighted {
        if seen.insert(cell) {
            scene::by_diamond(&mut c, grid, cell, role_color(role), offset);
        }
    }
    for a in &logical.actors {
        let (x, y) = screen_point(grid, &a.place);
        if draw_actor(&mut c, rec, grid, a, logical.now_ms, offset) == 0 {
            c.push(
                DrawOrder { layer: layer::WORLD, depth: actor_depth(a.place.nearest_cell()) },
                Drawing::Rect {
                    x: x + offset.0 - 6.0,
                    y: y + offset.1 - 30.0,
                    width: 12.0,
                    height: 30.0,
                    color: MISSING_SPRITE,
                },
            );
        }
        if a.shows_name() {
            let w = crate::font::width(&a.name);
            c.push(
                DrawOrder { layer: layer::OVERLAY, depth: 0 },
                Drawing::Text {
                    x: x + offset.0 - w / 2.0,
                    y: y + offset.1 - 86.0,
                    text: a.name.clone(),
                    color: [255, 255, 255, 255],
                    scale: 1,
                },
            );
        }
    }
    c
}

/// Piece of an animation frame at the position, with the actor's flip and scale.
fn animation_piece(
    rec: &Resources,
    sheet: SheetId,
    anim: usize,
    frame: usize,
    origin: (f32, f32),
    scale: (f32, f32),
    colors: Option<[Option<u32>; 5]>,
) -> Option<Piece> {
    let mut p = rec.piece(sheet, anim, frame)?;
    p.x = origin.0;
    p.y = origin.1;
    p.scale = scale;
    p.colors = colors;
    Some(p)
}

/// Gap, in scene pixels, between the quest mark and the top of the NPC.
const QUEST_MARK_GAP: f32 = 2.0;

/// The quest mark (`interface/clips/extra/<clip>`, animated by the actor's clock): centered over the NPC, the bottom of
/// its visible art `QUEST_MARK_GAP` pixels above `head_top` (the visible top of the NPC). The clip's own anchor says
/// where its crop sits, so the placement counts back from the visible bottom.
fn quest_mark(
    rec: &mut Resources,
    clip: u32,
    cx: f32,
    head_top: f32,
    animator: &Animator,
    now_ms: u64,
) -> Option<Piece> {
    let sheet = rec.sheet_at(&format!("interface/clips/extra/{clip}"))?;
    let frame = {
        let s = rec.sheet(sheet);
        let an = s.animations.first()?;
        animator.frame(an, crate::animation::PLAYER_FRAME_RATE, now_ms)
    };
    let mut p = rec.piece(sheet, 0, frame)?;
    let k = 1.0 / p.zoom;
    let w = p.crop.2 as f32;
    let (_, end) = rec.visible_rows(sheet, 0, frame);
    p.x = cx - (w / 2.0 - p.anchor.0) * k;
    p.y = head_top - QUEST_MARK_GAP - (end as f32 - p.anchor.1) * k;
    Some(p)
}

/// Puts the actor in the scene: back of the mount, sprite (or rider), accessories on the attachments, front of the
/// mount. Returns how many pieces were added.
pub fn draw_actor(
    scene: &mut Scene,
    rec: &mut Resources,
    grid: &Grid,
    a: &LogicalActor,
    now_ms: u64,
    offset: (f32, f32),
) -> usize {
    let (x, y) = screen_point(grid, &a.place);
    let depth_cell = a.place.nearest_cell();
    let origin = (x + offset.0, y + offset.1);
    let order = DrawOrder { layer: layer::WORLD, depth: actor_depth(depth_cell) };
    let size = (a.scale.0 as f32 / 100.0, a.scale.1 as f32 / 100.0);
    let mut placed = 0;

    // sprite (or rider, if mounted)
    let body = match &a.mount {
        Some(_) => rec.rider(a.sprite).or_else(|| rec.sprite(a.sprite)),
        None => rec.sprite(a.sprite),
    };
    let mount = a.mount.as_ref().and_then(|m| rec.sprite(m.sprite).map(|f| (f, m)));
    let mut body_origin = origin;
    // top of the body's frame on the screen: where the quest mark of an NPC goes
    let mut head_top = None;

    if let Some((f, m)) = mount {
        if let Some((anim, flip)) = select(rec.sheet(f), &a.action, a.direction, "_Back") {
            let sheet = rec.sheet(f);
            let q = a.animator.frame(&sheet.animations[anim], crate::animation::PLAYER_FRAME_RATE, now_ms);
            let e = (if flip { -size.0 } else { size.0 }, size.1);
            // the saddle (attachment "0" of the back layer) says where the rider sits
            let an = &sheet.animations[anim];
            if let Some(Some(s)) = an.attachments.get("0").and_then(|l| l.get(q)) {
                let z = sheet.zoom.max(1) as f32;
                body_origin = (
                    origin.0 + e.0 * (s.x as f32 - an.anchor.0 as f32) / z,
                    origin.1 + e.1 * (s.y as f32 - an.anchor.1 as f32) / z,
                );
            }
            if let Some(p) = animation_piece(rec, f, anim, q, origin, e, slot_colors(&m.colors)) {
                scene.push(order, Drawing::Piece(p));
                placed += 1;
            }
        }
    }

    if let Some(f) = body {
        // a sprite without the animation of the action (an emote it does not have) is drawn standing
        let chosen = select(rec.sheet(f), &a.action, a.direction, "")
            .or_else(|| select(rec.sheet(f), "static", a.direction, ""));
        if let Some((anim, flip)) = chosen {
            let sheet = rec.sheet(f);
            let an = sheet.animations[anim].clone();
            let z = sheet.zoom.max(1) as f32;
            let q = a.animator.frame(&an, crate::animation::PLAYER_FRAME_RATE, now_ms);
            let e = (if flip { -size.0 } else { size.0 }, size.1);
            // the top of the visible art, not of the crop: the crop may have transparent rows above the head
            let (top, _) = rec.visible_rows(f, anim, q);
            let empty_rows = top as f32;
            if let Some(p) = animation_piece(rec, f, anim, q, body_origin, e, slot_colors(&a.colors)) {
                head_top = Some(body_origin.1 - e.1 * (an.anchor.1 as f32 - empty_rows) / z);
                scene.push(order, Drawing::Piece(p));
                placed += 1;
            }
            // accessories on the attachments
            let letter = crate::animation::SHEET_DIRECTION[usize::from(a.direction % 8)].0;
            for (i, item) in a.accessories.iter().enumerate() {
                let Some(item) = item else { continue };
                let Some(gfx) = rec.lang.items.items.get(item).map(|x| x.gfx) else { continue };
                let slot = ACCESSORY_SLOT.get(i).copied().unwrap_or(0);
                let list =
                    an.attachments.get(&format!("{slot}:{letter}")).or_else(|| an.attachments.get(&slot.to_string()));
                let Some(Some(enc)) = list.and_then(|l| l.get(q)) else { continue };
                let Some(fa) = rec.accessory(gfx) else { continue };
                let o = (
                    body_origin.0 + e.0 * (enc.x as f32 - an.anchor.0 as f32) / z,
                    body_origin.1 + e.1 * (enc.y as f32 - an.anchor.1 as f32) / z,
                );
                if let Some(p) = animation_piece(rec, fa, 0, 0, o, e, None) {
                    scene.push(order, Drawing::Piece(p));
                    placed += 1;
                }
            }
        }
    }

    // quest mark of an NPC (`GX` extra clip), over the head; without a body, over the cell
    if let Some(clip) = a.extra_clip.filter(|_| a.kind == Some(ActorKind::Npc)) {
        let top = head_top.unwrap_or(origin.1);
        if let Some(p) = quest_mark(rec, clip, origin.0, top, &a.animator, now_ms) {
            scene.push(order, Drawing::Piece(p));
            placed += 1;
        }
    }

    if let Some((f, m)) = mount {
        if let Some((anim, flip)) = select(rec.sheet(f), &a.action, a.direction, "_Front") {
            let sheet = rec.sheet(f);
            let q = a.animator.frame(&sheet.animations[anim], crate::animation::PLAYER_FRAME_RATE, now_ms);
            let e = (if flip { -size.0 } else { size.0 }, size.1);
            if let Some(p) = animation_piece(rec, f, anim, q, origin, e, slot_colors(&m.colors)) {
                scene.push(order, Drawing::Piece(p));
                placed += 1;
            }
        }
    }
    placed
}
