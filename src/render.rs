//! Drawing the level, characters and particles. All coordinates are rounded to whole
//! pixels, because the game is drawn at low resolution and scaled up: anything between
//! pixels would blur or shimmer.
//!
//! Everything drawn into the low-res image is fully opaque. macroquad's blending also
//! lowers the image's own alpha wherever something translucent is drawn, and those
//! spots would then show up darker when the image is put on the (black) window. So
//! fades are done by blending colors by hand or by shrinking, never with alpha.

use macroquad::color::Color;
use macroquad::math::{vec2, Vec2};
use macroquad::shapes::draw_rectangle;

use crate::background::hash2;
use crate::collision::Tilemap;
use crate::effects::Particle;
use crate::enemy::Enemy;
use crate::player::Player;
use crate::tuning::*;

/// The camera's top-left corner snapped to whole pixels, plus the fraction that was
/// rounded away (between -0.5 and 0.5 on each axis).
pub fn view_origin(exact_top_left: Vec2) -> (Vec2, Vec2) {
    let snapped = exact_top_left.round();
    (snapped, exact_top_left - snapped)
}

/// Whole-pixel draw position for something that moves (player, enemies, particles).
///
/// Subtracting the camera's rounded-away fraction first means we effectively round the
/// *on-screen* position. Rounding the world position and the camera separately would
/// make a character that the camera is trailing hop back and forth by a pixel, because
/// the two roundings flip at different moments.
pub fn snap(world_pos: Vec2, camera_fraction: Vec2) -> Vec2 {
    (world_pos - camera_fraction).round()
}

/// A filled rectangle at whole-pixel coordinates.
fn rect(x: f32, y: f32, w: f32, h: f32, color: Color) {
    draw_rectangle(x.round(), y.round(), w.round(), h.round(), color);
}

// --- Level ---------------------------------------------------------------------------

/// Draw the tiles that are on screen.
pub fn draw_level(map: &Tilemap, view_top_left: Vec2) {
    let first_tx = (view_top_left.x / TILE_SIZE).floor() as i32;
    let first_ty = (view_top_left.y / TILE_SIZE).floor() as i32;
    let cols = (VIEW_WIDTH / TILE_SIZE) as i32 + 1;
    let rows = (VIEW_HEIGHT / TILE_SIZE) as i32 + 1;
    for ty in first_ty..=first_ty + rows {
        for tx in first_tx..=first_tx + cols {
            let inside_map = tx >= 0 && ty >= 0 && tx < map.width as i32 && ty < map.height as i32;
            if inside_map && map.is_solid(tx, ty) {
                draw_tile(map, tx, ty);
            }
        }
    }
}

/// One stone tile, shaded according to which of its sides are exposed. Light comes from
/// above: exposed tops get moss, exposed bottoms and right sides are in shadow, exposed
/// left sides catch a highlight. Tiles buried inside walls are darker, so the walkable
/// surface reads clearly.
fn draw_tile(map: &Tilemap, tx: i32, ty: i32) {
    let (x, y) = (tx as f32 * TILE_SIZE, ty as f32 * TILE_SIZE);
    let s = TILE_SIZE;
    let open_above = !map.is_solid(tx, ty - 1);
    let open_below = !map.is_solid(tx, ty + 1);
    let open_left = !map.is_solid(tx - 1, ty);
    let open_right = !map.is_solid(tx + 1, ty);
    let buried = !(open_above || open_below || open_left || open_right);

    rect(x, y, s, s, if buried { COLOR_TILE_DEEP } else { COLOR_TILE });

    // A couple of specks per tile at random spots, so the stone isn't flat.
    for k in 0..2 {
        if hash2(tx, ty, 40 + k) < 0.6 {
            let sx = x + 2.0 + (hash2(tx, ty, 50 + k) * 11.0).floor();
            let sy = y + 4.0 + (hash2(tx, ty, 60 + k) * 9.0).floor();
            let color = if buried { COLOR_TILE } else { COLOR_TILE_SPECK };
            rect(sx, sy, 2.0, 1.0, color);
        }
    }

    if open_left {
        rect(x, y, 1.0, s, COLOR_TILE_LIGHT_EDGE);
    }
    if open_right {
        rect(x + s - 1.0, y, 1.0, s, COLOR_TILE_SHADOW);
    }
    if open_below {
        rect(x, y + s - 2.0, s, 2.0, COLOR_TILE_SHADOW);
    }
    if open_above {
        rect(x, y, s, 3.0, COLOR_MOSS);
        rect(x, y, s, 1.0, COLOR_MOSS_LIGHT);
        for col in 0..s as i32 {
            let h = hash2(tx * 16 + col, ty, 70);
            if h < 0.2 {
                // Moss dripping a little further down the face.
                rect(x + col as f32, y + 3.0, 1.0, if h < 0.07 { 2.0 } else { 1.0 }, COLOR_MOSS);
            } else if h > 0.85 {
                // Grass tufts poking up above the surface (purely decorative; they
                // stick out into empty space but have no collision).
                rect(x + col as f32, y - 1.0, 1.0, 1.0, COLOR_MOSS_LIGHT);
                if h > 0.95 {
                    rect(x + col as f32, y - 2.0, 1.0, 1.0, COLOR_MOSS_LIGHT);
                }
            }
        }
    }
}

// --- Characters ----------------------------------------------------------------------

/// Draw the player at its interpolated position, with squash & stretch from `scale`.
pub fn draw_player(player: &Player, scale: Vec2, alpha: f32, tick: u64, camera_fraction: Vec2) {
    let pos = snap(player.prev_pos.lerp(player.pos, alpha), camera_fraction);

    // Scale around the bottom-center, so squashing keeps the feet planted.
    let w = (PLAYER_W * scale.x).round();
    let mut h = (PLAYER_H * scale.y).round();
    let running = player.grounded && player.vel.x.abs() > 20.0;
    if running && step_phase(pos.x, 6.0) {
        h -= 1.0; // a 1-px bob on alternate steps
    }
    let center_x = (pos.x + PLAYER_W / 2.0).floor();
    let bottom = pos.y + PLAYER_H;
    let x = center_x - (w / 2.0).floor();
    let y = bottom - h;

    rect(x - 1.0, y - 1.0, w + 2.0, h + 2.0, COLOR_OUTLINE);
    rect(x, y, w, h, COLOR_PLAYER);
    rect(x, y + h - 3.0, w, 3.0, COLOR_PLAYER_SHADE);

    // Eyes sit toward the facing side. Pupils glance up while rising and down while
    // falling, and every so often the eyes blink shut.
    let f = player.facing;
    let eyes_x = if f > 0.0 { center_x - 1.0 } else { center_x - 5.0 };
    let eye_y = y + (h * 0.22).round().max(2.0);
    let blinking = tick % BLINK_INTERVAL_FRAMES < BLINK_FRAMES;
    for ex in [eyes_x, eyes_x + 4.0] {
        if blinking {
            rect(ex, eye_y + 1.0, 2.0, 1.0, COLOR_PUPIL);
            continue;
        }
        rect(ex, eye_y, 2.0, 3.0, COLOR_EYE);
        let pupil_x = if f > 0.0 { ex + 1.0 } else { ex };
        let pupil_y = if player.vel.y < -60.0 { eye_y } else { eye_y + 1.0 };
        rect(pupil_x, pupil_y, 1.0, 2.0, COLOR_PUPIL);
    }
}

pub fn draw_enemy(enemy: &Enemy, alpha: f32, camera_fraction: Vec2) {
    let pos = snap(enemy.prev_pos.lerp(enemy.pos, alpha), camera_fraction);
    let (x, w) = (pos.x, ENEMY_W);

    if !enemy.is_alive() {
        // Squashed flat, with its eyes as two dots.
        let h = 4.0;
        let y = pos.y + ENEMY_H - h;
        rect(x - 2.0, y - 1.0, w + 4.0, h + 1.0, COLOR_OUTLINE);
        rect(x - 1.0, y, w + 2.0, h - 1.0, COLOR_ENEMY_SHADE);
        rect(x + 4.0, y + 1.0, 1.0, 1.0, COLOR_EYE);
        rect(x + w - 5.0, y + 1.0, 1.0, 1.0, COLOR_EYE);
        return;
    }

    // Body bobs down a pixel on alternate steps; the feet (bottom 2 rows) take turns.
    let step = step_phase(pos.x, 3.0);
    let bob = if step { 1.0 } else { 0.0 };
    let body_h = ENEMY_H - 2.0;
    let y = pos.y + bob;
    rect(x - 1.0, y - 1.0, w + 2.0, body_h + 2.0, COLOR_OUTLINE);
    rect(x, y, w, body_h, COLOR_ENEMY);
    rect(x, y + body_h - 2.0, w, 2.0, COLOR_ENEMY_SHADE);

    let feet_y = pos.y + ENEMY_H - 2.0;
    let (lift_left, lift_right) = if step { (1.0, 0.0) } else { (0.0, 1.0) };
    rect(x + 1.0, feet_y - lift_left, 4.0, 2.0, COLOR_OUTLINE);
    rect(x + w - 5.0, feet_y - lift_right, 4.0, 2.0, COLOR_OUTLINE);

    // Grumpy eyes: the top row of each eye is covered by a dark "eyelid".
    let d = enemy.dir;
    let eyes_x = if d > 0.0 { x + w - 9.0 } else { x + 2.0 };
    let eye_y = y + 2.0;
    for ex in [eyes_x, eyes_x + 4.0] {
        rect(ex, eye_y, 3.0, 3.0, COLOR_EYE);
        rect(ex, eye_y, 3.0, 1.0, COLOR_OUTLINE);
        let pupil_x = if d > 0.0 { ex + 2.0 } else { ex };
        rect(pupil_x, eye_y + 1.0, 1.0, 2.0, COLOR_PUPIL);
    }
}

/// Alternates between false and true every `stride` px of horizontal position. Ties a
/// walk cycle to distance covered, so it speeds up and slows down with the character.
fn step_phase(x: f32, stride: f32) -> bool {
    (x / stride).floor().rem_euclid(2.0) == 1.0
}

// --- Particles -----------------------------------------------------------------------

pub fn draw_particles(particles: &[Particle], camera_fraction: Vec2) {
    for p in particles {
        // Shrink away over the last half of the particle's life (see the note at the
        // top of this file about why it doesn't fade with alpha).
        let size = (p.size * (p.life_left() * 2.0).min(1.0)).ceil();
        let pos = snap(p.pos - vec2(size, size) / 2.0, camera_fraction);
        rect(pos.x, pos.y, size, size, p.color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::FollowCamera;
    use crate::game::VIEW_SIZE;

    /// The player runs at full speed with the camera trailing behind. For a fixed
    /// interpolation alpha, the player's on-screen x should only ever move one way as
    /// the camera's lag grows to its steady value: never hop back a pixel.
    #[test]
    fn running_player_does_not_flicker_on_screen() {
        let level = vec2(100_000.0, 1000.0);
        let mut x = 500.0;
        let mut camera = FollowCamera::new(vec2(x, 500.0), VIEW_SIZE, level);
        let alphas = [0.0, 0.25, 0.5, 0.75];
        let mut last_screen_x = [f32::MIN; 4];
        for _ in 0..300 {
            let prev_x = x;
            x += MAX_RUN_SPEED * DT;
            camera.update(vec2(x, 500.0), VIEW_SIZE, level);
            for (i, &alpha) in alphas.iter().enumerate() {
                let player_x = prev_x + (x - prev_x) * alpha;
                let center = camera.prev_center.lerp(camera.center, alpha);
                let (snapped, fraction) = view_origin(center - VIEW_SIZE / 2.0);
                let screen_x = snap(vec2(player_x, 0.0), fraction).x - snapped.x;
                assert!(screen_x >= last_screen_x[i], "hopped back from {} to {screen_x}", last_screen_x[i]);
                last_screen_x[i] = screen_x;
            }
        }
    }

    #[test]
    fn standing_on_a_tile_lines_up_with_it() {
        // Feet at a whole-pixel y (as they are when standing) must land exactly on the
        // tile's top edge on screen, whatever the camera's fraction.
        for frac in [-0.49, -0.2, 0.0, 0.3, 0.49] {
            let (snapped, fraction) = view_origin(vec2(0.0, 100.0 + frac));
            let feet_on_screen = snap(vec2(0.0, 160.0), fraction).y - snapped.y;
            let tile_top_on_screen = 160.0 - snapped.y;
            assert_eq!(feet_on_screen, tile_top_on_screen);
        }
    }
}
