//! A walker enemy that patrols back and forth and can be stomped.

use macroquad::math::{vec2, Vec2};

use crate::collision::{boxes_overlap, move_and_collide, Tile, Tilemap};
use crate::player::Player;
use crate::tuning::*;

pub struct Enemy {
    /// Top-left corner of the collision box.
    pub pos: Vec2,
    /// Position at the start of the last physics tick, used to interpolate rendering.
    pub prev_pos: Vec2,
    pub vel: Vec2,
    /// Walking direction: 1.0 = right, -1.0 = left.
    pub dir: f32,
    pub grounded: bool,
    /// `None` while alive. After a stomp, counts down the frames the squashed body stays
    /// visible; the enemy is removed when it reaches 0.
    pub squash_timer: Option<u32>,
}

/// What happened when the player and an enemy met this tick.
#[derive(Debug, PartialEq)]
pub enum PlayerHit {
    None,
    /// Player landed on top: the enemy dies and the player bounces.
    Stomp,
    /// Any other contact: the player gets hurt.
    Hurt,
}

impl Enemy {
    /// Spawn with the bottom-center of the collision box at `feet` (how levels store spawns).
    pub fn spawn_at_feet(feet: Vec2) -> Self {
        let pos = feet - vec2(ENEMY_W / 2.0, ENEMY_H);
        Enemy { pos, prev_pos: pos, vel: Vec2::ZERO, dir: 1.0, grounded: false, squash_timer: None }
    }

    pub fn size(&self) -> Vec2 {
        vec2(ENEMY_W, ENEMY_H)
    }

    pub fn is_alive(&self) -> bool {
        self.squash_timer.is_none()
    }

    /// Should this enemy be deleted from the level?
    pub fn is_gone(&self, map: &Tilemap) -> bool {
        self.squash_timer == Some(0) || self.pos.y > map.pixel_size().y
    }

    pub fn stomp(&mut self) {
        self.squash_timer = Some(ENEMY_SQUASH_FRAMES);
    }

    /// The point checked for ground just ahead of the enemy's front foot.
    pub fn ledge_probe(&self) -> Vec2 {
        let front_x = if self.dir > 0.0 { self.pos.x + ENEMY_W } else { self.pos.x };
        // 1 px ahead of the front edge and 1 px below the feet.
        vec2(front_x + self.dir, self.pos.y + ENEMY_H + 1.0)
    }

    /// Advance one physics tick.
    pub fn update(&mut self, map: &Tilemap, dt: f32) {
        self.prev_pos = self.pos;

        if let Some(t) = &mut self.squash_timer {
            *t = t.saturating_sub(1);
            return;
        }

        // Turn around rather than walk off a ledge or into spikes or lava.
        let probe = self.ledge_probe();
        let tile_at = |p: Vec2| map.tile((p.x / TILE_SIZE).floor() as i32, (p.y / TILE_SIZE).floor() as i32);
        let ground_ahead = tile_at(probe) == Tile::Solid;
        let hazard_ahead = tile_at(vec2(probe.x, self.pos.y + ENEMY_H / 2.0)).is_hazard();
        if self.grounded && (!ground_ahead || hazard_ahead) {
            self.dir = -self.dir;
        }

        self.vel.x = self.dir * ENEMY_SPEED;
        self.vel.y = (self.vel.y + GRAVITY * dt).min(MAX_FALL_SPEED);

        let (new_pos, contacts) = move_and_collide(map, self.pos, self.size(), self.vel * dt);
        self.pos = new_pos;
        if contacts.left || contacts.right {
            self.dir = -self.dir;
        }
        if contacts.bottom {
            self.vel.y = 0.0;
        }
        self.grounded = contacts.bottom;
    }
}

/// Decide whether the player stomped this enemy, got hurt by it, or neither.
///
/// It's a stomp when the player is moving down and, on the *previous* tick, their
/// feet were above the enemy's top (plus a little tolerance). Checking the previous
/// tick matters: by now the boxes already overlap, so the current positions can't
/// tell "landed on it" apart from "walked into its side".
pub fn check_player_hit(player: &Player, enemy: &Enemy) -> PlayerHit {
    if !enemy.is_alive() || !boxes_overlap(player.pos, player.size(), enemy.pos, enemy.size()) {
        return PlayerHit::None;
    }
    let moving_down = player.pos.y > player.prev_pos.y;
    let was_above = player.prev_pos.y + PLAYER_H <= enemy.pos.y + STOMP_TOLERANCE;
    if moving_down && was_above {
        PlayerHit::Stomp
    } else {
        PlayerHit::Hurt
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feet_on_row(tx: f32, floor_row: f32) -> Vec2 {
        vec2(tx * TILE_SIZE + TILE_SIZE / 2.0, floor_row * TILE_SIZE)
    }

    #[test]
    fn reverses_at_walls_and_stays_between_them() {
        let map = Tilemap::from_ascii(&["#......#", "#......#", "########"]);
        let mut e = Enemy::spawn_at_feet(feet_on_row(3.0, 2.0));
        let mut turned_left = false;
        for _ in 0..1000 {
            e.update(&map, DT);
            assert!(e.pos.x >= TILE_SIZE && e.pos.x + ENEMY_W <= 7.0 * TILE_SIZE, "went into a wall");
            turned_left |= e.dir < 0.0;
        }
        assert!(turned_left);
    }

    #[test]
    fn turns_at_ledges_instead_of_falling() {
        // Floating 4-tile platform; falling off would drop out of the map.
        let map = Tilemap::from_ascii(&["........", "........", "..####..", "........"]);
        let mut e = Enemy::spawn_at_feet(feet_on_row(3.0, 2.0));
        let mut dirs_seen = (false, false);
        for _ in 0..2000 {
            e.update(&map, DT);
            assert_eq!(e.pos.y, 2.0 * TILE_SIZE - ENEMY_H, "fell off the platform at {:?}", e.pos);
            if e.dir > 0.0 { dirs_seen.0 = true } else { dirs_seen.1 = true }
        }
        assert!(dirs_seen.0 && dirs_seen.1, "should patrol both ways");
    }

    #[test]
    fn enemies_in_shipped_levels_patrol_without_falling() {
        for level in crate::level::parse_ldtk(crate::level::WORLD_JSON).unwrap() {
            let mut enemies: Vec<Enemy> = level.enemy_spawns.iter().map(|&f| Enemy::spawn_at_feet(f)).collect();
            for e in &mut enemies {
                e.update(&level.map, DT); // settle onto the ground
            }
            let start_y: Vec<f32> = enemies.iter().map(|e| e.pos.y).collect();
            for _ in 0..3000 {
                for e in &mut enemies {
                    e.update(&level.map, DT);
                }
            }
            for (e, y) in enemies.iter().zip(start_y) {
                assert_eq!(e.pos.y, y, "{}: enemy near {:?} left its floor", level.name, e.pos);
            }
        }
    }

    #[test]
    fn turns_before_walking_into_spikes() {
        let map = Tilemap::from_ascii(&["#.....^.", "########"]);
        let mut e = Enemy::spawn_at_feet(feet_on_row(2.0, 1.0));
        for _ in 0..1000 {
            e.update(&map, DT);
            assert!(e.pos.x + ENEMY_W <= 6.0 * TILE_SIZE, "walked into the spikes");
        }
    }

    #[test]
    fn squashed_enemy_is_removed_after_timer() {
        let map = Tilemap::from_ascii(&["....", "####"]);
        let mut e = Enemy::spawn_at_feet(feet_on_row(1.0, 1.0));
        e.stomp();
        for _ in 0..ENEMY_SQUASH_FRAMES {
            assert!(!e.is_gone(&map));
            e.update(&map, DT);
        }
        assert!(e.is_gone(&map));
    }

    /// An enemy standing at (100, 100) top-left, and a player placed relative to it.
    fn enemy_at_100() -> Enemy {
        Enemy::spawn_at_feet(vec2(100.0 + ENEMY_W / 2.0, 100.0 + ENEMY_H))
    }

    fn player_moving(from: Vec2, to: Vec2) -> Player {
        let mut p = Player::new(to);
        p.prev_pos = from;
        p
    }

    #[test]
    fn landing_on_top_is_a_stomp() {
        let e = enemy_at_100();
        // Feet were 2 px above the enemy's top, now 3 px into it.
        let p = player_moving(vec2(101.0, 100.0 - PLAYER_H - 2.0), vec2(101.0, 100.0 - PLAYER_H + 3.0));
        assert_eq!(check_player_hit(&p, &e), PlayerHit::Stomp);
    }

    #[test]
    fn fast_fall_onto_enemy_is_still_a_stomp() {
        let e = enemy_at_100();
        // Moved most of the enemy's height in one tick.
        let p = player_moving(vec2(101.0, 100.0 - PLAYER_H - 1.0), vec2(101.0, 100.0 - PLAYER_H + 10.0));
        assert_eq!(check_player_hit(&p, &e), PlayerHit::Stomp);
    }

    #[test]
    fn walking_into_the_side_hurts() {
        let e = enemy_at_100();
        let y = 100.0 + ENEMY_H - PLAYER_H; // standing on the same floor
        let p = player_moving(vec2(100.0 - PLAYER_W - 1.0, y), vec2(100.0 - PLAYER_W + 2.0, y));
        assert_eq!(check_player_hit(&p, &e), PlayerHit::Hurt);
    }

    #[test]
    fn jumping_up_into_it_from_below_hurts() {
        let e = enemy_at_100();
        let p = player_moving(vec2(101.0, 100.0 + ENEMY_H + 1.0), vec2(101.0, 100.0 + ENEMY_H - 3.0));
        assert_eq!(check_player_hit(&p, &e), PlayerHit::Hurt);
    }

    #[test]
    fn falling_past_its_side_from_above_low_down_hurts() {
        // Feet were already well below the enemy's top: that's side contact, not a stomp.
        let e = enemy_at_100();
        let p = player_moving(vec2(100.0 - PLAYER_W + 1.0, 100.0 - PLAYER_H + 8.0), vec2(100.0 - PLAYER_W + 1.0, 100.0 - PLAYER_H + 10.0));
        assert_eq!(check_player_hit(&p, &e), PlayerHit::Hurt);
    }

    #[test]
    fn touching_edges_is_not_contact() {
        let e = enemy_at_100();
        // Standing exactly on top of it, not moving.
        let on_top = vec2(101.0, 100.0 - PLAYER_H);
        assert_eq!(check_player_hit(&player_moving(on_top, on_top), &e), PlayerHit::None);
        // Exactly flush with its left side.
        let beside = vec2(100.0 - PLAYER_W, 100.0);
        assert_eq!(check_player_hit(&player_moving(beside, beside), &e), PlayerHit::None);
    }

    #[test]
    fn squashed_enemy_is_harmless() {
        let mut e = enemy_at_100();
        e.stomp();
        let p = player_moving(vec2(95.0, 100.0), vec2(101.0, 100.0));
        assert_eq!(check_player_hit(&p, &e), PlayerHit::None);
    }
}
