//! Moving platforms: travel back and forth between two points, carrying whoever stands
//! on them.
//!
//! They're "one-way": you can jump up through them from below and only land on them
//! from above. That avoids the hard cases of solid moving blocks (being shoved into a
//! wall or crushed against a ceiling).

use macroquad::math::Vec2;

use crate::collision::boxes_overlap;
use crate::tuning::*;

/// Tolerance in px for "were the feet above the platform top last tick?", absorbing
/// float rounding when the feet rest exactly on it.
const EPS: f32 = 0.01;

/// How a level describes a platform.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlatformDef {
    /// Top-left corner at the start and end of its path.
    pub start: Vec2,
    pub end: Vec2,
    pub size: Vec2,
}

pub struct Platform {
    pub pos: Vec2,
    /// Position at the start of the last tick, used to interpolate rendering.
    pub prev_pos: Vec2,
    pub size: Vec2,
    /// How far it moved on the last tick. Riders are moved by the same amount.
    pub delta: Vec2,
    start: Vec2,
    end: Vec2,
    heading_to_end: bool,
    /// Frames left to wait at the current end before setting off again.
    pause: u32,
}

impl Platform {
    pub fn new(def: &PlatformDef) -> Self {
        Platform {
            pos: def.start,
            prev_pos: def.start,
            size: def.size,
            delta: Vec2::ZERO,
            start: def.start,
            end: def.end,
            heading_to_end: true,
            pause: 0,
        }
    }

    pub fn update(&mut self, dt: f32) {
        self.prev_pos = self.pos;
        self.delta = Vec2::ZERO;
        if self.pause > 0 {
            self.pause -= 1;
            return;
        }
        let target = if self.heading_to_end { self.end } else { self.start };
        let to_target = target - self.pos;
        let step = PLATFORM_SPEED * dt;
        if to_target.length() <= step {
            self.pos = target;
            self.heading_to_end = !self.heading_to_end;
            self.pause = PLATFORM_PAUSE_FRAMES;
        } else {
            self.pos += to_target.normalize() * step;
        }
        self.delta = self.pos - self.prev_pos;
    }
}

/// If a box moving down crossed the top of a platform this tick, return which platform
/// and the y of its top. `feet_before` is the box's bottom edge before this tick's own
/// movement. Only checked while falling or standing, so jumping up through works.
pub fn landing_platform(platforms: &[Platform], feet_before: f32, pos: Vec2, size: Vec2) -> Option<(usize, f32)> {
    let feet_after = pos.y + size.y;
    platforms.iter().enumerate().find_map(|(i, p)| {
        let top = p.pos.y;
        // "Were the feet above the top?" uses the lower of the top's old and new
        // heights (the larger y). A rising platform moves up before the player does, so
        // comparing with only its new top would let it slip past feet that were resting
        // just above it, and the player would fall through.
        let lowest_top = top.max(p.prev_pos.y);
        let crossed_top = feet_before <= lowest_top + EPS && feet_after >= top;
        // Overlap horizontally (any height), so the box is above the platform.
        let above = boxes_overlap(Vec2::new(pos.x, top), Vec2::new(size.x, 1.0), p.pos, Vec2::new(p.size.x, 1.0));
        (crossed_top && above).then_some((i, top))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use macroquad::math::vec2;

    fn horizontal() -> Platform {
        Platform::new(&PlatformDef { start: vec2(0.0, 100.0), end: vec2(64.0, 100.0), size: vec2(48.0, 8.0) })
    }

    #[test]
    fn travels_to_the_end_pauses_and_comes_back() {
        let mut p = horizontal();
        let ticks_one_way = (64.0 / (PLATFORM_SPEED * DT)).ceil() as u32;
        for _ in 0..ticks_one_way {
            p.update(DT);
            assert!(p.pos.x <= 64.0);
        }
        assert_eq!(p.pos, vec2(64.0, 100.0));
        for _ in 0..PLATFORM_PAUSE_FRAMES {
            p.update(DT);
            assert_eq!(p.delta, Vec2::ZERO, "waits at the end");
        }
        p.update(DT);
        assert!(p.delta.x < 0.0, "heads back");
    }

    #[test]
    fn delta_matches_movement() {
        let mut p = horizontal();
        p.update(DT);
        assert_eq!(p.pos - p.prev_pos, p.delta);
        assert!((p.delta.x - PLATFORM_SPEED * DT).abs() < 1e-4);
    }

    #[test]
    fn lands_when_falling_onto_top() {
        let platforms = [horizontal()];
        let size = vec2(12.0, 14.0);
        // Feet 2 px above the top before, 3 px below after.
        let hit = landing_platform(&platforms, 98.0, vec2(10.0, 103.0 - 14.0), size);
        assert_eq!(hit, Some((0, 100.0)));
    }

    #[test]
    fn passes_through_from_below() {
        let platforms = [horizontal()];
        let size = vec2(12.0, 14.0);
        // Feet were below the top (jumping up through it).
        assert_eq!(landing_platform(&platforms, 105.0, vec2(10.0, 99.0 - 14.0), size), None);
    }

    #[test]
    fn misses_when_beside_it() {
        let platforms = [horizontal()];
        let size = vec2(12.0, 14.0);
        assert_eq!(landing_platform(&platforms, 98.0, vec2(48.0, 103.0 - 14.0), size), None, "just past its right edge");
    }
}
