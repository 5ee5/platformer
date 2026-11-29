//! F1 debug overlay: text readouts in screen space, collision boxes in world space.

use macroquad::prelude::*;

use crate::input::Input;
use crate::player::Player;
use crate::tuning::*;

/// Draw collision boxes. Call while the world camera is active.
pub fn draw_world(player: &Player) {
    draw_rectangle_lines(player.pos.x, player.pos.y, PLAYER_W, PLAYER_H, 1.0, COLOR_DEBUG_BOX);
}

/// Draw the text panel. Call while the default (screen-space) camera is active.
pub fn draw_text_panel(player: &Player, input: &Input) {
    let lines = [
        format!("FPS        {}", get_fps()),
        format!("pos        {:7.1} {:7.1}", player.pos.x, player.pos.y),
        format!("vel        {:7.1} {:7.1}", player.vel.x, player.vel.y),
        format!("grounded   {}", player.grounded),
        format!("jump held  {}", input.jump_held),
        format!("coyote     {:2} / {}", player.coyote_timer, COYOTE_FRAMES),
        format!("buffer     {:2} / {}", player.jump_buffer_timer, JUMP_BUFFER_FRAMES),
        format!("cut avail  {}", player.jump_cut_available),
    ];

    let line_h = 20.0;
    draw_rectangle(8.0, 8.0, 300.0, 12.0 + line_h * lines.len() as f32, Color::new(0.0, 0.0, 0.0, 0.6));
    for (i, line) in lines.iter().enumerate() {
        draw_text(line, 16.0, 28.0 + line_h * i as f32, 20.0, WHITE);
    }
}
