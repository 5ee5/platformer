//! On-screen text: coin counter, level title, level complete and win screens.
//!
//! Drawn at full window resolution on top of the scaled-up game image, so text stays
//! sharp and readable. `area_top_left` and `scale` describe where the game image sits.

use macroquad::prelude::*;

use crate::game::{Game, Phase};
use crate::save::SaveData;
use crate::theme::Scene;
use crate::tuning::*;

/// Text with a dark outline so it reads on any background.
fn outlined_text(text: &str, x: f32, y: f32, size: f32, color: Color) {
    let o = (size / 16.0).max(1.0).round();
    for (dx, dy) in [(-o, 0.0), (o, 0.0), (0.0, -o), (0.0, o), (o, o)] {
        draw_text(text, x + dx, y + dy, size, COLOR_OUTLINE.with_alpha(color.a));
    }
    draw_text(text, x, y, size, color);
}

/// Centered horizontally on `center_x`, baseline at `y`.
fn centered_text(text: &str, center_x: f32, y: f32, size: f32, color: Color) {
    let width = measure_text(text, None, size as u16, 1.0).width;
    outlined_text(text, center_x - width / 2.0, y, size, color);
}

/// `new_best`: the level just completed beat its coin record (shown on the level
/// complete screen).
pub fn draw_hud(game: &Game, area_top_left: Vec2, scale: f32, save: &SaveData, new_best: bool) {
    let area_size = vec2(VIEW_WIDTH, VIEW_HEIGHT) * scale;
    let center_x = area_top_left.x + area_size.x / 2.0;
    let small = 8.0 * scale;
    let big = 16.0 * scale;

    if save.muted {
        outlined_text("Muted (M)", area_top_left.x + 6.0 * scale, area_top_left.y + area_size.y - 6.0 * scale, small * 0.8, COLOR_DUST);
    }

    match game.phase {
        Phase::Title { selected } => {
            // Darken the moving level behind the text a little so it reads clearly.
            draw_rectangle(area_top_left.x, area_top_left.y, area_size.x, area_size.y, Color::new(0.0, 0.0, 0.0, 0.35));
            let y = |fraction: f32| area_top_left.y + area_size.y * fraction;
            centered_text("Platformer", center_x, y(0.3), big * 2.0, COLOR_COIN_LIGHT);

            // "< Level 3 / 10 >", with the arrows only where you can still move.
            let left = if selected > 0 { "<   " } else { "    " };
            let right = if selected + 1 < game.levels.len() { "   >" } else { "    " };
            let pick = format!("{left}Level {} / {}{right}", selected + 1, game.levels.len());
            centered_text(&pick, center_x, y(0.52), small * 1.2, WHITE);
            let accent = Scene::for_level(selected).palette().top_light;
            centered_text(&game.level().name, center_x, y(0.52) + big * 1.1, big, accent);
            // Your record on this level, once you've finished it.
            if let Some(record) = save.record(&game.level().name).filter(|r| r.cleared) {
                let line = format!("Cleared     Best: {} / {} coins", record.best_coins, game.level().coins.len());
                centered_text(&line, center_x, y(0.52) + big * 1.1 + small * 1.6, small, COLOR_FLAG_ACTIVE);
            }

            // Blink the prompt: on for a second, off for a third of one.
            if game.fx.tick % 80 < 60 {
                centered_text("Press jump to start", center_x, y(0.8), small * 1.2, WHITE);
            }
            let hint = "Arrows / WASD: move     Space: jump     Esc: back here     M: mute     F1: debug";
            centered_text(hint, center_x, y(0.94), small * 0.8, COLOR_DUST);
            return;
        }
        Phase::Won => {
            let y = area_top_left.y + area_size.y * 0.4;
            centered_text("You win!", center_x, y, big * 1.5, COLOR_COIN_LIGHT);
            let coins = format!("Coins collected: {} / {}", game.coins_banked, game.coins_banked_possible);
            centered_text(&coins, center_x, y + big * 1.2, small * 1.2, WHITE);
            centered_text("Press jump to continue", center_x, y + big * 2.4, small, COLOR_DUST);
            return;
        }
        Phase::LevelComplete { .. } => {
            let y = area_top_left.y + area_size.y * 0.42;
            centered_text("Level complete!", center_x, y, big, COLOR_EXIT_LIGHT);
            let coins = format!("Coins {} / {}", game.coins_collected(), game.coins_taken.len());
            centered_text(&coins, center_x, y + big, small * 1.2, COLOR_COIN_LIGHT);
            if new_best {
                centered_text("New best!", center_x, y + big * 1.8, small * 1.2, COLOR_FLAG_ACTIVE);
            }
        }
        _ => {}
    }

    // Coin counter, top-right: a little coin icon and "3/12".
    let total = game.coins_taken.len();
    if total > 0 {
        let text = format!("{}/{}", game.coins_collected(), total);
        let width = measure_text(&text, None, small as u16, 1.0).width;
        let right = area_top_left.x + area_size.x - 6.0 * scale;
        let baseline = area_top_left.y + 12.0 * scale;
        outlined_text(&text, right - width, baseline, small, WHITE);
        let icon = vec2(right - width - 8.0 * scale, baseline - 6.0 * scale);
        draw_rectangle(icon.x - scale, icon.y - scale, 6.0 * scale, 8.0 * scale, COLOR_OUTLINE);
        draw_rectangle(icon.x, icon.y, 4.0 * scale, 6.0 * scale, COLOR_COIN);
        draw_rectangle(icon.x + 3.0 * scale, icon.y, scale, 6.0 * scale, COLOR_COIN_SHADE);
    }

    // Level name when a level starts, fading out over its last second.
    if game.title_frames > 0 && game.phase == Phase::Playing {
        let opacity = (game.title_frames as f32 / 60.0).min(1.0);
        let label = format!("Level {}", game.level_index + 1);
        let y = area_top_left.y + area_size.y * 0.3;
        centered_text(&label, center_x, y, small, Color::new(1.0, 1.0, 1.0, opacity));
        centered_text(&game.level().name, center_x, y + big, big, COLOR_COIN_LIGHT.with_alpha(opacity));
    }
}
