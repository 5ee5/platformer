//! Game state and the per-tick simulation. No drawing or input reading here, so tests
//! can drive it directly.

use macroquad::math::{vec2, Vec2};

use crate::camera::FollowCamera;
use crate::collision::boxes_overlap;
use crate::effects::Effects;
use crate::enemy::{check_player_hit, Enemy, PlayerHit};
use crate::input::Input;
use crate::level::{box_at_feet, Level};
use crate::platform::Platform;
use crate::player::Player;
use crate::tuning::*;

pub const VIEW_SIZE: Vec2 = Vec2::new(VIEW_WIDTH, VIEW_HEIGHT);
pub const EXIT_SIZE: Vec2 = Vec2::new(EXIT_W, EXIT_H);
pub const CHECKPOINT_SIZE: Vec2 = Vec2::new(CHECKPOINT_W, CHECKPOINT_H);
pub const COIN_BOX: Vec2 = Vec2::new(COIN_SIZE, COIN_SIZE);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    /// The start screen: pick a level with left/right, jump to play it. The selected
    /// level is shown behind the title, with the camera drifting across it.
    Title { selected: usize },
    Playing,
    /// The player died. The world freezes and the screen fades out, then the player
    /// respawns when this reaches 0.
    Dying { frames_left: u32 },
    /// Reached the exit. The world freezes and fades out, then the next level starts.
    LevelComplete { frames_left: u32 },
    /// Finished the last level. Press jump to go back to the start screen.
    Won,
}

/// Things that happened during a tick that the outside world might care about: main.rs
/// plays sounds for them and updates the save file. The game itself never reads these.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GameEvent {
    Jump,
    /// A landing hard enough to kick up dust.
    Land,
    Coin,
    Stomp,
    /// Hit by something, or fell out of the level.
    Death,
    Checkpoint,
    /// Touched the exit of level `level_index` with `coins` collected.
    LevelComplete { level_index: usize, coins: u32 },
    /// Finished the last level.
    Won,
    /// Start screen: the selection moved, or a level was started.
    MenuMove,
    MenuStart,
}

pub struct Game {
    pub levels: Vec<Level>,
    pub level_index: usize,

    pub player: Player,
    pub enemies: Vec<Enemy>,
    pub platforms: Vec<Platform>,
    pub camera: FollowCamera,
    pub fx: Effects,
    pub phase: Phase,
    /// Frames left in a hitstop freeze (see HITSTOP_FRAMES).
    pub hitstop: u32,
    /// Black overlay strength: 0 = fully visible, 1 = black.
    pub fade: f32,
    /// Frames left to show the level name.
    pub title_frames: u32,

    /// Where dying puts you back (feet position): the level start, or the last
    /// checkpoint touched.
    pub respawn_feet: Vec2,
    pub active_checkpoint: Option<usize>,
    /// One entry per coin in the current level. Collected coins stay collected when you
    /// die, so a hard jump doesn't have to be repeated just for the coin.
    pub coins_taken: Vec<bool>,
    /// Coins collected in finished levels, and how many those levels had in total.
    pub coins_banked: u32,
    pub coins_banked_possible: u32,
    /// How many times the player respawned. Shown in the debug overlay.
    pub restarts: u32,
    /// Start screen: frames until holding left/right moves the selection again.
    pub menu_cooldown: u32,
    /// What happened during the last `step` (see GameEvent).
    pub events: Vec<GameEvent>,
}

impl Game {
    /// Start playing level 1 straight away (no start screen). Used by tests.
    #[cfg(test)]
    pub fn new(levels: Vec<Level>) -> Self {
        Game::starting_at(levels, 0)
    }

    /// Open on the start screen with level `selected` picked.
    pub fn with_title_screen(levels: Vec<Level>, selected: usize) -> Self {
        let mut game = Game::starting_at(levels, selected);
        game.show_title(game.level_index);
        game
    }

    /// Go to the start screen, previewing level `selected`.
    pub fn show_title(&mut self, selected: usize) {
        self.start_level(selected);
        self.title_frames = 0;
        self.phase = Phase::Title { selected: self.level_index };
    }

    /// Start on a particular level (clamped to the last one).
    pub fn starting_at(levels: Vec<Level>, index: usize) -> Self {
        assert!(!levels.is_empty(), "need at least one level");
        let index = index.min(levels.len() - 1);
        // Placeholder values; start_level fills everything in.
        let mut game = Game {
            levels,
            level_index: 0,
            player: Player::new(Vec2::ZERO),
            enemies: Vec::new(),
            platforms: Vec::new(),
            camera: FollowCamera::new(Vec2::ZERO, VIEW_SIZE, VIEW_SIZE),
            fx: Effects::new(),
            phase: Phase::Playing,
            hitstop: 0,
            fade: 1.0,
            title_frames: 0,
            respawn_feet: Vec2::ZERO,
            active_checkpoint: None,
            coins_taken: Vec::new(),
            coins_banked: 0,
            coins_banked_possible: 0,
            restarts: 0,
            menu_cooldown: 0,
            events: Vec::new(),
        };
        game.start_level(index);
        game
    }

    pub fn level(&self) -> &Level {
        &self.levels[self.level_index]
    }

    pub fn is_last_level(&self) -> bool {
        self.level_index + 1 == self.levels.len()
    }

    /// Coins collected so far in the current level.
    pub fn coins_collected(&self) -> u32 {
        self.coins_taken.iter().filter(|&&taken| taken).count() as u32
    }

    /// Begin a level from scratch: from its start, all coins back, faded in from black.
    pub fn start_level(&mut self, index: usize) {
        self.level_index = index;
        self.respawn_feet = self.level().player_spawn;
        self.active_checkpoint = None;
        self.coins_taken = vec![false; self.level().coins.len()];
        self.title_frames = LEVEL_TITLE_FRAMES;
        self.fade = 1.0;
        self.respawn();
    }

    /// Put the player at the respawn point, and enemies and platforms back where the
    /// level starts them. The camera snaps rather than panning across the level.
    fn respawn(&mut self) {
        let level = &self.levels[self.level_index];
        self.player = Player::spawn_at_feet(self.respawn_feet);
        let walkers = level.enemy_spawns.iter().map(|&feet| Enemy::spawn_at_feet(feet));
        let spikies = level.spiky_spawns.iter().map(|&feet| Enemy::spawn_spiky(feet));
        let flyers = level.flyers.iter().map(Enemy::spawn_flyer);
        self.enemies = walkers.chain(spikies).chain(flyers).collect();
        self.platforms = level.platforms.iter().map(Platform::new).collect();
        self.camera = FollowCamera::new(self.player.center(), VIEW_SIZE, level.map.pixel_size());
        self.fx.clear();
        self.phase = Phase::Playing;
        self.hitstop = 0;
    }

    /// Start the death sequence. `burst` = show the player exploding (skipped when
    /// they fell off the bottom of the screen, where you couldn't see it anyway).
    fn die(&mut self, burst: bool) {
        let frames_left = if burst { DEATH_FRAMES } else { FADE_FRAMES };
        self.phase = Phase::Dying { frames_left };
        self.events.push(GameEvent::Death);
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
        for p in &mut self.platforms {
            p.prev_pos = p.pos;
        }
        self.camera.prev_center = self.camera.center;
    }

    /// Fade to black over the last FADE_FRAMES of a countdown.
    fn fade_out(&mut self, frames_left: u32) {
        if frames_left <= FADE_FRAMES {
            self.fade = 1.0 - frames_left as f32 / FADE_FRAMES as f32;
        }
    }

    pub fn step(&mut self, input: &Input) {
        self.events.clear();
        self.fx.update();

        if self.hitstop > 0 {
            self.hitstop -= 1;
            self.hold_still();
            return;
        }

        match self.phase {
            Phase::Title { selected } => {
                self.step_title_screen(input, selected);
                return;
            }
            Phase::Playing => {}
            Phase::Dying { frames_left } => {
                self.hold_still();
                self.fade_out(frames_left);
                if frames_left == 0 {
                    self.respawn();
                    self.restarts += 1;
                } else {
                    self.phase = Phase::Dying { frames_left: frames_left - 1 };
                }
                return;
            }
            Phase::LevelComplete { frames_left } => {
                self.hold_still();
                self.fade_out(frames_left);
                if frames_left == 0 {
                    self.coins_banked += self.coins_collected();
                    self.coins_banked_possible += self.coins_taken.len() as u32;
                    if self.is_last_level() {
                        self.phase = Phase::Won;
                        self.events.push(GameEvent::Won);
                    } else {
                        self.start_level(self.level_index + 1);
                    }
                } else {
                    self.phase = Phase::LevelComplete { frames_left: frames_left - 1 };
                }
                return;
            }
            Phase::Won => {
                self.hold_still();
                if input.jump_pressed {
                    self.show_title(0);
                }
                return;
            }
        }

        self.fade = (self.fade - 1.0 / FADE_FRAMES as f32).max(0.0);
        self.title_frames = self.title_frames.saturating_sub(1);

        let level = &self.levels[self.level_index];
        let level_size = level.map.pixel_size();

        // Platforms move first, so the player can ride along with this tick's movement.
        for p in &mut self.platforms {
            p.update(DT);
        }
        self.player.update(input, &level.map, &self.platforms, DT);
        spawn_player_effects(&self.player, &mut self.fx, &mut self.events);

        for enemy in &mut self.enemies {
            enemy.update(&level.map, DT);
        }
        self.enemies.retain(|e| !e.is_gone(&level.map));

        let (pos, size) = (self.player.pos, self.player.size());

        for (i, &coin) in level.coins.iter().enumerate() {
            if !self.coins_taken[i] && boxes_overlap(pos, size, coin - COIN_BOX / 2.0, COIN_BOX) {
                self.coins_taken[i] = true;
                self.fx.on_coin(coin);
                self.events.push(GameEvent::Coin);
            }
        }

        for (i, &flag) in level.checkpoints.iter().enumerate() {
            let touching = boxes_overlap(pos, size, box_at_feet(flag, CHECKPOINT_SIZE), CHECKPOINT_SIZE);
            if touching && self.active_checkpoint != Some(i) {
                self.active_checkpoint = Some(i);
                self.respawn_feet = flag;
                self.fx.on_checkpoint(flag);
                self.events.push(GameEvent::Checkpoint);
            }
        }

        if boxes_overlap(pos, size, box_at_feet(level.exit, EXIT_SIZE), EXIT_SIZE) {
            self.phase = Phase::LevelComplete { frames_left: LEVEL_COMPLETE_FRAMES };
            self.fx.on_exit(level.exit - vec2(0.0, EXIT_H / 2.0));
            let coins = self.coins_collected();
            self.events.push(GameEvent::LevelComplete { level_index: self.level_index, coins });
            return;
        }

        let mut hurt = level.map.touches_hazard(pos, size);
        for enemy in &mut self.enemies {
            match check_player_hit(&self.player, enemy) {
                PlayerHit::Stomp => {
                    enemy.stomp();
                    self.player.bounce();
                    self.fx.on_stomp(enemy.pos + enemy.size() / 2.0);
                    self.events.push(GameEvent::Stomp);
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
        if self.player.pos.y > level_size.y {
            self.die(false);
            return;
        }

        self.camera.update(self.player.center(), VIEW_SIZE, level_size);
    }
}

impl Game {
    fn step_title_screen(&mut self, input: &Input, selected: usize) {
        self.fade = (self.fade - 1.0 / FADE_FRAMES as f32).max(0.0);

        if input.jump_pressed {
            // A fresh run: the win screen totals start from here.
            self.coins_banked = 0;
            self.coins_banked_possible = 0;
            self.start_level(selected);
            self.events.push(GameEvent::MenuStart);
            return;
        }

        // Left/right moves the selection once per press, then repeats while held.
        let dir = input.move_dir();
        if dir == 0.0 {
            self.menu_cooldown = 0;
        } else if self.menu_cooldown > 0 {
            self.menu_cooldown -= 1;
        } else {
            let last = self.levels.len() as i32 - 1;
            let new = (selected as i32 + dir as i32).clamp(0, last) as usize;
            if new != selected {
                self.show_title(new);
                self.events.push(GameEvent::MenuMove);
            }
            self.menu_cooldown = MENU_REPEAT_FRAMES;
        }

        // Behind the title, the level carries on without the player: platforms and
        // enemies move, and the camera drifts slowly back and forth across it.
        let level = &self.levels[self.level_index];
        for p in &mut self.platforms {
            p.update(DT);
        }
        for enemy in &mut self.enemies {
            enemy.update(&level.map, DT);
        }
        self.enemies.retain(|e| !e.is_gone(&level.map));
        let t = self.fx.tick as f32 * DT * TITLE_PAN_SPEED;
        let size = level.map.pixel_size();
        // A slow sweep across the whole level; clamping keeps the view inside it.
        let target = vec2(size.x * (0.5 - 0.5 * t.cos()), size.y * (0.5 + 0.25 * (t * 0.7).sin()));
        self.camera.update(target, VIEW_SIZE, size);
    }
}

/// Turn what the player did this tick (jumped, landed, skidded) into visual effects
/// and events.
fn spawn_player_effects(p: &Player, fx: &mut Effects, events: &mut Vec<GameEvent>) {
    let feet = vec2(p.center().x, p.pos.y + PLAYER_H);
    if p.just_jumped {
        fx.on_jump(feet);
        events.push(GameEvent::Jump);
    }
    if let Some(speed) = p.landed_speed {
        fx.on_land(feet, speed);
        if speed >= LAND_EFFECT_MIN_SPEED {
            events.push(GameEvent::Land);
        }
    }
    if p.skidding {
        fx.on_skid(feet, p.vel.x.signum());
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::collision::Tilemap;
    use crate::level;

    pub const IDLE: Input = Input { left: false, right: false, jump_held: false, jump_pressed: false };
    const PRESS: Input = Input { left: false, right: false, jump_held: true, jump_pressed: true };

    /// A level from ASCII art. Tiles: '#' solid, '^' spikes, '~' lava. Objects (each in
    /// an empty cell): 'P' player start, 'E' enemy, 'S' spiky enemy, 'X' exit and 'C'
    /// checkpoint (standing on the cell's floor), 'o' coin (cell center).
    pub fn level_from_ascii(rows: &[&str]) -> Level {
        let mut level = Level {
            name: "Test".to_owned(),
            map: Tilemap::from_ascii(rows),
            player_spawn: Vec2::ZERO,
            enemy_spawns: Vec::new(),
            spiky_spawns: Vec::new(),
            flyers: Vec::new(),
            exit: Vec2::ZERO,
            checkpoints: Vec::new(),
            coins: Vec::new(),
            platforms: Vec::new(),
        };
        for (ty, row) in rows.iter().enumerate() {
            for (tx, c) in row.chars().enumerate() {
                let feet = vec2((tx as f32 + 0.5) * TILE_SIZE, (ty as f32 + 1.0) * TILE_SIZE);
                match c {
                    'P' => level.player_spawn = feet,
                    'E' => level.enemy_spawns.push(feet),
                    'S' => level.spiky_spawns.push(feet),
                    'X' => level.exit = feet,
                    'C' => level.checkpoints.push(feet),
                    'o' => level.coins.push(feet - vec2(0.0, TILE_SIZE / 2.0)),
                    _ => {}
                }
            }
        }
        level
    }

    fn step_until(game: &mut Game, max_ticks: u32, input: &Input, done: impl Fn(&Game) -> bool) {
        for _ in 0..max_ticks {
            game.step(input);
            if done(game) {
                return;
            }
        }
        panic!("condition not reached in {max_ticks} ticks (phase {:?})", game.phase);
    }

    fn put_player(game: &mut Game, pos: Vec2) {
        game.player.pos = pos;
        game.player.prev_pos = pos;
    }

    fn run(right: bool) -> Input {
        Input { right, left: !right, ..IDLE }
    }

    #[test]
    fn standing_still_at_spawn_is_safe_in_every_shipped_level() {
        let levels = level::parse_ldtk(level::WORLD_JSON).unwrap();
        for i in 0..levels.len() {
            let mut game = Game::starting_at(level::parse_ldtk(level::WORLD_JSON).unwrap(), i);
            for _ in 0..3000 {
                game.step(&IDLE);
            }
            assert_eq!(game.restarts, 0, "{}: died while standing at the start", game.level().name);
            assert_eq!(game.phase, Phase::Playing);
        }
    }

    #[test]
    fn dropping_onto_an_enemy_stomps_it_and_bounces() {
        let mut game = Game::new(vec![level_from_ascii(&[
            "#..........#",
            "#.P....E..X#",
            "############",
        ])]);
        let target = game.enemies[0].pos;
        put_player(&mut game, target + vec2((ENEMY_W - PLAYER_W) / 2.0, -PLAYER_H - 20.0));

        step_until(&mut game, 60, &IDLE, |g| !g.enemies[0].is_alive());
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
        assert!(game.enemies.is_empty(), "squashed enemy is removed");
        assert_eq!(game.phase, Phase::Playing, "a stomp must not hurt the player");
    }

    #[test]
    fn walking_into_an_enemy_plays_death_then_respawns() {
        let mut game = Game::new(vec![level_from_ascii(&[
            "#..........#",
            "#P....E...X#",
            "############",
        ])]);
        let spawn = game.player.pos;
        step_until(&mut game, 120, &run(true), |g| g.phase != Phase::Playing);
        assert!(!game.fx.particles.is_empty(), "death should burst");
        assert_eq!(game.restarts, 0, "respawn waits for the death animation");

        step_until(&mut game, DEATH_FRAMES + 5, &IDLE, |g| g.restarts == 1);
        assert_eq!(game.fade, 1.0, "fully black at the moment of respawn");
        assert_eq!(game.player.pos, spawn);
        assert_eq!(game.enemies.len(), 1, "enemies are restored");
        step_until(&mut game, FADE_FRAMES + 1, &IDLE, |g| g.fade == 0.0);
    }

    #[test]
    fn falling_out_of_the_level_respawns() {
        let mut game = Game::new(vec![level_from_ascii(&[
            "#.........#",
            "#P.......X#",
            "###...#####",
        ])]);
        step_until(&mut game, 120, &run(true), |g| g.phase != Phase::Playing);
        // Off-screen already, so it goes straight to the fade.
        step_until(&mut game, FADE_FRAMES + 2, &IDLE, |g| g.restarts == 1);
    }

    #[test]
    fn spikes_kill() {
        let mut game = Game::new(vec![level_from_ascii(&[
            "#.........#",
            "#P...^...X#",
            "###########",
        ])]);
        step_until(&mut game, 120, &run(true), |g| matches!(g.phase, Phase::Dying { .. }));
    }

    #[test]
    fn checkpoint_moves_the_respawn_point() {
        let mut game = Game::new(vec![level_from_ascii(&[
            "#..........#",
            "#P..C..E..X#",
            "############",
        ])]);
        let flag = game.level().checkpoints[0];
        step_until(&mut game, 120, &run(true), |g| g.active_checkpoint == Some(0));
        assert_eq!(game.respawn_feet, flag);
        // Keep running into the enemy, then wait for the respawn.
        step_until(&mut game, 120, &run(true), |g| g.phase != Phase::Playing);
        step_until(&mut game, DEATH_FRAMES + 5, &IDLE, |g| g.restarts == 1);
        let feet = vec2(game.player.center().x, game.player.pos.y + PLAYER_H);
        assert_eq!(feet, flag, "respawned at the checkpoint");
    }

    #[test]
    fn coins_are_collected_and_survive_death() {
        let mut game = Game::new(vec![level_from_ascii(&[
            "#............#",
            "#P.o.o...E..X#",
            "##############",
        ])]);
        step_until(&mut game, 120, &run(true), |g| g.coins_collected() == 2);
        assert!(!game.fx.particles.is_empty(), "pickup sparkle");
        step_until(&mut game, 120, &run(true), |g| g.phase != Phase::Playing);
        step_until(&mut game, DEATH_FRAMES + 5, &IDLE, |g| g.restarts == 1);
        assert_eq!(game.coins_collected(), 2, "coins stay collected after dying");
    }

    fn two_levels() -> Vec<Level> {
        vec![
            level_from_ascii(&["#.......#", "#P.o...X#", "#########"]),
            level_from_ascii(&["#.......#", "#P.oo..X#", "#########"]),
        ]
    }

    #[test]
    fn exit_leads_to_the_next_level_and_banks_coins() {
        let mut game = Game::new(two_levels());
        step_until(&mut game, 200, &run(true), |g| matches!(g.phase, Phase::LevelComplete { .. }));
        step_until(&mut game, LEVEL_COMPLETE_FRAMES + 2, &IDLE, |g| g.level_index == 1);
        assert_eq!((game.coins_banked, game.coins_banked_possible), (1, 1));
        assert_eq!(game.coins_collected(), 0, "new level starts with its coins back");
        assert_eq!(game.title_frames, LEVEL_TITLE_FRAMES);
        assert_eq!(game.fade, 1.0, "new level fades in");
    }

    #[test]
    fn finishing_the_last_level_wins_and_jump_starts_over() {
        let mut game = Game::starting_at(two_levels(), 1);
        step_until(&mut game, 200, &run(true), |g| matches!(g.phase, Phase::LevelComplete { .. }));
        step_until(&mut game, LEVEL_COMPLETE_FRAMES + 2, &IDLE, |g| g.phase == Phase::Won);
        assert_eq!(game.coins_banked, 2);
        for _ in 0..100 {
            game.step(&IDLE);
        }
        assert_eq!(game.phase, Phase::Won, "waits on the win screen");
        game.step(&PRESS);
        assert_eq!(game.phase, Phase::Title { selected: 0 }, "back to the start screen");
    }

    fn three_levels() -> Vec<Level> {
        let mut levels = two_levels();
        levels.push(level_from_ascii(&["#.......#", "#P.....X#", "#########"]));
        levels
    }

    #[test]
    fn start_screen_picks_a_level_and_starts_it() {
        let mut game = Game::with_title_screen(three_levels(), 0);
        assert_eq!(game.phase, Phase::Title { selected: 0 });
        game.step(&run(false));
        assert_eq!(game.phase, Phase::Title { selected: 0 }, "can't go left of the first level");

        // One step per press...
        game.step(&IDLE);
        game.step(&run(true));
        assert_eq!(game.phase, Phase::Title { selected: 1 });
        game.step(&run(true));
        assert_eq!(game.phase, Phase::Title { selected: 1 }, "holding doesn't skip instantly");
        // ...repeating after MENU_REPEAT_FRAMES while held, stopping at the last level.
        for _ in 0..MENU_REPEAT_FRAMES * 3 {
            game.step(&run(true));
        }
        assert_eq!(game.phase, Phase::Title { selected: 2 });
        assert_eq!(game.level_index, 2, "the selected level is shown behind the title");

        game.coins_banked = 5;
        game.step(&PRESS);
        assert_eq!((game.phase, game.level_index), (Phase::Playing, 2));
        assert_eq!(game.coins_banked, 0, "a run from the start screen starts its totals fresh");
        assert_eq!(game.title_frames, LEVEL_TITLE_FRAMES);
    }

    #[test]
    fn start_screen_preview_never_hurts_anyone() {
        let mut game = Game::with_title_screen(level::parse_ldtk(level::WORLD_JSON).unwrap(), 0);
        let mut camera_moved = false;
        let start = game.camera.center;
        for _ in 0..2000 {
            game.step(&IDLE);
            camera_moved |= game.camera.center != start;
        }
        assert!(matches!(game.phase, Phase::Title { .. }));
        assert!(camera_moved, "camera should drift across the level");
    }

    #[test]
    fn riding_an_elevator_in_game() {
        use crate::platform::PlatformDef;
        let mut level = level_from_ascii(&[
            "#.........#",
            "#.........#",
            "#.........#",
            "#.......X.#",
            "#......####",
            "#.........#",
            "#.........#",
            "#P........#",
            "####......#",
        ]);
        // An elevator from the bottom right up to the exit ledge's height.
        level.platforms.push(PlatformDef { start: vec2(64.0, 128.0), end: vec2(64.0, 64.0), size: vec2(48.0, 8.0) });
        let mut game = Game::new(vec![level]);
        put_player(&mut game, vec2(74.0, 128.0 - PLAYER_H));
        for _ in 0..300 {
            game.step(&IDLE);
            assert_eq!(game.phase, Phase::Playing, "fell off the elevator");
        }
        assert_eq!(game.player.riding, Some(0));
    }

    /// Is there ground or a platform just ahead of the player's front foot (to the right)?
    fn support_ahead(game: &Game) -> bool {
        let p = &game.player;
        let x = p.pos.x + PLAYER_W + 2.0;
        let feet = p.pos.y + PLAYER_H;
        let tile_below = game.level().map.is_solid((x / TILE_SIZE).floor() as i32, ((feet + 1.0) / TILE_SIZE).floor() as i32);
        let platform_below = game
            .platforms
            .iter()
            .any(|pl| pl.pos.x <= x && x < pl.pos.x + pl.size.x && (pl.pos.y - feet).abs() < 1.0);
        tile_below || platform_below
    }

    /// Play a stretch of a shipped level in real time, with the platforms moving, as a
    /// player who never jumps: walk right only when there's ground or a platform to step
    /// onto, otherwise wait. Starts at the `start`-th checkpoint from the left (None =
    /// the level start) and must reach `done` without dying. This only works if every
    /// ferry really comes flush with the stop it leaves from and the one it goes to.
    fn cross_without_jumping(level_name: &str, start: Option<usize>, done: impl Fn(&Game) -> bool) {
        let levels = level::parse_ldtk(level::WORLD_JSON).unwrap();
        let index = levels.iter().position(|l| l.name == level_name).unwrap();
        let mut game = Game::starting_at(levels, index);
        if let Some(n) = start {
            // Checkpoints in left-to-right order (the level file doesn't promise an order).
            let mut by_x: Vec<usize> = (0..game.level().checkpoints.len()).collect();
            by_x.sort_by(|&a, &b| game.level().checkpoints[a].x.total_cmp(&game.level().checkpoints[b].x));
            game.respawn_feet = game.level().checkpoints[by_x[n]];
            game.active_checkpoint = Some(by_x[n]);
            game.respawn();
        }
        for _ in 0..12_000 {
            let input = if support_ahead(&game) { run(true) } else { IDLE };
            game.step(&input);
            assert!(!matches!(game.phase, Phase::Dying { .. }), "{level_name}: died at {:?}", game.player.pos);
            if done(&game) {
                return;
            }
        }
        panic!("{level_name}: stuck at {:?}", game.player.pos);
    }

    /// The checkpoint `n`-th from the left is the active one.
    fn reached_checkpoint(game: &Game, n: usize) -> bool {
        let checkpoints = &game.level().checkpoints;
        let mut xs: Vec<f32> = checkpoints.iter().map(|c| c.x).collect();
        xs.sort_by(f32::total_cmp);
        game.active_checkpoint.is_some_and(|i| checkpoints[i].x == xs[n])
    }

    #[test]
    fn summit_ferries_can_be_crossed_in_real_time_without_jumping() {
        cross_without_jumping("The summit", Some(1), |g| reached_checkpoint(g, 2));
    }

    #[test]
    fn volcano_ferries_can_be_crossed_in_real_time_without_jumping() {
        cross_without_jumping("Heart of the volcano", Some(1), |g| reached_checkpoint(g, 2));
    }

    #[test]
    fn sky_ferries_can_be_crossed_in_real_time_without_jumping() {
        cross_without_jumping("Sky ferries", None, |g| reached_checkpoint(g, 1));
    }

    #[test]
    fn sky_throne_ferries_can_be_crossed_in_real_time_without_jumping() {
        cross_without_jumping("Sky throne", Some(1), |g| reached_checkpoint(g, 2));
    }

    #[test]
    fn ferry_crossing_can_be_finished_in_real_time_without_jumping() {
        cross_without_jumping("Ferry crossing", None, |g| matches!(g.phase, Phase::LevelComplete { .. }));
    }

    /// Step until `done`, collecting every event along the way.
    fn events_until(game: &mut Game, max_ticks: u32, input: &Input, done: impl Fn(&Game) -> bool) -> Vec<GameEvent> {
        let mut all = Vec::new();
        for _ in 0..max_ticks {
            game.step(input);
            all.extend(game.events.iter().copied());
            if done(game) {
                return all;
            }
        }
        panic!("condition not reached in {max_ticks} ticks (phase {:?})", game.phase);
    }

    fn count(events: &[GameEvent], wanted: GameEvent) -> usize {
        events.iter().filter(|e| **e == wanted).count()
    }

    #[test]
    fn events_for_coins_checkpoints_and_death() {
        let mut game = Game::new(vec![level_from_ascii(&[
            "#.............#",
            "#P.o.o..C..E.X#",
            "###############",
        ])]);
        let events = events_until(&mut game, 200, &run(true), |g| g.phase != Phase::Playing);
        assert_eq!(count(&events, GameEvent::Coin), 2);
        assert_eq!(count(&events, GameEvent::Checkpoint), 1);
        assert_eq!(count(&events, GameEvent::Death), 1, "ran into the enemy");
        assert_eq!(count(&events, GameEvent::Jump), 0);
        // Events only last one tick.
        game.step(&IDLE);
        assert!(game.events.is_empty());
    }

    #[test]
    fn events_for_jumping_and_landing() {
        let mut game = Game::new(vec![level_from_ascii(&["#......#", "#......#", "#......#", "#......#", "#P....X#", "########"])]);
        game.step(&IDLE);
        game.step(&PRESS);
        assert_eq!(game.events, vec![GameEvent::Jump]);
        let hold = Input { jump_held: true, ..IDLE };
        let events = events_until(&mut game, 120, &hold, |g| g.player.grounded);
        assert_eq!(count(&events, GameEvent::Land), 1, "a full jump lands hard enough to count");
    }

    #[test]
    fn events_for_stomping() {
        let mut game = Game::new(vec![level_from_ascii(&["#..........#", "#.P....E..X#", "############"])]);
        let target = game.enemies[0].pos;
        put_player(&mut game, target + vec2((ENEMY_W - PLAYER_W) / 2.0, -PLAYER_H - 20.0));
        let events = events_until(&mut game, 60, &IDLE, |g| !g.enemies[0].is_alive());
        assert_eq!(count(&events, GameEvent::Stomp), 1);
        assert_eq!(count(&events, GameEvent::Death), 0);
    }

    #[test]
    fn events_for_finishing_levels_and_winning() {
        let mut game = Game::new(two_levels());
        let events = events_until(&mut game, 200, &run(true), |g| matches!(g.phase, Phase::LevelComplete { .. }));
        assert_eq!(events.last(), Some(&GameEvent::LevelComplete { level_index: 0, coins: 1 }));
        step_until(&mut game, LEVEL_COMPLETE_FRAMES + 2, &IDLE, |g| g.level_index == 1);
        let events = events_until(&mut game, 400, &run(true), |g| g.phase == Phase::Won);
        assert!(events.contains(&GameEvent::LevelComplete { level_index: 1, coins: 2 }));
        assert_eq!(events.last(), Some(&GameEvent::Won));
    }

    #[test]
    fn events_on_the_start_screen() {
        let mut game = Game::with_title_screen(three_levels(), 0);
        game.step(&run(true));
        assert_eq!(game.events, vec![GameEvent::MenuMove]);
        game.step(&run(true));
        assert!(game.events.is_empty(), "held: no repeat yet");
        game.step(&IDLE);
        game.step(&run(false));
        game.step(&IDLE);
        game.step(&run(false));
        assert!(game.events.is_empty(), "can't move left of the first level");
        game.step(&PRESS);
        assert_eq!(game.events, vec![GameEvent::MenuStart]);
    }

    #[test]
    fn new_game_fades_in() {
        let mut game = Game::new(two_levels());
        assert_eq!(game.fade, 1.0);
        step_until(&mut game, FADE_FRAMES + 1, &IDLE, |g| g.fade == 0.0);
    }
}
