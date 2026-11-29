mod audio;
mod background;
mod camera;
mod collision;
mod debug;
mod effects;
mod enemy;
mod game;
mod hud;
mod input;
mod level;
mod platform;
mod player;
#[cfg(test)]
mod reachability;
mod render;
mod save;
mod synth;
mod theme;
mod tuning;

use macroquad::prelude::*;

use audio::Audio;
use game::{Game, GameEvent, Phase, VIEW_SIZE};
use input::Input;
use theme::Scene;
use tuning::*;

/// All levels, loaded at runtime (relative to the directory you run from), so you can
/// edit them in LDtk and press R to reload without recompiling.
const WORLD_PATH: &str = "assets/levels/world.ldtk";

fn window_conf() -> Conf {
    Conf {
        window_title: "Platformer".to_owned(),
        // Exactly 3× the internal 320×180 resolution.
        window_width: 960,
        window_height: 540,
        ..Default::default()
    }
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

/// Where the low-res image goes on the window: scaled by the largest whole number that
/// fits, and centered (the rest stays black). Returns (top-left, scale).
fn screen_placement() -> (Vec2, f32) {
    let scale = (screen_width() / VIEW_WIDTH).min(screen_height() / VIEW_HEIGHT).floor().max(1.0);
    let size = VIEW_SIZE * scale;
    let top_left = ((vec2(screen_width(), screen_height()) - size) / 2.0).floor();
    (top_left, scale)
}

/// Draw the world into the low-res render target.
fn draw_world(game: &Game, target: &RenderTarget, alpha: f32, show_debug: bool) {
    // Snap the view to whole pixels so tiles don't shimmer as the camera moves. Moving
    // things are snapped relative to the exact camera position instead (see render::snap).
    let center = game.camera.prev_center.lerp(game.camera.center, alpha);
    let (snapped_top_left, fraction) = render::view_origin(center - VIEW_SIZE / 2.0);
    let view_top_left = snapped_top_left + game.fx.shake_offset;

    // With a render target, `from_display_rect` gives a +y-down camera; the image comes
    // out upside down, which `flip_y` undoes when it's drawn to the window (this matches
    // macroquad's own letterbox example).
    let mut camera = Camera2D::from_display_rect(Rect::new(view_top_left.x, view_top_left.y, VIEW_WIDTH, VIEW_HEIGHT));
    camera.render_target = Some(target.clone());
    set_camera(&camera);

    let level = game.level();
    let tick = game.fx.tick;
    let scene = Scene::for_level(game.level_index);
    background::draw_background(scene, view_top_left, level.map.pixel_size(), tick);
    render::draw_level(&level.map, view_top_left, scene.palette(), tick);
    render::draw_exit(level.exit, tick);
    for (i, &flag) in level.checkpoints.iter().enumerate() {
        render::draw_checkpoint(flag, game.active_checkpoint == Some(i), tick);
    }
    for (i, &coin) in level.coins.iter().enumerate() {
        if !game.coins_taken[i] {
            render::draw_coin(coin, i, tick);
        }
    }
    for platform in &game.platforms {
        render::draw_platform(platform, alpha, fraction);
    }
    for enemy in &game.enemies {
        render::draw_enemy(enemy, alpha, fraction, tick);
    }
    // Hidden while dying (it burst into pieces), after winning, and on the start screen.
    if matches!(game.phase, Phase::Playing | Phase::LevelComplete { .. }) {
        render::draw_player(&game.player, game.fx.player_scale, alpha, tick, fraction);
    }
    render::draw_particles(&game.fx.particles, fraction);

    if show_debug {
        debug::draw_world(game);
    }
}

/// Write the save file, if there's somewhere to put it. Failing to save is reported but
/// doesn't stop the game.
fn write_save(path: Option<&std::path::Path>, data: &save::SaveData) {
    if let Some(path) = path {
        if let Err(e) = save::store(path, data) {
            eprintln!("warning: couldn't write save file {}: {e}", path.display());
        }
    }
}

/// Shown when the level can't be loaded at startup: there's nothing to play, so just
/// display the error until the window is closed.
async fn show_fatal_error(message: &str) -> ! {
    eprintln!("error: {message}");
    loop {
        clear_background(theme::DUSK_RUINS.sky_top);
        draw_text("Couldn't load the level:", 20.0, 40.0, 28.0, WHITE);
        draw_text(message, 20.0, 76.0, 20.0, COLOR_DEBUG_CONTACT);
        draw_text("Run from the project root, e.g. `cargo run --release`.", 20.0, 110.0, 20.0, GRAY);
        next_frame().await;
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let save_path = save::save_path();
    let mut save = save_path.as_deref().map(save::load).unwrap_or_default();
    let mut game = match level::load_ldtk_file(WORLD_PATH) {
        Ok(levels) => {
            let first = save.first_unfinished(&levels);
            Game::with_title_screen(levels, first)
        }
        Err(e) => show_fatal_error(&e).await,
    };
    let mut audio = Audio::load(save.muted).await;
    // Whether the level just finished beat its coin record, for the level complete screen.
    let mut new_best = false;

    // Everything is drawn into this small texture, which is then scaled up with
    // nearest-neighbour filtering so pixels stay sharp squares.
    let low_res = render_target(VIEW_WIDTH as u32, VIEW_HEIGHT as u32);
    low_res.texture.set_filter(FilterMode::Nearest);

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
            // Reload every level from disk, then restart the one you're on.
            match level::load_ldtk_file(WORLD_PATH) {
                Ok(levels) => {
                    if matches!(game.phase, Phase::Title { .. }) {
                        game = Game::with_title_screen(levels, game.level_index);
                    } else {
                        // Keep the coins already banked from finished levels.
                        let banked = (game.coins_banked, game.coins_banked_possible);
                        game = Game::starting_at(levels, game.level_index);
                        (game.coins_banked, game.coins_banked_possible) = banked;
                    }
                    reload_error = None;
                }
                Err(e) => {
                    eprintln!("reload failed: {e}");
                    reload_error = Some((e, get_time()));
                }
            }
        }
        if is_key_pressed(KeyCode::M) {
            save.muted = !save.muted;
            if let Some(audio) = &mut audio {
                audio.set_muted(save.muted);
            }
            write_save(save_path.as_deref(), &save);
        }
        if let Some(audio) = &mut audio {
            audio.set_scene(Scene::for_level(game.level_index));
        }
        let playing = !matches!(game.phase, Phase::Title { .. });
        if is_key_pressed(KeyCode::Escape) && playing {
            game.show_title(game.level_index);
        }
        // Level skipping, handy while designing levels.
        if is_key_pressed(KeyCode::F2) && playing && game.level_index > 0 {
            game.start_level(game.level_index - 1);
        }
        if is_key_pressed(KeyCode::F3) && playing && !game.is_last_level() {
            game.start_level(game.level_index + 1);
        }
        jump_latched |= jump_pressed_this_frame();

        // Fixed timestep: run as many whole physics ticks as real time allows.
        accumulator += get_frame_time();
        let mut steps = 0;
        while accumulator >= DT && steps < MAX_STEPS_PER_FRAME {
            let mut input = read_held_keys();
            input.jump_pressed = jump_latched;
            jump_latched = false;

            game.step(&input);
            last_input = input;

            for event in &game.events {
                if let Some(audio) = &audio {
                    audio.play_event(event);
                }
                if let GameEvent::LevelComplete { level_index, coins } = *event {
                    new_best = save.record_finish(&game.levels[level_index].name, coins);
                    write_save(save_path.as_deref(), &save);
                }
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
        draw_world(&game, &low_res, alpha, show_debug);

        // Scale the low-res image up onto the window.
        set_default_camera();
        clear_background(BLACK);
        let (top_left, scale) = screen_placement();
        let size = VIEW_SIZE * scale;
        draw_texture_ex(
            &low_res.texture,
            top_left.x,
            top_left.y,
            WHITE,
            DrawTextureParams { dest_size: Some(size), flip_y: true, ..Default::default() },
        );
        if game.fade > 0.0 {
            draw_rectangle(top_left.x, top_left.y, size.x, size.y, Color::new(0.0, 0.0, 0.0, game.fade));
        }

        // Text is drawn at full window resolution so it stays readable.
        hud::draw_hud(&game, top_left, scale, &save, new_best);
        if show_debug {
            debug::draw_text_panel(&game, &last_input);
        }
        if let Some((message, shown_at)) = &reload_error {
            if get_time() - shown_at < 5.0 {
                draw_text(format!("Reload failed: {message}"), 16.0, screen_height() - 16.0, 20.0, COLOR_DEBUG_CONTACT);
            }
        }

        next_frame().await;
    }
}
