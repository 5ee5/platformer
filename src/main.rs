mod collision;
mod debug;
mod input;
mod player;
mod tuning;

use macroquad::prelude::*;

use collision::Tilemap;
use input::Input;
use player::Player;
use tuning::*;

fn window_conf() -> Conf {
    Conf {
        window_title: "Platformer".to_owned(),
        window_width: 960,
        window_height: 540,
        ..Default::default()
    }
}

/// TEMPORARY (stage 3): hardcoded test level. Stage 4 replaces it with an LDtk file.
/// 20×11 tiles, so it fits on screen until the camera follows the player (stage 5).
fn stage3_level() -> (Tilemap, Vec2) {
    let map = Tilemap::from_ascii(&[
        "####################",
        "#..................#",
        "#..................#",
        "#..................#",
        "#..................#",
        "#..........#####...#", // floating platform: ledge to walk off, ceiling to bonk
        "#..................#",
        "#......#...........#", // 3-tile wall (col 7), one tile thick
        "#......#....########", // roof of a 1-tile-high corridor
        "#......#...........#",
        "####.####..#########", // floor with a 1-tile and a 2-tile gap
    ]);
    let spawn = vec2(2.0 * TILE_SIZE + 2.0, 10.0 * TILE_SIZE - PLAYER_H);
    (map, spawn)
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
    let view_w = VIEW_HEIGHT * screen_width() / screen_height();
    Camera2D {
        target: center,
        zoom: vec2(2.0 / view_w, 2.0 / VIEW_HEIGHT),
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

#[macroquad::main(window_conf)]
async fn main() {
    let (map, spawn) = stage3_level();
    let mut player = Player::new(spawn);
    let mut show_debug = false;
    let mut accumulator = 0.0;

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
        jump_latched |= jump_pressed_this_frame();

        // Fixed timestep: run as many whole physics ticks as real time allows.
        accumulator += get_frame_time();
        let mut steps = 0;
        while accumulator >= DT && steps < MAX_STEPS_PER_FRAME {
            let mut input = read_held_keys();
            input.jump_pressed = jump_latched;
            jump_latched = false;

            player.update(&input, &map, DT);
            last_input = input;

            // Fell out the bottom of the level.
            if player.pos.y > map.pixel_size().y {
                player = Player::new(spawn);
            }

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
        let player_draw_pos = player.prev_pos.lerp(player.pos, alpha);

        clear_background(COLOR_BACKGROUND);

        set_camera(&world_camera(map.pixel_size() / 2.0));
        draw_tilemap(&map);
        draw_rectangle(player_draw_pos.x, player_draw_pos.y, PLAYER_W, PLAYER_H, COLOR_PLAYER);
        if show_debug {
            debug::draw_world(&player, &map);
        }

        set_default_camera();
        if show_debug {
            debug::draw_text_panel(&player, &last_input);
        }

        next_frame().await;
    }
}
