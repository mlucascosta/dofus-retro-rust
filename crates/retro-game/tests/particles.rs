//! Particle executor (`retro_game::particles`): emission, movement, end of life and determinism, with no pack.

use retro_game::particles::{frame_at, ParticleSystem, LIFE_FRAMES, MAX_LIVE, PARTICLES_PER_CLIP, PARTICLE_FPS};

fn run(seed: u64, clips: &[usize], frames: u64) -> Vec<(usize, u32, f32, f32)> {
    let mut ps = ParticleSystem::new(seed);
    ps.emit(clips);
    ps.advance_to(frames);
    ps.live().iter().map(|p| (p.clip, p.age, p.x, p.y)).collect()
}

#[test]
fn emission_creates_copies_of_each_clip_at_the_origin() {
    let mut ps = ParticleSystem::new(7);
    ps.emit(&[3, 5]);
    assert_eq!(ps.live().len(), 2 * PARTICLES_PER_CLIP);
    assert!(ps.live().iter().all(|p| (p.x, p.y, p.age) == (0.0, 0.0, 0)));
    assert_eq!(ps.live().iter().filter(|p| p.clip == 3).count(), PARTICLES_PER_CLIP);
    assert!(ps.live().iter().all(|p| (LIFE_FRAMES.0..=LIFE_FRAMES.1).contains(&p.life)));
    assert!(ps.live().iter().all(|p| (0.0..1.0).contains(&p.alpha()) || p.alpha() == 1.0));
}

#[test]
fn emission_stops_at_the_limit() {
    let mut ps = ParticleSystem::new(1);
    ps.emit(&vec![0; MAX_LIVE]);
    assert_eq!(ps.live().len(), MAX_LIVE);
}

#[test]
fn particles_move_then_end_of_life_removes_them() {
    let mut ps = ParticleSystem::new(42);
    ps.emit(&[1]);
    let life = ps.live()[0].life;
    ps.advance_to(1);
    let p = ps.live()[0];
    assert_eq!(p.age, 1);
    assert!(p.x != 0.0 || p.y != 0.0, "a particle moves");
    assert!(p.alpha() < 1.0);
    ps.advance_to(u64::from(life) - 1);
    assert!(!ps.is_empty(), "alive until its last frame");
    ps.advance_to(u64::from(life));
    assert!(ps.is_empty(), "removed at the end of its life");
    ps.advance_to(1000);
    assert!(ps.is_empty());
}

#[test]
fn advance_is_the_same_as_stepping_and_never_goes_back() {
    let mut a = ParticleSystem::new(9);
    a.emit(&[2]);
    let mut b = a.clone();
    for _ in 0..5 {
        b.step();
    }
    a.advance_to(5);
    assert_eq!(a.live(), b.live());
    a.advance_to(2);
    assert_eq!(a.live(), b.live(), "going back in time does nothing");
}

#[test]
fn same_seed_same_particles_and_other_seed_other_directions() {
    assert_eq!(run(5, &[4], 6), run(5, &[4], 6));
    assert_ne!(run(5, &[4], 6), run(6, &[4], 6));
}

#[test]
fn frame_clock_is_explicit() {
    assert_eq!(frame_at(1000, 1000), 0);
    assert_eq!(frame_at(1000, 1000 + 1000), PARTICLE_FPS);
    assert_eq!(frame_at(2000, 1000), 0, "before the start there is no frame");
}
