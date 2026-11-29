//! F1 debug overlay: text readouts in screen space, collision boxes in world space.

use macroquad::prelude::*;

use crate::collision::Tile;
use crate::enemy::EnemyKind;
use crate::game::{Game, CHECKPOINT_SIZE, COIN_BOX, EXIT_SIZE};
use crate::input::Input;
use crate::level::box_at_feet;
use crate::tuning::*;

fn box_lines(pos: Vec2, size: Vec2, color: Color) {
    draw_rectangle_lines(pos.x, pos.y, size.x, size.y, 1.0, color);
}

/// Draw collision boxes. Call while the world camera is active.
///
/// Boxes are drawn at the true physics position (not the interpolated render
/// position), because that's what collision actually used.
pub fn draw_world(game: &Game) {
    let (player, level, camera) = (&game.player, game.level(), &game.camera);
    let map = &level.map;

    // Outline the solid tiles in a small window around the player.
    let center_tx = ((player.pos.x + PLAYER_W / 2.0) / TILE_SIZE).floor() as i32;
    let center_ty = ((player.pos.y + PLAYER_H / 2.0) / TILE_SIZE).floor() as i32;
    for ty in center_ty - 2..=center_ty + 2 {
        for tx in center_tx - 2..=center_tx + 2 {
            match map.tile(tx, ty) {
                Tile::Solid => box_lines(vec2(tx as f32, ty as f32) * TILE_SIZE, vec2(TILE_SIZE, TILE_SIZE), COLOR_DEBUG_TILE),
                // Hazards: just the deadly part.
                Tile::Spikes | Tile::Lava => {
                    if let Some((pos, size)) = map.hazard_hitbox(tx, ty) {
                        box_lines(pos, size, COLOR_DEBUG_CONTACT);
                    }
                }
                Tile::Empty => {}
            }
        }
    }

    // Spawn points from the level file: small crosses at the "feet" position.
    let spawns = std::iter::once(level.player_spawn)
        .chain(level.enemy_spawns.iter().copied())
        .chain(level.spiky_spawns.iter().copied());
    // Flyer paths.
    for f in &level.flyers {
        draw_line(f.start.x, f.start.y, f.end.x, f.end.y, 1.0, COLOR_DEBUG_ENEMY);
    }
    for p in spawns {
        draw_line(p.x - 3.0, p.y - 3.0, p.x + 3.0, p.y + 3.0, 1.0, COLOR_DEBUG_SPAWN);
        draw_line(p.x - 3.0, p.y + 3.0, p.x + 3.0, p.y - 3.0, 1.0, COLOR_DEBUG_SPAWN);
    }

    // Touch boxes for level objects, and each platform's path.
    box_lines(box_at_feet(level.exit, EXIT_SIZE), EXIT_SIZE, COLOR_DEBUG_SPAWN);
    for &flag in &level.checkpoints {
        box_lines(box_at_feet(flag, CHECKPOINT_SIZE), CHECKPOINT_SIZE, COLOR_DEBUG_SPAWN);
    }
    for (i, &coin) in level.coins.iter().enumerate() {
        if !game.coins_taken[i] {
            box_lines(coin - COIN_BOX / 2.0, COIN_BOX, COLOR_DEBUG_SPAWN);
        }
    }
    for (p, def) in game.platforms.iter().zip(&level.platforms) {
        box_lines(p.pos, p.size, COLOR_DEBUG_BOX);
        draw_line(def.start.x, def.start.y, def.end.x, def.end.y, 1.0, COLOR_DEBUG_CAMERA);
    }

    // Enemies: box, an arrow line for the direction it's going, and (for walkers) the
    // ledge-probe point.
    for e in &game.enemies {
        box_lines(e.pos, e.size(), COLOR_DEBUG_ENEMY);
        if e.is_alive() {
            let mid = e.pos + e.size() / 2.0;
            draw_line(mid.x, mid.y, mid.x + e.dir * 8.0, mid.y, 1.0, COLOR_DEBUG_ENEMY);
            if e.kind != EnemyKind::Flyer {
                let probe = e.ledge_probe();
                draw_rectangle(probe.x - 1.0, probe.y - 1.0, 2.0, 2.0, COLOR_DEBUG_ENEMY);
            }
        }
    }

    // Camera center vs. what it's chasing (the player's center).
    let cam = camera.center;
    draw_line(cam.x - 4.0, cam.y, cam.x + 4.0, cam.y, 1.0, COLOR_DEBUG_CAMERA);
    draw_line(cam.x, cam.y - 4.0, cam.x, cam.y + 4.0, 1.0, COLOR_DEBUG_CAMERA);
    draw_line(cam.x, cam.y, player.center().x, player.center().y, 1.0, COLOR_DEBUG_CAMERA);

    let (x, y, w, h) = (player.pos.x, player.pos.y, PLAYER_W, PLAYER_H);
    draw_rectangle_lines(x, y, w, h, 1.0, COLOR_DEBUG_BOX);

    // Thick red line on each side that touched a tile this tick.
    let c = player.contacts;
    let t = 2.0;
    if c.left {
        draw_line(x, y, x, y + h, t, COLOR_DEBUG_CONTACT);
    }
    if c.right {
        draw_line(x + w, y, x + w, y + h, t, COLOR_DEBUG_CONTACT);
    }
    if c.top {
        draw_line(x, y, x + w, y, t, COLOR_DEBUG_CONTACT);
    }
    if c.bottom {
        draw_line(x, y + h, x + w, y + h, t, COLOR_DEBUG_CONTACT);
    }
}

/// Draw the text panel. Call while the default (screen-space) camera is active.
pub fn draw_text_panel(game: &Game, input: &Input) {
    let player = &game.player;
    let c = player.contacts;
    let flag = |on: bool, name: &'static str| if on { name } else { "-" };
    let lines = [
        format!("FPS        {}", get_fps()),
        format!("pos        {:7.1} {:7.1}", player.pos.x, player.pos.y),
        format!("vel        {:7.1} {:7.1}", player.vel.x, player.vel.y),
        format!("grounded   {}", player.grounded),
        format!("jump held  {}", input.jump_held),
        format!("coyote     {:2} / {}", player.coyote_timer, COYOTE_FRAMES),
        format!("buffer     {:2} / {}", player.jump_buffer_timer, JUMP_BUFFER_FRAMES),
        format!("cut avail  {}", player.jump_cut_available),
        format!(
            "contacts   {} {} {} {}",
            flag(c.left, "L"),
            flag(c.right, "R"),
            flag(c.top, "T"),
            flag(c.bottom, "B")
        ),
        format!("camera     {:7.1} {:7.1}", game.camera.center.x, game.camera.center.y),
        format!("enemies    {}", game.enemies.len()),
        format!("level      {} / {}  ({:?})", game.level_index + 1, game.levels.len(), crate::theme::Scene::for_level(game.level_index)),
        format!("riding     {:?}", player.riding),
        format!("checkpoint {:?}", game.active_checkpoint),
        format!("restarts   {}", game.restarts),
        format!("phase      {:?}", game.phase),
        format!("hitstop    {}  fade {:.2}", game.hitstop, game.fade),
        format!("particles  {}", game.fx.particles.len()),
    ];

    let line_h = 20.0;
    draw_rectangle(8.0, 8.0, 330.0, 12.0 + line_h * lines.len() as f32, Color::new(0.0, 0.0, 0.0, 0.6));
    for (i, line) in lines.iter().enumerate() {
        draw_text(line, 16.0, 28.0 + line_h * i as f32, 20.0, WHITE);
    }
}
