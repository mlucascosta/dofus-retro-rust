//! Particle executor for spell effects of kind `particulas` (`ESPECIFICACOES/09-efeitos.md`, `16-interface-do-pacote.md`
//! §4). The effect's code creates clips at run time (`clipes_criados`); each one is an animation of the same sheet, and
//! the executor emits some copies of it from the effect's cell, lets them move and removes each one at the end of its
//! life.
//!
//! Pure and deterministic: no clock, no window. The state is a function of the emission and of the frame count (the
//! caller passes the frame, at [`PARTICLE_FPS`]), and the random numbers come from a seed fixed per effect.
//!
//! **The numbers below are ours, to be checked against the original** (the original keeps them as constants in its
//! code, which are not in the pack).

/// Frames per second of the particle clock (the usual rate of the sheets).
pub const PARTICLE_FPS: u64 = 12;
/// Copies emitted per created clip, when the effect starts.
pub const PARTICLES_PER_CLIP: usize = 3;
/// Most particles alive at the same time.
pub const MAX_LIVE: usize = 64;
/// Life of a particle, in frames (inclusive range).
pub const LIFE_FRAMES: (u32, u32) = (12, 24);
/// Speed of a particle, in scene pixels per frame (inclusive range).
pub const SPEED_PX: (f32, f32) = (1.0, 3.0);

/// One particle: the animation it shows (index in its sheet), where it is relative to the effect's cell, its age.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Particle {
    pub clip: usize,
    pub x: f32,
    pub y: f32,
    vx: f32,
    vy: f32,
    pub age: u32,
    pub life: u32,
}

impl Particle {
    /// Opacity from 1 (just born) to 0 (at the end of its life).
    pub fn alpha(&self) -> f32 {
        1.0 - (self.age as f32 / self.life.max(1) as f32).min(1.0)
    }
}

/// The particles of one effect.
#[derive(Debug, Clone, PartialEq)]
pub struct ParticleSystem {
    rng: u64,
    live: Vec<Particle>,
    stepped: u64,
}

impl ParticleSystem {
    /// An empty system; `seed` fixes every random choice that follows.
    pub fn new(seed: u64) -> Self {
        ParticleSystem { rng: seed, live: Vec::new(), stepped: 0 }
    }

    /// Next number of a splitmix64 sequence.
    fn next_u64(&mut self) -> u64 {
        self.rng = self.rng.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.rng;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number in [0, 1).
    fn unit(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    /// Emits [`PARTICLES_PER_CLIP`] particles for each clip (animation index), at the origin, in random directions.
    pub fn emit(&mut self, clips: &[usize]) {
        for &clip in clips {
            for _ in 0..PARTICLES_PER_CLIP {
                if self.live.len() >= MAX_LIVE {
                    return;
                }
                let angle = self.unit() * std::f32::consts::TAU;
                let speed = SPEED_PX.0 + self.unit() * (SPEED_PX.1 - SPEED_PX.0);
                let span = u64::from(LIFE_FRAMES.1 - LIFE_FRAMES.0 + 1);
                let life = LIFE_FRAMES.0 + (self.next_u64() % span) as u32;
                self.live.push(Particle {
                    clip,
                    x: 0.0,
                    y: 0.0,
                    vx: angle.cos() * speed,
                    vy: angle.sin() * speed,
                    age: 0,
                    life,
                });
            }
        }
    }

    /// One frame: every particle moves, grows older, and the ones at the end of their life are removed.
    pub fn step(&mut self) {
        for p in &mut self.live {
            p.x += p.vx;
            p.y += p.vy;
            p.age += 1;
        }
        self.live.retain(|p| p.age < p.life);
    }

    /// Steps until `frame` (frames counted from the emission). Going back in time does nothing.
    pub fn advance_to(&mut self, frame: u64) {
        let todo = frame.saturating_sub(self.stepped);
        // no particle lives longer than LIFE_FRAMES.1: more steps would only repeat the empty state
        for _ in 0..todo.min(u64::from(LIFE_FRAMES.1) + 1) {
            if self.live.is_empty() {
                break;
            }
            self.step();
        }
        self.stepped = self.stepped.max(frame);
    }

    pub fn live(&self) -> &[Particle] {
        &self.live
    }

    pub fn is_empty(&self) -> bool {
        self.live.is_empty()
    }
}

/// Particle frame of an effect that started at `start_ms`, at game time `now_ms`.
pub fn frame_at(start_ms: u64, now_ms: u64) -> u64 {
    now_ms.saturating_sub(start_ms) * PARTICLE_FPS / 1000
}
