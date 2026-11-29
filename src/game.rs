//! Game state and the per-tick simulation. No drawing or input reading here, so tests
//! can drive it directly.

use macroquad::math::{vec2, Vec2};

use crate::camera::FollowCamera;
use crate::effects::Effects;
use crate::enemy::{check_player_hit, Enemy, PlayerHit};
use crate::input::Input;
use crate::level::Level;
use crate::player::Player;
use crate::tuning::*;

pub const VIEW_SIZE: Vec2 = Vec2::new(VIEW_WIDTH, VIEW_HEIGHT);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    Playing,
    /// The player died. The world freezes and the screen fades out, then the level
    /// restarts when this reaches 0.
    Dying { frames_left: u32 },
}

/// The level plus everything that moves in it.
pub struct Game {
    pub level: Level,
    pub player: Player,
    pub enemies: Vec<Enemy>,
    pub camera: FollowCamera,
    pub fx: Effects,
    pub phase: Phase,
    /// Frames left in a hitstop freeze (see HITSTOP_FRAMES).
    pub hitstop: u32,
    /// Black overlay strength: 0 = fully visible, 1 = black.
    pub fade: f32,
    /// How many times the level restarted (died or fell out). Shown in the debug overlay.
    pub restarts: u32,
}

impl Game {
    pub fn new(level: Level) -> Self {
        let (player, enemies, camera) = Game::spawn(&level);
        Game {
            level,
            player,
            enemies,
            camera,
            fx: Effects::new(),
            phase: Phase::Playing,
            hitstop: 0,
            fade: 1.0, // fade in from black when a level starts
            restarts: 0,
        }
    }

    /// Fresh player, enemies and camera at the level's spawn points. The camera snaps
    /// to the player rather than panning all the way back across the level.
    fn spawn(level: &Level) -> (Player, Vec<Enemy>, FollowCamera) {
        let player = Player::spawn_at_feet(level.player_spawn);
        let enemies = level.enemy_spawns.iter().map(|&feet| Enemy::spawn_at_feet(feet)).collect();
        let camera = FollowCamera::new(player.center(), VIEW_SIZE, level.map.pixel_size());
        (player, enemies, camera)
    }

    fn restart(&mut self) {
        (self.player, self.enemies, self.camera) = Game::spawn(&self.level);
        self.fx.clear();
        self.phase = Phase::Playing;
        self.restarts += 1;
    }

    /// Start the death sequence. `burst` = show the player exploding (skipped when
    /// they fell off the bottom of the screen, where you couldn't see it anyway).
    fn die(&mut self, burst: bool) {
        let frames_left = if burst { DEATH_FRAMES } else { FADE_FRAMES };
        self.phase = Phase::Dying { frames_left };
        if burst {
            self.fx.on_death(self.player.center());
        }
    }

    /// When things don't move this tick, make their "previous" position match the
    /// current one. Otherwise rendering would keep interpolating between two stale
    /// positions and the frozen picture would jitter.
    fn hold_still(&mut self) {
        self.player.prev_pos = self.player.pos;
        for e in &mut self.enemies {
            e.prev_pos = e.pos;
        }
        self.camera.prev_center = self.camera.center;
    }

    pub fn step(&mut self, input: &Input) {
        self.fx.update();

        if self.hitstop > 0 {
            self.hitstop -= 1;
            self.hold_still();
            return;
        }

        if let Phase::Dying { frames_left } = self.phase {
            self.hold_still();
            if frames_left <= FADE_FRAMES {
                self.fade = 1.0 - frames_left as f32 / FADE_FRAMES as f32;
            }
            if frames_left == 0 {
                self.restart();
            } else {
                self.phase = Phase::Dying { frames_left: frames_left - 1 };
            }
            return;
        }

        self.fade = (self.fade - 1.0 / FADE_FRAMES as f32).max(0.0);

        let map = &self.level.map;
        self.player.update(input, map, DT);
        spawn_player_effects(&self.player, &mut self.fx);

        for enemy in &mut self.enemies {
            enemy.update(map, DT);
        }
        self.enemies.retain(|e| !e.is_gone(map));

        let mut hurt = false;
        for enemy in &mut self.enemies {
            match check_player_hit(&self.player, enemy) {
                PlayerHit::Stomp => {
                    enemy.stomp();
                    self.player.bounce();
                    self.fx.on_stomp(enemy.pos + enemy.size() / 2.0);
                    self.hitstop = HITSTOP_FRAMES;
                }
                PlayerHit::Hurt => hurt = true,
                PlayerHit::None => {}
            }
        }

        if hurt {
            self.die(true);
            return;
        }
        if self.player.pos.y > map.pixel_size().y {
            self.die(false);
            return;
        }

        self.camera.update(self.player.center(), VIEW_SIZE, map.pixel_size());
    }

}

/// Turn what the player did this tick (jumped, landed, skidded) into visual effects.
fn spawn_player_effects(p: &Player, fx: &mut Effects) {
    let feet = vec2(p.center().x, p.pos.y + PLAYER_H);
    if p.just_jumped {
        fx.on_jump(feet);
    }
    if let Some(speed) = p.landed_speed {
        fx.on_land(feet, speed);
    }
    if p.skidding {
        fx.on_skid(feet, p.vel.x.signum());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level;

    const IDLE: Input = Input { left: false, right: false, jump_held: false, jump_pressed: false };

    fn shipped_game() -> Game {
        Game::new(level::parse_ldtk(include_str!("../assets/levels/test.ldtk")).unwrap())
    }

    /// Index of the enemy closest to tile column `tx`.
    fn enemy_near_column(game: &Game, tx: f32) -> usize {
        let x = tx * TILE_SIZE;
        (0..game.enemies.len())
            .min_by(|&a, &b| {
                let da = (game.enemies[a].pos.x - x).abs();
                let db = (game.enemies[b].pos.x - x).abs();
                da.total_cmp(&db)
            })
            .unwrap()
    }

    /// Step until `done` returns true, or panic after `max_ticks`.
    fn step_until(game: &mut Game, max_ticks: u32, done: impl Fn(&Game) -> bool) {
        for _ in 0..max_ticks {
            game.step(&IDLE);
            if done(game) {
                return;
            }
        }
        panic!("condition not reached in {max_ticks} ticks");
    }

    fn put_player(game: &mut Game, pos: Vec2) {
        game.player.pos = pos;
        game.player.prev_pos = pos;
    }

    #[test]
    fn standing_still_at_spawn_is_safe() {
        let mut game = shipped_game();
        for _ in 0..3000 {
            game.step(&IDLE);
        }
        assert_eq!(game.restarts, 0);
        assert_eq!(game.phase, Phase::Playing);
    }

    #[test]
    fn dropping_onto_an_enemy_stomps_it_and_bounces() {
        let mut game = shipped_game();
        // The enemy on the island between the two gaps. Hover the player above it.
        let i = enemy_near_column(&game, 13.0);
        let target = game.enemies[i].pos;
        put_player(&mut game, target + vec2((ENEMY_W - PLAYER_W) / 2.0, -PLAYER_H - 20.0));

        step_until(&mut game, 60, |g| !g.enemies[i].is_alive());
        assert_eq!(game.player.vel.y, -STOMP_BOUNCE_SPEED, "player should bounce");
        assert_eq!(game.hitstop, HITSTOP_FRAMES);
        assert!(!game.fx.particles.is_empty(), "stomp should burst");

        // Hitstop: nothing moves for HITSTOP_FRAMES ticks.
        let frozen_at = game.player.pos;
        for _ in 0..HITSTOP_FRAMES {
            game.step(&IDLE);
            assert_eq!(game.player.pos, frozen_at);
            assert_eq!(game.player.prev_pos, frozen_at, "no interpolation jitter while frozen");
        }
        game.step(&IDLE);
        assert_ne!(game.player.pos, frozen_at, "moves again after the hitstop");

        for _ in 0..=ENEMY_SQUASH_FRAMES {
            game.step(&IDLE);
        }
        assert_eq!(game.enemies.len(), game.level.enemy_spawns.len() - 1, "squashed enemy is removed");
        assert_eq!(game.phase, Phase::Playing, "a stomp must not hurt the player");
    }

    #[test]
    fn walking_into_an_enemy_plays_death_then_restarts() {
        let mut game = shipped_game();
        game.enemies.pop(); // pretend one was already stomped; a restart must bring it back
        let i = enemy_near_column(&game, 13.0);
        let enemy = &game.enemies[i];
        // Stand on the same floor, just ahead of it (it starts out walking right).
        let pos = vec2(enemy.pos.x + ENEMY_W + 2.0, enemy.pos.y + ENEMY_H - PLAYER_H);
        put_player(&mut game, pos);

        step_until(&mut game, 60, |g| g.phase != Phase::Playing);
        assert!(!game.fx.particles.is_empty(), "death should burst");
        assert_eq!(game.restarts, 0, "restart waits for the death animation");

        step_until(&mut game, DEATH_FRAMES + 5, |g| g.restarts == 1);
        assert_eq!(game.fade, 1.0, "fully black at the moment of restart");
        assert_eq!(game.player.pos, Player::spawn_at_feet(game.level.player_spawn).pos);
        assert_eq!(game.enemies.len(), game.level.enemy_spawns.len(), "enemies are restored");

        step_until(&mut game, FADE_FRAMES + 1, |g| g.fade == 0.0);
    }

    #[test]
    fn falling_out_of_the_level_restarts() {
        let mut game = shipped_game();
        // Above the first gap (tiles 10-11).
        put_player(&mut game, vec2(10.0 * TILE_SIZE + 2.0, 12.0 * TILE_SIZE));
        step_until(&mut game, 60, |g| g.phase != Phase::Playing);
        // Off-screen already, so it goes straight to the fade.
        step_until(&mut game, FADE_FRAMES + 2, |g| g.restarts == 1);
    }

    #[test]
    fn new_game_fades_in() {
        let mut game = shipped_game();
        assert_eq!(game.fade, 1.0);
        step_until(&mut game, FADE_FRAMES + 1, |g| g.fade == 0.0);
    }
}
