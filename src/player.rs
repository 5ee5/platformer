use macroquad::math::{vec2, Vec2};

use crate::collision::{move_and_collide, Contacts, Tilemap};
use crate::input::Input;
use crate::platform::{landing_platform, Platform};
use crate::tuning::*;

pub struct Player {
    /// Top-left corner of the collision box.
    pub pos: Vec2,
    /// Position at the start of the last physics tick, used to interpolate rendering.
    pub prev_pos: Vec2,
    pub vel: Vec2,
    pub grounded: bool,
    /// Airborne frames left in which a jump is still allowed (coyote time).
    /// Refilled to COYOTE_FRAMES every frame we end on the ground.
    pub coyote_timer: u32,
    /// Frames left in which an early jump press is still remembered.
    pub jump_buffer_timer: u32,
    /// True from the moment of a jump until we either release jump (cutting the jump
    /// short) or start falling. Makes sure the cut happens at most once per jump.
    pub jump_cut_available: bool,
    /// Which sides touched a solid tile on the last tick (for the debug overlay).
    pub contacts: Contacts,
    /// Index of the moving platform we're standing on, if any.
    pub riding: Option<usize>,

    // Things that happened on the last tick, read by the visual effects. They don't
    // affect movement.
    /// 1.0 = facing right, -1.0 = facing left. Follows the last direction pressed.
    pub facing: f32,
    pub just_jumped: bool,
    /// Downward speed at the moment of landing, if we landed on the last tick.
    pub landed_speed: Option<f32>,
    /// On the ground and holding the direction opposite to our motion.
    pub skidding: bool,
}

impl Player {
    pub fn new(spawn: Vec2) -> Self {
        Player {
            pos: spawn,
            prev_pos: spawn,
            vel: Vec2::ZERO,
            grounded: false,
            coyote_timer: 0,
            jump_buffer_timer: 0,
            jump_cut_available: false,
            contacts: Contacts::default(),
            riding: None,
            facing: 1.0,
            just_jumped: false,
            landed_speed: None,
            skidding: false,
        }
    }

    /// Spawn with the bottom-center of the collision box at `feet` (how levels store spawns).
    pub fn spawn_at_feet(feet: Vec2) -> Self {
        Player::new(feet - vec2(PLAYER_W / 2.0, PLAYER_H))
    }

    pub fn size(&self) -> Vec2 {
        vec2(PLAYER_W, PLAYER_H)
    }

    pub fn center(&self) -> Vec2 {
        self.pos + self.size() / 2.0
    }

    /// Bounce off a stomped enemy.
    pub fn bounce(&mut self) {
        self.vel.y = -STOMP_BOUNCE_SPEED;
        self.grounded = false;
        // The bounce isn't a jump, so releasing the button shouldn't cut it short.
        self.jump_cut_available = false;
        self.riding = None;
    }

    /// Advance the player by one physics tick. `platforms` must already have moved
    /// this tick (so their `delta` is this tick's movement).
    pub fn update(&mut self, input: &Input, map: &Tilemap, platforms: &[Platform], dt: f32) {
        self.prev_pos = self.pos;
        let was_grounded = self.grounded;
        self.just_jumped = false;
        self.landed_speed = None;

        // Standing on a moving platform: get carried along first. Tile collision still
        // applies, so a platform can't drag you into a wall.
        if let Some(platform) = self.riding.and_then(|i| platforms.get(i)) {
            (self.pos, _) = move_and_collide(map, self.pos, self.size(), platform.delta);
        }

        self.update_horizontal(input, dt);
        self.update_jump(input);
        self.update_vertical(input, dt);

        let speed_before_collision = self.vel.y;
        let feet_before = self.pos.y + PLAYER_H;
        let (new_pos, mut contacts) = move_and_collide(map, self.pos, self.size(), self.vel * dt);
        self.pos = new_pos;

        // Land on a platform if our feet crossed its top this tick. This is checked even
        // when we're also standing on a tile: a platform level with the ground, or rising
        // past our feet, takes over. Otherwise someone standing at the edge of a ledge
        // with one foot on an elevator would be left behind as it rose through them.
        self.riding = None;
        if self.vel.y >= 0.0 {
            if let Some((i, top)) = landing_platform(platforms, feet_before, self.pos, self.size()) {
                let on_top = vec2(self.pos.x, top - PLAYER_H);
                // Never stand on a platform if that would put us inside a tile: e.g. a
                // rising platform that has carried us into a ledge's underside goes on
                // without us.
                if !map.overlaps_solid(on_top, self.size()) {
                    self.pos = on_top;
                    contacts.bottom = true;
                    self.riding = Some(i);
                }
            }
        }
        self.contacts = contacts;
        if contacts.left || contacts.right {
            self.vel.x = 0.0;
        }
        if contacts.top || contacts.bottom {
            // Bonking the ceiling kills upward speed instantly, so you don't "stick" to it.
            self.vel.y = 0.0;
        }
        self.grounded = contacts.bottom;
        if self.grounded && !was_grounded {
            self.landed_speed = Some(speed_before_collision);
        }

        if self.grounded {
            self.coyote_timer = COYOTE_FRAMES;
        }
    }

    fn update_horizontal(&mut self, input: &Input, dt: f32) {
        let dir = input.move_dir();
        let target_speed = dir * MAX_RUN_SPEED;

        let turning = dir != 0.0 && self.vel.x != 0.0 && dir.signum() != self.vel.x.signum();
        self.skidding = turning && self.grounded;
        if dir != 0.0 {
            self.facing = dir;
        }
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

    /// Start a jump if one was requested (this frame, or buffered) and is allowed
    /// (on the ground, or within coyote time).
    fn update_jump(&mut self, input: &Input) {
        // `grounded` is from the end of the previous tick, i.e. "standing right now".
        let can_jump = self.grounded || self.coyote_timer > 0;
        let wants_jump = input.jump_pressed || self.jump_buffer_timer > 0;

        if can_jump && wants_jump {
            self.vel.y = -JUMP_SPEED;
            self.grounded = false;
            // Zeroing coyote time stops a second "coyote jump" in mid-air.
            self.coyote_timer = 0;
            self.jump_buffer_timer = 0;
            self.jump_cut_available = true;
            self.just_jumped = true;
            return;
        }

        // Timers are checked above *before* counting down, so each one grants exactly
        // N extra frames.
        if input.jump_pressed {
            self.jump_buffer_timer = JUMP_BUFFER_FRAMES;
        } else {
            self.jump_buffer_timer = self.jump_buffer_timer.saturating_sub(1);
        }
        if !self.grounded {
            self.coyote_timer = self.coyote_timer.saturating_sub(1);
        }
    }

    fn update_vertical(&mut self, input: &Input, dt: f32) {
        // Variable jump height. Checked every tick rather than on the release edge, so a
        // buffered tap (released before the jump even starts) still gives a short hop.
        if self.jump_cut_available {
            if self.vel.y >= 0.0 {
                self.jump_cut_available = false;
            } else if !input.jump_held {
                self.vel.y *= JUMP_CUT_MULT;
                self.jump_cut_available = false;
            }
        }

        let gravity = if self.vel.y < 0.0 { GRAVITY } else { GRAVITY * FALL_GRAVITY_MULT };
        self.vel.y = (self.vel.y + gravity * dt).min(MAX_FALL_SPEED);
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

    const RIGHT: Input = Input { left: false, right: true, jump_held: false, jump_pressed: false };
    const NONE: Input = Input { left: false, right: false, jump_held: false, jump_pressed: false };
    const PRESS: Input = Input { left: false, right: false, jump_held: true, jump_pressed: true };
    const HOLD: Input = Input { left: false, right: false, jump_held: true, jump_pressed: false };

    /// Wide open room, 20 tiles tall, floor along the bottom row.
    fn open_room() -> Tilemap {
        let mut rows = vec![".".repeat(30); 19];
        rows.push("#".repeat(30));
        let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
        Tilemap::from_ascii(&rows)
    }

    fn floor_y(map: &Tilemap) -> f32 {
        (map.height - 1) as f32 * TILE_SIZE - PLAYER_H
    }

    /// A player standing on the floor of `open_room()`.
    fn grounded_player(map: &Tilemap) -> Player {
        let mut p = Player::new(vec2(100.0, floor_y(map)));
        p.update(&NONE, map, &[], DT);
        assert!(p.grounded);
        p
    }

    /// Run a jump: `PRESS` for one tick, then `HOLD` for `hold_ticks`, then release.
    /// Returns the highest point reached (smallest y).
    fn jump_apex(hold_ticks: usize) -> f32 {
        let map = open_room();
        let mut p = grounded_player(&map);
        p.update(&PRESS, &map, &[], DT);
        let mut min_y = p.pos.y;
        for i in 0..200 {
            p.update(if i < hold_ticks { &HOLD } else { &NONE }, &map, &[], DT);
            min_y = min_y.min(p.pos.y);
        }
        assert!(p.grounded);
        min_y
    }

    #[test]
    fn accelerates_to_max_speed_without_overshoot() {
        let map = open_room();
        let mut p = grounded_player(&map);
        for _ in 0..60 {
            p.update(&RIGHT, &map, &[], DT);
            assert!(p.vel.x <= MAX_RUN_SPEED);
        }
        assert_eq!(p.vel.x, MAX_RUN_SPEED);
    }

    #[test]
    fn acceleration_is_gradual() {
        let map = open_room();
        let mut p = grounded_player(&map);
        p.update(&RIGHT, &map, &[], DT);
        assert!(p.vel.x > 0.0 && p.vel.x < MAX_RUN_SPEED);
    }

    #[test]
    fn decelerates_to_exactly_zero() {
        let map = open_room();
        let mut p = grounded_player(&map);
        p.vel.x = MAX_RUN_SPEED;
        for _ in 0..60 {
            p.update(&NONE, &map, &[], DT);
            assert!(p.vel.x >= 0.0, "must not reverse direction while stopping");
        }
        assert_eq!(p.vel.x, 0.0);
    }

    #[test]
    fn stays_grounded_while_standing_still() {
        let map = open_room();
        let mut p = grounded_player(&map);
        for _ in 0..30 {
            p.update(&NONE, &map, &[], DT);
            assert!(p.grounded);
            assert_eq!(p.pos.y, floor_y(&map));
        }
    }

    #[test]
    fn jump_leaves_ground_and_lands() {
        let map = open_room();
        let mut p = grounded_player(&map);
        p.update(&PRESS, &map, &[], DT);
        assert!(p.vel.y < 0.0);
        assert!(!p.grounded);
        for _ in 0..120 {
            p.update(&NONE, &map, &[], DT);
        }
        assert!(p.grounded);
    }

    fn platform(start: Vec2, end: Vec2) -> Platform {
        use crate::platform::PlatformDef;
        Platform::new(&PlatformDef { start, end, size: vec2(48.0, 8.0) })
    }

    #[test]
    fn rides_a_moving_platform() {
        let map = open_room();
        let mut platforms = [platform(vec2(32.0, 160.0), vec2(320.0, 160.0))];
        let mut p = Player::new(vec2(50.0, 160.0 - PLAYER_H));
        // First tick: land on it. Riding starts from the next tick.
        platforms[0].update(DT);
        p.update(&NONE, &map, &platforms, DT);
        let (player_start, platform_start) = (p.pos.x, platforms[0].pos.x);
        for _ in 0..60 {
            platforms[0].update(DT);
            p.update(&NONE, &map, &platforms, DT);
            assert!(p.grounded);
            assert_eq!(p.riding, Some(0));
            assert_eq!(p.pos.y + PLAYER_H, platforms[0].pos.y, "feet stay on the platform");
        }
        let moved = platforms[0].pos.x - platform_start;
        assert!(moved > 30.0);
        assert!((p.pos.x - player_start - moved).abs() < 0.01, "carried the same distance as the platform");
    }

    /// Drop onto a moving platform from just above it, at many start heights and two
    /// fall speeds. Returns how many of the drops landed.
    fn drops_that_land(start: Vec2, end: Vec2) -> (usize, usize) {
        let map = open_room();
        let (mut landed, mut tries) = (0, 0);
        for fall_speed in [30.0, MAX_FALL_SPEED] {
            for step in 0..40 {
                let mut platforms = [platform(start, end)];
                let height_above = step as f32 * 0.1; // 0.0 .. 3.9 px above the top
                let mut p = Player::new(vec2(start.x + 10.0, start.y - PLAYER_H - height_above));
                p.vel.y = fall_speed;
                for _ in 0..10 {
                    platforms[0].update(DT);
                    p.update(&NONE, &map, &platforms, DT);
                }
                tries += 1;
                landed += usize::from(p.riding == Some(0));
            }
        }
        (landed, tries)
    }

    #[test]
    fn lands_on_platforms_moving_up_and_down() {
        let (landed, tries) = drops_that_land(vec2(64.0, 200.0), vec2(64.0, 100.0));
        assert_eq!(landed, tries, "rising platform");
        let (landed, tries) = drops_that_land(vec2(64.0, 100.0), vec2(64.0, 200.0));
        assert_eq!(landed, tries, "sinking platform");
    }

    #[test]
    fn rides_an_elevator_up_and_down_and_can_hop_off_it() {
        let map = open_room();
        let mut platforms = [platform(vec2(64.0, 250.0), vec2(64.0, 150.0))];
        let mut p = Player::new(vec2(74.0, 250.0 - PLAYER_H));
        // Up (100 px at PLATFORM_SPEED), pause, and back down: about 6 seconds.
        for tick in 0..400 {
            platforms[0].update(DT);
            p.update(&NONE, &map, &platforms, DT);
            if tick > 0 {
                assert_eq!(p.riding, Some(0), "fell off on tick {tick}");
                assert_eq!(p.pos.y + PLAYER_H, platforms[0].pos.y);
            }
        }
        // Hop while it's rising: leave it, then land back on it.
        for _ in 0..30 {
            platforms[0].update(DT);
            p.update(&NONE, &map, &platforms, DT);
        }
        platforms[0].update(DT);
        p.update(&PRESS, &map, &platforms, DT);
        assert_eq!(p.riding, None);
        let mut back_on = false;
        for _ in 0..90 {
            platforms[0].update(DT);
            p.update(&HOLD, &map, &platforms, DT);
            back_on |= p.riding == Some(0);
        }
        assert!(back_on, "should land back on the elevator");
    }

    #[test]
    fn a_rising_platform_picks_you_up_even_from_the_edge_of_solid_ground() {
        // Floor on the left half; an elevator level with it on the right, about to rise.
        let mut rows = vec![".".repeat(20); 9];
        rows.push(format!("{}{}", "#".repeat(10), ".".repeat(10)));
        let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
        let map = Tilemap::from_ascii(&rows);
        let floor_top = 9.0 * TILE_SIZE;
        let mut platforms = [platform(vec2(160.0, floor_top), vec2(160.0, floor_top - 64.0))];
        // Standing mostly on the floor, a few pixels over the elevator.
        let mut p = Player::new(vec2(160.0 - PLAYER_W + 4.0, floor_top - PLAYER_H));
        p.update(&NONE, &map, &platforms, DT);
        for _ in 0..60 {
            platforms[0].update(DT);
            p.update(&NONE, &map, &platforms, DT);
        }
        assert!(p.pos.y + PLAYER_H < floor_top - 30.0, "carried up, not left behind on the floor");
        assert_eq!(p.riding, Some(0));
    }

    #[test]
    fn a_rising_platform_cannot_carry_you_into_a_ledge() {
        // An elevator rising flush beside a ledge, with the rider overhanging toward it.
        let mut rows = vec![".".repeat(20); 12];
        rows[4] = format!("{}{}", ".".repeat(13), "#".repeat(7));
        let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
        let map = Tilemap::from_ascii(&rows);
        let mut platforms = [platform(vec2(160.0, 160.0), vec2(160.0, 64.0))];
        let mut p = Player::new(vec2(160.0 + 48.0 - 4.0, 160.0 - PLAYER_H)); // 4 px on the platform
        p.update(&NONE, &map, &platforms, DT);
        for _ in 0..200 {
            platforms[0].update(DT);
            p.update(&NONE, &map, &platforms, DT);
            assert!(!map.overlaps_solid(p.pos, p.size()), "pulled into the ledge at {}", p.pos);
        }
        assert_eq!(p.riding, None, "left behind under the ledge");
    }

    #[test]
    fn jumps_up_through_a_platform_and_lands_on_it() {
        let map = open_room();
        let top = floor_y(&map) + PLAYER_H - 40.0; // 2.5 tiles above the floor
        let platforms = [platform(vec2(80.0, top), vec2(80.0, top))];
        let mut p = grounded_player(&map);
        p.update(&PRESS, &map, &platforms, DT);
        for _ in 0..120 {
            p.update(&HOLD, &map, &platforms, DT);
        }
        assert_eq!(p.riding, Some(0));
        assert_eq!(p.pos.y + PLAYER_H, top);
    }

    #[test]
    fn reports_jump_and_landing_events() {
        let map = open_room();
        let mut p = grounded_player(&map);
        p.update(&PRESS, &map, &[], DT);
        assert!(p.just_jumped);
        p.update(&HOLD, &map, &[], DT);
        assert!(!p.just_jumped, "only on the tick of the jump");
        let mut landing = None;
        for _ in 0..120 {
            p.update(&HOLD, &map, &[], DT);
            if let Some(speed) = p.landed_speed {
                landing = Some(speed);
                break;
            }
        }
        assert!(landing.expect("should have landed") > 100.0);
        p.update(&NONE, &map, &[], DT);
        assert_eq!(p.landed_speed, None, "standing still isn't landing");
    }

    #[test]
    fn faces_last_direction_pressed() {
        let map = open_room();
        let mut p = grounded_player(&map);
        let left = Input { left: true, ..NONE };
        p.update(&left, &map, &[], DT);
        assert_eq!(p.facing, -1.0);
        p.update(&NONE, &map, &[], DT);
        assert_eq!(p.facing, -1.0, "keeps facing when the key is released");
    }

    #[test]
    fn releasing_early_gives_lower_jump() {
        let tap = jump_apex(2);
        let held = jump_apex(200);
        let ground = floor_y(&open_room());
        // y grows downward, so a higher jump has a smaller apex y.
        assert!(held < tap, "held apex {held} should be above tap apex {tap}");
        assert!(ground - tap < (ground - held) * 0.5, "tap should be well under half the full height");
    }

    #[test]
    fn falls_faster_than_it_rises() {
        let map = open_room();
        let mut p = grounded_player(&map);
        p.update(&PRESS, &map, &[], DT);
        let mut rising_ticks = 0;
        while p.vel.y < 0.0 {
            p.update(&HOLD, &map, &[], DT);
            rising_ticks += 1;
        }
        let mut falling_ticks = 0;
        while !p.grounded {
            p.update(&HOLD, &map, &[], DT);
            falling_ticks += 1;
        }
        assert!(falling_ticks < rising_ticks);
    }

    #[test]
    fn ceiling_stops_upward_motion() {
        // Ceiling two tiles above the floor.
        let map = Tilemap::from_ascii(&["#####", ".....", ".....", "#####"]);
        let mut p = Player::new(vec2(20.0, 3.0 * TILE_SIZE - PLAYER_H));
        p.update(&NONE, &map, &[], DT);
        p.update(&PRESS, &map, &[], DT);
        let mut bonked = false;
        for _ in 0..10 {
            p.update(&HOLD, &map, &[], DT);
            if p.contacts.top {
                bonked = true;
                assert_eq!(p.pos.y, TILE_SIZE);
                assert_eq!(p.vel.y, 0.0);
                break;
            }
        }
        assert!(bonked);
    }

    /// A ledge on the left with a long drop below it (falls out of the map, so it never
    /// lands during the test).
    fn ledge_map() -> Tilemap {
        Tilemap::from_ascii(&["..........", "..........", "..........", "..........", "###......."])
    }

    /// Run right off the ledge. Returns the player on the first tick it ends airborne.
    fn walk_off_ledge(map: &Tilemap) -> Player {
        let mut p = Player::new(vec2(4.0, 4.0 * TILE_SIZE - PLAYER_H));
        p.update(&NONE, map, &[], DT);
        assert!(p.grounded);
        for _ in 0..120 {
            p.update(&RIGHT, map, &[], DT);
            if !p.grounded {
                return p;
            }
        }
        panic!("never left the ledge");
    }

    #[test]
    fn coyote_jump_allowed_on_last_coyote_frame() {
        let map = ledge_map();
        let mut p = walk_off_ledge(&map);
        for _ in 0..COYOTE_FRAMES - 1 {
            p.update(&RIGHT, &map, &[], DT);
        }
        p.update(&PRESS, &map, &[], DT); // airborne frame number COYOTE_FRAMES
        assert!(p.vel.y < 0.0, "should have jumped");
    }

    #[test]
    fn coyote_jump_refused_after_window() {
        let map = ledge_map();
        let mut p = walk_off_ledge(&map);
        for _ in 0..COYOTE_FRAMES {
            p.update(&RIGHT, &map, &[], DT);
        }
        p.update(&PRESS, &map, &[], DT); // airborne frame number COYOTE_FRAMES + 1
        assert!(p.vel.y > 0.0, "should still be falling");
    }

    #[test]
    fn no_coyote_jump_after_a_real_jump() {
        let map = open_room();
        let mut p = grounded_player(&map);
        p.update(&PRESS, &map, &[], DT);
        p.update(&NONE, &map, &[], DT);
        let vel_before = p.vel.y;
        p.update(&PRESS, &map, &[], DT);
        assert!(p.vel.y > vel_before, "second press mid-air must not jump again");
    }

    /// Drop from a height, pressing jump on tick `press_tick` (0-based).
    /// Returns (index of the tick on which the player landed, whether a jump happened
    /// on the following tick).
    fn drop_and_press_at(press_tick: Option<usize>) -> (usize, bool) {
        let map = open_room();
        let mut p = Player::new(vec2(100.0, 100.0));
        let mut landed_at = None;
        for tick in 0..200 {
            let input = if Some(tick) == press_tick { PRESS } else { NONE };
            p.update(&input, &map, &[], DT);
            if let Some(landed) = landed_at {
                if tick == landed + 1 {
                    return (landed, p.vel.y < 0.0);
                }
            } else if p.grounded {
                landed_at = Some(tick);
            }
        }
        panic!("never landed");
    }

    #[test]
    fn buffered_jump_fires_on_landing() {
        let (landed, _) = drop_and_press_at(None);
        let n = JUMP_BUFFER_FRAMES as usize;
        // The first tick on the ground is landed + 1. A press N ticks before it is remembered.
        let (_, jumped) = drop_and_press_at(Some(landed + 1 - n));
        assert!(jumped);
    }

    #[test]
    fn jump_pressed_too_early_is_forgotten() {
        let (landed, _) = drop_and_press_at(None);
        let n = JUMP_BUFFER_FRAMES as usize;
        let (_, jumped) = drop_and_press_at(Some(landed - n));
        assert!(!jumped);
    }
}
