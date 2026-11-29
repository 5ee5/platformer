//! Enemies:
//! - Walker: patrols back and forth on the ground, turning at walls, ledges and hazards.
//!   Stomp it from above.
//! - Spiky: walks like a walker, but has spikes on its back: stomping it hurts you, so
//!   jump over it instead.
//! - Flyer: floats back and forth between two points, ignoring gravity and walls (its
//!   path is set in the level). Stomp it from above.

use macroquad::math::{vec2, Vec2};

use crate::collision::{boxes_overlap, move_and_collide, Tile, Tilemap};
use crate::player::Player;
use crate::tuning::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EnemyKind {
    Walker,
    Spiky,
    Flyer,
}

/// How a level describes a flyer: the centers of the two ends of its path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlyerDef {
    pub start: Vec2,
    pub end: Vec2,
}

pub struct Enemy {
    pub kind: EnemyKind,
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
    /// Flyers only: top-left positions at the two ends of the path, and which end it's
    /// heading for.
    path: Option<(Vec2, Vec2)>,
    heading_to_end: bool,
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
    /// A walker with the bottom-center of its box at `feet` (how levels store spawns).
    pub fn spawn_at_feet(feet: Vec2) -> Self {
        Enemy::walking(EnemyKind::Walker, feet)
    }

    pub fn spawn_spiky(feet: Vec2) -> Self {
        Enemy::walking(EnemyKind::Spiky, feet)
    }

    fn walking(kind: EnemyKind, feet: Vec2) -> Self {
        let pos = feet - vec2(ENEMY_W / 2.0, ENEMY_H);
        Enemy { kind, pos, prev_pos: pos, vel: Vec2::ZERO, dir: 1.0, grounded: false, squash_timer: None, path: None, heading_to_end: true }
    }

    pub fn spawn_flyer(def: &FlyerDef) -> Self {
        let half = vec2(FLYER_W, FLYER_H) / 2.0;
        let (start, end) = (def.start - half, def.end - half);
        let dir = if end.x < start.x { -1.0 } else { 1.0 };
        Enemy {
            kind: EnemyKind::Flyer,
            pos: start,
            prev_pos: start,
            vel: Vec2::ZERO,
            dir,
            grounded: false,
            squash_timer: None,
            path: Some((start, end)),
            heading_to_end: true,
        }
    }

    pub fn size(&self) -> Vec2 {
        match self.kind {
            EnemyKind::Flyer => vec2(FLYER_W, FLYER_H),
            EnemyKind::Walker | EnemyKind::Spiky => vec2(ENEMY_W, ENEMY_H),
        }
    }

    pub fn is_alive(&self) -> bool {
        self.squash_timer.is_none()
    }

    /// Can it be stomped? (Spikies hurt whoever lands on them.)
    pub fn is_stompable(&self) -> bool {
        self.kind != EnemyKind::Spiky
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
        match self.kind {
            EnemyKind::Flyer => self.fly(dt),
            EnemyKind::Walker | EnemyKind::Spiky => self.walk(map, dt),
        }
    }

    /// Glide toward the current end of the path, then turn back.
    fn fly(&mut self, dt: f32) {
        let Some((start, end)) = self.path else { return };
        let target = if self.heading_to_end { end } else { start };
        let to_target = target - self.pos;
        let step = FLYER_SPEED * dt;
        if to_target.length() <= step {
            self.pos = target;
            self.heading_to_end = !self.heading_to_end;
        } else {
            self.pos += to_target.normalize() * step;
        }
        if to_target.x != 0.0 {
            self.dir = to_target.x.signum();
        }
    }

    fn walk(&mut self, map: &Tilemap, dt: f32) {
        // Turn around rather than walk off a ledge or into spikes or lava.
        let probe = self.ledge_probe();
        let tile_at = |p: Vec2| map.tile((p.x / TILE_SIZE).floor() as i32, (p.y / TILE_SIZE).floor() as i32);
        let ground_ahead = tile_at(probe) == Tile::Solid;
        let hazard_ahead = tile_at(vec2(probe.x, self.pos.y + ENEMY_H / 2.0)).is_hazard();
        if self.grounded && (!ground_ahead || hazard_ahead) {
            self.dir = -self.dir;
        }

        let speed = if self.kind == EnemyKind::Spiky { SPIKY_SPEED } else { ENEMY_SPEED };
        self.vel.x = self.dir * speed;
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
    if !enemy.is_stompable() {
        return PlayerHit::Hurt;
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
            let walkers = level.enemy_spawns.iter().map(|&f| Enemy::spawn_at_feet(f));
            let spikies = level.spiky_spawns.iter().map(|&f| Enemy::spawn_spiky(f));
            let mut enemies: Vec<Enemy> = walkers.chain(spikies).collect();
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

    /// You can't stomp a spiky, so you have to be able to jump over it: wherever one
    /// patrols in the shipped levels, there must be at least 4 tiles of open space above
    /// it (a low tunnel with a spiky in it would be impossible to get through).
    #[test]
    fn spikies_in_shipped_levels_have_room_to_be_jumped() {
        const HEADROOM_TILES: i32 = 4;
        for level in crate::level::parse_ldtk(crate::level::WORLD_JSON).unwrap() {
            for &feet in &level.spiky_spawns {
                let mut e = Enemy::spawn_spiky(feet);
                let (mut left, mut right) = (e.pos.x, e.pos.x + ENEMY_W);
                for _ in 0..3000 {
                    e.update(&level.map, DT);
                    left = left.min(e.pos.x);
                    right = right.max(e.pos.x + ENEMY_W);
                }
                let tile = |p: f32| (p / TILE_SIZE).floor() as i32;
                let floor_row = tile(feet.y);
                for tx in tile(left)..=tile(right - 0.01) {
                    for ty in floor_row - HEADROOM_TILES..floor_row {
                        assert_eq!(
                            level.map.tile(tx, ty),
                            Tile::Empty,
                            "{}: the spiky starting at {feet} patrols under tile ({tx}, {ty}): no room to jump it",
                            level.name
                        );
                    }
                }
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
    fn landing_on_a_spiky_hurts() {
        let e = Enemy::spawn_spiky(vec2(100.0 + ENEMY_W / 2.0, 100.0 + ENEMY_H));
        let p = player_moving(vec2(101.0, 100.0 - PLAYER_H - 2.0), vec2(101.0, 100.0 - PLAYER_H + 3.0));
        assert_eq!(check_player_hit(&p, &e), PlayerHit::Hurt);
    }

    #[test]
    fn spiky_patrols_like_a_walker_but_slower() {
        let map = Tilemap::from_ascii(&["#......#", "#......#", "########"]);
        let mut walker = Enemy::spawn_at_feet(feet_on_row(3.0, 2.0));
        let mut spiky = Enemy::spawn_spiky(feet_on_row(3.0, 2.0));
        for _ in 0..10 {
            walker.update(&map, DT);
            spiky.update(&map, DT);
        }
        assert!(spiky.pos.x > feet_on_row(3.0, 2.0).x - ENEMY_W / 2.0, "walks");
        assert!(spiky.pos.x < walker.pos.x, "more slowly");
        for _ in 0..2000 {
            spiky.update(&map, DT);
            assert!(spiky.pos.x >= TILE_SIZE && spiky.pos.x + ENEMY_W <= 7.0 * TILE_SIZE);
        }
    }

    #[test]
    fn flyer_goes_back_and_forth_along_its_path_ignoring_walls() {
        // A wall across the path: flyers pass straight through.
        let map = Tilemap::from_ascii(&["....#....", "....#....", "....#...."]);
        let def = FlyerDef { start: vec2(20.0, 24.0), end: vec2(120.0, 24.0) };
        let mut f = Enemy::spawn_flyer(&def);
        let center_x = |e: &Enemy| e.pos.x + FLYER_W / 2.0;
        let (mut min_x, mut max_x) = (center_x(&f), center_x(&f));
        for _ in 0..600 {
            f.update(&map, DT);
            assert_eq!(f.pos.y + FLYER_H / 2.0, 24.0, "no gravity");
            min_x = min_x.min(center_x(&f));
            max_x = max_x.max(center_x(&f));
        }
        assert_eq!((min_x, max_x), (20.0, 120.0), "covers the whole path and no further");
    }

    #[test]
    fn flyer_can_be_stomped() {
        let f = Enemy::spawn_flyer(&FlyerDef { start: vec2(107.0, 105.0), end: vec2(107.0, 105.0) });
        let p = player_moving(vec2(101.0, 100.0 - PLAYER_H - 2.0), vec2(101.0, 100.0 - PLAYER_H + 3.0));
        assert_eq!(check_player_hit(&p, &f), PlayerHit::Stomp);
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
