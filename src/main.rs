mod camera;
mod collision;
mod debug;
mod enemy;
mod input;
mod level;
mod player;
mod tuning;

use macroquad::prelude::*;

use camera::FollowCamera;
use collision::Tilemap;
use enemy::{check_player_hit, Enemy, PlayerHit};
use input::Input;
use level::Level;
use player::Player;
use tuning::*;

/// Loaded at runtime (relative to the directory you run from), so you can edit the
/// level in LDtk and press R to reload without recompiling.
const LEVEL_PATH: &str = "assets/levels/test.ldtk";

fn window_conf() -> Conf {
    Conf {
        window_title: "Platformer".to_owned(),
        window_width: 960,
        window_height: 540,
        ..Default::default()
    }
}

/// The level plus everything that moves in it.
struct Game {
    level: Level,
    player: Player,
    enemies: Vec<Enemy>,
    camera: FollowCamera,
    /// How many times the level restarted (died or fell out). Shown in the debug overlay.
    restarts: u32,
}

impl Game {
    fn new(level: Level, view_size: Vec2) -> Self {
        let (player, enemies, camera) = Game::spawn(&level, view_size);
        Game { level, player, enemies, camera, restarts: 0 }
    }

    /// Fresh player, enemies and camera at the level's spawn points. The camera snaps
    /// to the player rather than panning all the way back across the level.
    fn spawn(level: &Level, view_size: Vec2) -> (Player, Vec<Enemy>, FollowCamera) {
        let player = Player::spawn_at_feet(level.player_spawn);
        let enemies = level.enemy_spawns.iter().map(|&feet| Enemy::spawn_at_feet(feet)).collect();
        let camera = FollowCamera::new(player.center(), view_size, level.map.pixel_size());
        (player, enemies, camera)
    }

    fn restart(&mut self, view_size: Vec2) {
        (self.player, self.enemies, self.camera) = Game::spawn(&self.level, view_size);
        self.restarts += 1;
    }

    fn step(&mut self, input: &Input, view_size: Vec2) {
        let map = &self.level.map;
        self.player.update(input, map, DT);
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
                }
                PlayerHit::Hurt => hurt = true,
                PlayerHit::None => {}
            }
        }

        let fell_out = self.player.pos.y > map.pixel_size().y;
        if hurt || fell_out {
            self.restart(view_size);
            return;
        }

        self.camera.update(self.player.center(), view_size, map.pixel_size());
    }
}

/// Size of the visible world area in px: VIEW_HEIGHT tall, width from the window's aspect.
fn view_size() -> Vec2 {
    vec2(VIEW_HEIGHT * screen_width() / screen_height(), VIEW_HEIGHT)
}

/// Snapshot the keyboard into an `Input`. `jump_pressed` is filled in by the caller
/// (see the latching comment in `main`).
fn read_held_keys() -> Input {
    Input {
        left: is_key_down(KeyCode::Left) || is_key_down(KeyCode::A),
        right: is_key_down(KeyCode::Right) || is_key_down(KeyCode::D),
        jump_held: is_key_down(KeyCode::Space) || is_key_down(KeyCode::Z) || is_key_down(KeyCode::Up) || is_key_down(KeyCode::W),
        jump_pressed: false,
    }
}

fn jump_pressed_this_frame() -> bool {
    is_key_pressed(KeyCode::Space) || is_key_pressed(KeyCode::Z) || is_key_pressed(KeyCode::Up) || is_key_pressed(KeyCode::W)
}

/// A camera showing `VIEW_HEIGHT` world pixels vertically, centered on `center`.
///
/// We don't use `Camera2D::from_display_rect` because in macroquad 0.4 it renders
/// with +y pointing up when drawing to the screen. A positive zoom.y gives +y down.
fn world_camera(center: Vec2) -> Camera2D {
    let view = view_size();
    Camera2D {
        target: center,
        zoom: vec2(2.0 / view.x, 2.0 / view.y),
        ..Default::default()
    }
}

fn draw_tilemap(map: &Tilemap) {
    for ty in 0..map.height as i32 {
        for tx in 0..map.width as i32 {
            if map.is_solid(tx, ty) {
                draw_rectangle(tx as f32 * TILE_SIZE, ty as f32 * TILE_SIZE, TILE_SIZE, TILE_SIZE, COLOR_TILE);
            }
        }
    }
}

fn draw_enemy(enemy: &Enemy, alpha: f32) {
    let pos = enemy.prev_pos.lerp(enemy.pos, alpha);
    if enemy.is_alive() {
        draw_rectangle(pos.x, pos.y, ENEMY_W, ENEMY_H, COLOR_ENEMY);
    } else {
        // Squashed: a flat, slightly wider pancake sitting on the same floor.
        let h = ENEMY_H / 3.0;
        draw_rectangle(pos.x - 1.0, pos.y + ENEMY_H - h, ENEMY_W + 2.0, h, COLOR_ENEMY);
    }
}

/// Shown when the level can't be loaded at startup: there's nothing to play, so just
/// display the error until the window is closed.
async fn show_fatal_error(message: &str) -> ! {
    eprintln!("error: {message}");
    loop {
        clear_background(COLOR_BACKGROUND);
        draw_text("Couldn't load the level:", 20.0, 40.0, 28.0, WHITE);
        draw_text(message, 20.0, 76.0, 20.0, COLOR_DEBUG_CONTACT);
        draw_text("Run from the project root, e.g. `cargo run --release`.", 20.0, 110.0, 20.0, GRAY);
        next_frame().await;
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let mut game = match level::load_ldtk_file(LEVEL_PATH) {
        Ok(level) => Game::new(level, view_size()),
        Err(e) => show_fatal_error(&e).await,
    };
    let mut show_debug = false;
    let mut accumulator = 0.0;
    // An error from pressing R (e.g. a typo while editing the level) and when it was
    // shown. We keep playing the old level and display the message for a few seconds.
    let mut reload_error: Option<(String, f64)> = None;

    // Key-press edges are reported once per *rendered* frame, but a frame may run zero
    // or several physics ticks. Latch the press here and let exactly one tick consume
    // it, so presses are never dropped (0 ticks) or doubled (2+ ticks).
    let mut jump_latched = false;
    // Last input fed to physics, kept for the debug overlay.
    let mut last_input = Input::default();

    loop {
        if is_key_pressed(KeyCode::F1) {
            show_debug = !show_debug;
        }
        if is_key_pressed(KeyCode::R) {
            match level::load_ldtk_file(LEVEL_PATH) {
                Ok(level) => {
                    game = Game::new(level, view_size());
                    reload_error = None;
                }
                Err(e) => {
                    eprintln!("reload failed: {e}");
                    reload_error = Some((e, get_time()));
                }
            }
        }
        jump_latched |= jump_pressed_this_frame();

        // Fixed timestep: run as many whole physics ticks as real time allows.
        accumulator += get_frame_time();
        let mut steps = 0;
        while accumulator >= DT && steps < MAX_STEPS_PER_FRAME {
            let mut input = read_held_keys();
            input.jump_pressed = jump_latched;
            jump_latched = false;

            game.step(&input, view_size());
            last_input = input;

            accumulator -= DT;
            steps += 1;
        }
        if steps == MAX_STEPS_PER_FRAME {
            // We fell behind (e.g. window was dragged). Drop the backlog rather than
            // fast-forwarding through it.
            accumulator = accumulator.min(DT);
        }

        // Render between the last two physics states so motion stays smooth when the
        // monitor refresh rate isn't a multiple of PHYSICS_HZ.
        let alpha = accumulator / DT;
        let player = &game.player;
        let player_draw_pos = player.prev_pos.lerp(player.pos, alpha);

        clear_background(COLOR_BACKGROUND);

        let camera_center = game.camera.prev_center.lerp(game.camera.center, alpha);
        set_camera(&world_camera(camera_center));
        draw_tilemap(&game.level.map);
        for enemy in &game.enemies {
            draw_enemy(enemy, alpha);
        }
        draw_rectangle(player_draw_pos.x, player_draw_pos.y, PLAYER_W, PLAYER_H, COLOR_PLAYER);
        if show_debug {
            debug::draw_world(player, &game.enemies, &game.level, &game.camera);
        }

        set_default_camera();
        if show_debug {
            debug::draw_text_panel(player, &last_input, &game.camera, game.enemies.len(), game.restarts);
        }
        if let Some((message, shown_at)) = &reload_error {
            if get_time() - shown_at < 5.0 {
                draw_text(format!("Reload failed: {message}"), 16.0, screen_height() - 16.0, 20.0, COLOR_DEBUG_CONTACT);
            }
        }

        next_frame().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: Vec2 = Vec2::new(320.0, 180.0);
    const IDLE: Input = Input { left: false, right: false, jump_held: false, jump_pressed: false };

    fn shipped_game() -> Game {
        Game::new(level::parse_ldtk(include_str!("../assets/levels/test.ldtk")).unwrap(), VIEW)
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

    #[test]
    fn standing_still_at_spawn_is_safe() {
        let mut game = shipped_game();
        for _ in 0..3000 {
            game.step(&IDLE, VIEW);
        }
        assert_eq!(game.restarts, 0);
    }

    #[test]
    fn dropping_onto_an_enemy_stomps_it_and_bounces() {
        let mut game = shipped_game();
        // The enemy on the island between the two gaps. Hover the player above it.
        let i = enemy_near_column(&game, 13.0);
        let target = game.enemies[i].pos;
        game.player.pos = target + vec2((ENEMY_W - PLAYER_W) / 2.0, -PLAYER_H - 20.0);
        game.player.prev_pos = game.player.pos;

        let mut stomped = false;
        for _ in 0..60 {
            game.step(&IDLE, VIEW);
            if !game.enemies[i].is_alive() {
                stomped = true;
                assert_eq!(game.player.vel.y, -STOMP_BOUNCE_SPEED, "player should bounce");
                break;
            }
        }
        assert!(stomped);
        assert_eq!(game.restarts, 0, "a stomp must not hurt the player");

        for _ in 0..=ENEMY_SQUASH_FRAMES {
            game.step(&IDLE, VIEW);
        }
        assert_eq!(game.enemies.len(), game.level.enemy_spawns.len() - 1, "squashed enemy is removed");
        assert_eq!(game.restarts, 0);
    }

    #[test]
    fn walking_into_an_enemy_restarts_the_level() {
        let mut game = shipped_game();
        game.enemies.pop(); // pretend one was already stomped; a restart must bring it back
        let i = enemy_near_column(&game, 13.0);
        let enemy = &game.enemies[i];
        // Stand on the same floor, just ahead of it (it starts out walking right).
        game.player.pos = vec2(enemy.pos.x + ENEMY_W + 2.0, enemy.pos.y + ENEMY_H - PLAYER_H);
        game.player.prev_pos = game.player.pos;

        for _ in 0..60 {
            game.step(&IDLE, VIEW);
            if game.restarts > 0 {
                break;
            }
        }
        assert_eq!(game.restarts, 1);
        assert_eq!(game.player.pos, Player::spawn_at_feet(game.level.player_spawn).pos);
        assert_eq!(game.enemies.len(), game.level.enemy_spawns.len(), "enemies are restored");
    }

    #[test]
    fn falling_out_of_the_level_restarts() {
        let mut game = shipped_game();
        // Above the first gap (tiles 10-11).
        game.player.pos = vec2(10.0 * TILE_SIZE + 2.0, 12.0 * TILE_SIZE);
        game.player.prev_pos = game.player.pos;
        for _ in 0..120 {
            game.step(&IDLE, VIEW);
        }
        assert_eq!(game.restarts, 1);
    }
}
