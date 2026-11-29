//! Cosmetic effects: particles, screen shake and squash & stretch.
//!
//! Effects are updated on the fixed physics tick (so they look the same at any frame
//! rate) but never feed back into gameplay. No drawing here; render.rs draws them.

use macroquad::color::Color;
use macroquad::math::{vec2, Vec2};

use crate::tuning::*;

/// Tiny deterministic random number generator (xorshift32). Effects only need "looks
/// random", and owning the generator keeps results reproducible in tests.
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Rng(seed.max(1)) // xorshift gets stuck at 0
    }

    /// Uniform in [0, 1).
    pub fn next_f32(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }

    /// Uniform in [lo, hi).
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.next_f32()
    }
}

pub struct Particle {
    pub pos: Vec2,
    pub vel: Vec2,
    /// Frames left to live, and the total it started with (for fading out).
    pub life: u32,
    pub max_life: u32,
    /// Side length of the square, in px.
    pub size: f32,
    pub color: Color,
    /// Downward acceleration in px/s². Dust floats (low), chunks fall (high).
    pub gravity: f32,
}

impl Particle {
    /// 1.0 when just spawned, falling to 0.0 at the end of its life.
    pub fn life_left(&self) -> f32 {
        self.life as f32 / self.max_life as f32
    }
}

pub struct Effects {
    pub particles: Vec<Particle>,
    /// Drawn size multiplier for the player (x, y). (1, 1) = normal shape.
    pub player_scale: Vec2,
    /// Current screen-shake camera offset in whole pixels.
    pub shake_offset: Vec2,
    /// 0..1, see SHAKE_MAX_OFFSET in tuning.rs.
    trauma: f32,
    /// Counts physics ticks; drives blinking and twinkling.
    pub tick: u64,
    rng: Rng,
}

impl Effects {
    pub fn new() -> Self {
        Effects {
            particles: Vec::new(),
            player_scale: Vec2::ONE,
            shake_offset: Vec2::ZERO,
            trauma: 0.0,
            tick: 0,
            rng: Rng::new(0x9E37_79B9),
        }
    }

    /// Drop all particles and shake, e.g. after a restart.
    pub fn clear(&mut self) {
        self.particles.clear();
        self.trauma = 0.0;
        self.shake_offset = Vec2::ZERO;
        self.player_scale = Vec2::ONE;
    }

    /// Advance one physics tick.
    pub fn update(&mut self) {
        self.tick += 1;

        for p in &mut self.particles {
            p.vel.y += p.gravity * DT;
            p.vel *= 0.92; // air drag, so puffs slow down and hang briefly
            p.pos += p.vel * DT;
            p.life -= 1;
        }
        self.particles.retain(|p| p.life > 0);

        self.player_scale = self.player_scale.lerp(Vec2::ONE, SQUASH_RECOVERY);

        self.trauma = (self.trauma - SHAKE_DECAY).max(0.0);
        let strength = self.trauma * self.trauma * SHAKE_MAX_OFFSET;
        let offset = vec2(self.rng.range(-1.0, 1.0), self.rng.range(-1.0, 1.0)) * strength;
        // Whole pixels only, so the low-res image stays crisp while shaking.
        self.shake_offset = offset.round();
    }

    pub fn add_shake(&mut self, amount: f32) {
        self.trauma = (self.trauma + amount).min(1.0);
    }

    /// `feet` is the bottom-center of the player.
    pub fn on_jump(&mut self, feet: Vec2) {
        let stretch = 1.0 + JUMP_STRETCH;
        self.player_scale = vec2(1.0 / stretch, stretch);
        for _ in 0..DUST_ON_JUMP {
            let vel = vec2(self.rng.range(-60.0, 60.0), self.rng.range(-25.0, -5.0));
            self.spawn_dust(feet, vel);
        }
    }

    pub fn on_land(&mut self, feet: Vec2, fall_speed: f32) {
        if fall_speed < LAND_EFFECT_MIN_SPEED {
            return;
        }
        // 0 at the threshold speed, 1 at terminal velocity.
        let hardness = ((fall_speed - LAND_EFFECT_MIN_SPEED) / (MAX_FALL_SPEED - LAND_EFFECT_MIN_SPEED)).clamp(0.0, 1.0);
        let squash = LAND_SQUASH * (0.3 + 0.7 * hardness);
        self.player_scale = vec2(1.0 + squash, 1.0 - squash);

        let count = (DUST_ON_LAND as f32 * (0.4 + 0.6 * hardness)).round() as u32;
        for i in 0..count {
            // Alternate sides so the puff spreads out both ways.
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            let vel = vec2(side * self.rng.range(30.0, 90.0), self.rng.range(-20.0, -2.0));
            self.spawn_dust(feet, vel);
        }
    }

    /// Called every tick while skidding; emits a dust puff now and then.
    pub fn on_skid(&mut self, feet: Vec2, moving_dir: f32) {
        if self.tick.is_multiple_of(4) {
            let vel = vec2(-moving_dir * self.rng.range(10.0, 40.0), self.rng.range(-20.0, -5.0));
            self.spawn_dust(feet, vel);
        }
    }

    /// `center` is the enemy's center.
    pub fn on_stomp(&mut self, center: Vec2) {
        self.burst(center, BURST_ON_STOMP, COLOR_ENEMY);
        self.add_shake(SHAKE_ON_STOMP);
    }

    pub fn on_death(&mut self, center: Vec2) {
        self.burst(center, BURST_ON_DEATH, COLOR_PLAYER);
        self.add_shake(SHAKE_ON_DEATH);
    }

    pub fn on_coin(&mut self, center: Vec2) {
        self.sparkle(center, 8, COLOR_COIN_LIGHT);
    }

    pub fn on_checkpoint(&mut self, feet: Vec2) {
        self.sparkle(feet - vec2(0.0, CHECKPOINT_H), 12, COLOR_FLAG_ACTIVE);
    }

    pub fn on_exit(&mut self, center: Vec2) {
        self.sparkle(center, 24, COLOR_EXIT_LIGHT);
    }

    /// A ring of small bright particles that float outward and fade.
    fn sparkle(&mut self, at: Vec2, count: u32, color: Color) {
        for i in 0..count {
            let angle = i as f32 / count as f32 * std::f32::consts::TAU + self.rng.range(-0.3, 0.3);
            let speed = self.rng.range(40.0, 90.0);
            let life = self.rng.range(16.0, 28.0) as u32;
            self.particles.push(Particle {
                pos: at,
                vel: vec2(angle.cos(), angle.sin()) * speed,
                life,
                max_life: life,
                size: if i % 3 == 0 { 2.0 } else { 1.0 },
                color: if i % 2 == 0 { color } else { COLOR_EYE },
                gravity: 40.0,
            });
        }
    }

    fn spawn_dust(&mut self, at: Vec2, vel: Vec2) {
        let life = self.rng.range(14.0, 26.0) as u32;
        self.particles.push(Particle {
            pos: at + vec2(self.rng.range(-3.0, 3.0), -1.0),
            vel,
            life,
            max_life: life,
            size: if self.rng.next_f32() < 0.5 { 1.0 } else { 2.0 },
            color: COLOR_DUST,
            gravity: -15.0, // drifts slowly upward
        });
    }

    /// Chunks flying out in all directions, mostly upward, then falling.
    fn burst(&mut self, at: Vec2, count: u32, color: Color) {
        for i in 0..count {
            let angle = self.rng.range(0.0, std::f32::consts::TAU);
            let speed = self.rng.range(60.0, 180.0);
            let life = self.rng.range(22.0, 40.0) as u32;
            // Mix in some white sparks so the burst reads as an impact, not just debris.
            let color = if i % 4 == 0 { COLOR_EYE } else { color };
            self.particles.push(Particle {
                pos: at,
                vel: vec2(angle.cos() * speed, angle.sin() * speed - 80.0),
                life,
                max_life: life,
                size: if i % 3 == 0 { 3.0 } else { 2.0 },
                color,
                gravity: 500.0,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rng_stays_in_range() {
        let mut rng = Rng::new(123);
        for _ in 0..10_000 {
            let x = rng.next_f32();
            assert!((0.0..1.0).contains(&x));
            let r = rng.range(-2.0, 5.0);
            assert!((-2.0..5.0).contains(&r));
        }
    }

    #[test]
    fn particles_expire() {
        let mut fx = Effects::new();
        fx.on_death(Vec2::ZERO);
        assert_eq!(fx.particles.len(), BURST_ON_DEATH as usize);
        for _ in 0..100 {
            fx.update();
        }
        assert!(fx.particles.is_empty());
    }

    #[test]
    fn squash_springs_back_to_normal() {
        let mut fx = Effects::new();
        fx.on_land(Vec2::ZERO, MAX_FALL_SPEED);
        assert!(fx.player_scale.x > 1.0 && fx.player_scale.y < 1.0);
        for _ in 0..60 {
            fx.update();
        }
        assert!((fx.player_scale - Vec2::ONE).length() < 0.01);
    }

    #[test]
    fn soft_landing_has_no_effect() {
        let mut fx = Effects::new();
        fx.on_land(Vec2::ZERO, LAND_EFFECT_MIN_SPEED - 1.0);
        assert_eq!(fx.player_scale, Vec2::ONE);
        assert!(fx.particles.is_empty());
    }

    #[test]
    fn shake_fades_out_completely() {
        let mut fx = Effects::new();
        fx.add_shake(1.0);
        let mut moved = false;
        for _ in 0..10 {
            fx.update();
            moved |= fx.shake_offset != Vec2::ZERO;
            assert!(fx.shake_offset.x.abs() <= SHAKE_MAX_OFFSET && fx.shake_offset.y.abs() <= SHAKE_MAX_OFFSET);
        }
        assert!(moved, "a full-strength shake should move the camera");
        for _ in 0..100 {
            fx.update();
        }
        assert_eq!(fx.shake_offset, Vec2::ZERO);
    }
}
