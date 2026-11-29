use macroquad::math::Vec2;

use crate::input::Input;
use crate::tuning::*;

pub struct Player {
    /// Top-left corner of the collision box.
    pub pos: Vec2,
    /// Position at the start of the last physics tick, used to interpolate rendering.
    pub prev_pos: Vec2,
    pub vel: Vec2,
    pub grounded: bool,
}

impl Player {
    pub fn new(spawn: Vec2) -> Self {
        Player {
            pos: spawn,
            prev_pos: spawn,
            vel: Vec2::ZERO,
            grounded: false,
        }
    }

    /// Advance the player by one physics tick.
    pub fn update(&mut self, input: &Input, dt: f32) {
        self.prev_pos = self.pos;

        self.update_horizontal(input, dt);

        if input.jump_pressed && self.grounded {
            self.vel.y = -JUMP_SPEED;
            self.grounded = false;
        }

        self.vel.y = (self.vel.y + GRAVITY * dt).min(MAX_FALL_SPEED);

        self.pos += self.vel * dt;

        // TEMPORARY (stage 1): flat floor and arena walls. Replaced by tile collision in stage 3.
        if self.pos.y + PLAYER_H >= TEMP_GROUND_Y {
            self.pos.y = TEMP_GROUND_Y - PLAYER_H;
            self.vel.y = 0.0;
            self.grounded = true;
        } else {
            self.grounded = false;
        }
        if self.pos.x < 0.0 || self.pos.x + PLAYER_W > TEMP_ARENA_W {
            self.pos.x = self.pos.x.clamp(0.0, TEMP_ARENA_W - PLAYER_W);
            self.vel.x = 0.0;
        }
    }

    fn update_horizontal(&mut self, input: &Input, dt: f32) {
        let dir = input.move_dir();
        let target_speed = dir * MAX_RUN_SPEED;

        let turning = dir != 0.0 && self.vel.x != 0.0 && dir.signum() != self.vel.x.signum();
        let mut rate = if dir == 0.0 {
            RUN_DECEL
        } else if turning {
            TURN_ACCEL
        } else {
            RUN_ACCEL
        };
        if !self.grounded {
            rate *= AIR_ACCEL_MULT;
        }

        self.vel.x = approach(self.vel.x, target_speed, rate * dt);
    }
}

/// Move `current` toward `target` by at most `max_delta`, never overshooting.
fn approach(current: f32, target: f32, max_delta: f32) -> f32 {
    if current < target {
        (current + max_delta).min(target)
    } else {
        (current - max_delta).max(target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use macroquad::math::vec2;

    const RIGHT: Input = Input { left: false, right: true, jump_held: false, jump_pressed: false };
    const NONE: Input = Input { left: false, right: false, jump_held: false, jump_pressed: false };

    /// A player standing on the temporary floor in the middle of the arena.
    fn grounded_player() -> Player {
        let mut p = Player::new(vec2(100.0, TEMP_GROUND_Y - PLAYER_H));
        p.update(&NONE, DT);
        assert!(p.grounded);
        p
    }

    #[test]
    fn accelerates_to_max_speed_without_overshoot() {
        let mut p = grounded_player();
        for _ in 0..60 {
            p.update(&RIGHT, DT);
            assert!(p.vel.x <= MAX_RUN_SPEED);
        }
        assert_eq!(p.vel.x, MAX_RUN_SPEED);
    }

    #[test]
    fn acceleration_is_gradual() {
        let mut p = grounded_player();
        p.update(&RIGHT, DT);
        assert!(p.vel.x > 0.0 && p.vel.x < MAX_RUN_SPEED);
    }

    #[test]
    fn decelerates_to_exactly_zero() {
        let mut p = grounded_player();
        p.vel.x = MAX_RUN_SPEED;
        for _ in 0..60 {
            p.update(&NONE, DT);
            assert!(p.vel.x >= 0.0, "must not reverse direction while stopping");
        }
        assert_eq!(p.vel.x, 0.0);
    }

    #[test]
    fn jump_leaves_ground_and_lands() {
        let mut p = grounded_player();
        let jump = Input { jump_pressed: true, jump_held: true, ..NONE };
        p.update(&jump, DT);
        assert!(p.vel.y < 0.0);
        assert!(!p.grounded);
        for _ in 0..120 {
            p.update(&NONE, DT);
        }
        assert!(p.grounded);
    }
}
