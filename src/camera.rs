//! Smoothed follow camera. Plain math, no drawing; main.rs turns it into a Camera2D.

use macroquad::math::{vec2, Vec2};

use crate::tuning::CAMERA_LERP;

pub struct FollowCamera {
    /// World position at the center of the view.
    pub center: Vec2,
    /// Center at the start of the last physics tick, used to interpolate rendering.
    pub prev_center: Vec2,
}

impl FollowCamera {
    /// A camera already centered on `target` (no smoothing on the first frame).
    pub fn new(target: Vec2, view_size: Vec2, level_size: Vec2) -> Self {
        let center = clamp_to_level(target, view_size, level_size);
        FollowCamera { center, prev_center: center }
    }

    /// Move a fixed fraction of the remaining distance toward `target` each physics
    /// tick. This gives a quick start and a gentle settle (exponential smoothing).
    /// Because it runs on the fixed timestep, it behaves the same at any frame rate.
    pub fn update(&mut self, target: Vec2, view_size: Vec2, level_size: Vec2) {
        self.prev_center = self.center;
        let smoothed = self.center + (target - self.center) * CAMERA_LERP;
        self.center = clamp_to_level(smoothed, view_size, level_size);
    }
}

/// Keep the view inside the level. If the level is smaller than the view along an
/// axis, center the level on that axis instead.
pub fn clamp_to_level(center: Vec2, view_size: Vec2, level_size: Vec2) -> Vec2 {
    let clamp_axis = |c: f32, view: f32, level: f32| {
        if view >= level {
            level / 2.0
        } else {
            c.clamp(view / 2.0, level - view / 2.0)
        }
    };
    vec2(
        clamp_axis(center.x, view_size.x, level_size.x),
        clamp_axis(center.y, view_size.y, level_size.y),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: Vec2 = Vec2::new(320.0, 180.0);
    const BIG_LEVEL: Vec2 = Vec2::new(2000.0, 1000.0);

    #[test]
    fn converges_on_target_without_overshoot() {
        let mut cam = FollowCamera::new(vec2(500.0, 500.0), VIEW, BIG_LEVEL);
        let target = vec2(800.0, 400.0);
        let mut last_dist = cam.center.distance(target);
        for _ in 0..120 {
            cam.update(target, VIEW, BIG_LEVEL);
            let dist = cam.center.distance(target);
            assert!(dist < last_dist || dist < 0.001, "must keep closing in");
            assert!(cam.center.x <= target.x && cam.center.y >= target.y, "must not overshoot");
            last_dist = dist;
        }
        assert!(last_dist < 0.5, "should have settled, still {last_dist} px away");
    }

    #[test]
    fn lags_behind_a_moving_target() {
        let mut cam = FollowCamera::new(vec2(500.0, 500.0), VIEW, BIG_LEVEL);
        cam.update(vec2(600.0, 500.0), VIEW, BIG_LEVEL);
        assert!(cam.center.x > 500.0 && cam.center.x < 600.0);
    }

    #[test]
    fn view_stays_inside_level() {
        let mut cam = FollowCamera::new(vec2(500.0, 500.0), VIEW, BIG_LEVEL);
        // Target in the top-left corner, then past the bottom-right corner.
        for target in [vec2(0.0, 0.0), vec2(5000.0, 5000.0)] {
            for _ in 0..200 {
                cam.update(target, VIEW, BIG_LEVEL);
                assert!(cam.center.x - VIEW.x / 2.0 >= 0.0);
                assert!(cam.center.y - VIEW.y / 2.0 >= 0.0);
                assert!(cam.center.x + VIEW.x / 2.0 <= BIG_LEVEL.x);
                assert!(cam.center.y + VIEW.y / 2.0 <= BIG_LEVEL.y);
            }
        }
        assert_eq!(cam.center, BIG_LEVEL - VIEW / 2.0);
    }

    #[test]
    fn level_smaller_than_view_is_centered() {
        let small = vec2(200.0, 100.0);
        let cam = FollowCamera::new(vec2(10.0, 90.0), VIEW, small);
        assert_eq!(cam.center, small / 2.0);
    }

    #[test]
    fn mixed_axes_clamp_independently() {
        // Wider than the view but shorter: x follows, y is centered.
        let level = vec2(1000.0, 100.0);
        let center = clamp_to_level(vec2(400.0, 0.0), VIEW, level);
        assert_eq!(center, vec2(400.0, 50.0));
    }
}
