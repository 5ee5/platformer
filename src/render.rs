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
use crate::collision::{Tile, Tilemap};
use crate::effects::Particle;
use crate::enemy::{Enemy, EnemyKind};
use crate::platform::Platform;
use crate::player::Player;
use crate::theme::Palette;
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
pub fn draw_level(map: &Tilemap, view_top_left: Vec2, palette: &Palette, tick: u64) {
    let first_tx = (view_top_left.x / TILE_SIZE).floor() as i32;
    let first_ty = (view_top_left.y / TILE_SIZE).floor() as i32;
    let cols = (VIEW_WIDTH / TILE_SIZE) as i32 + 1;
    let rows = (VIEW_HEIGHT / TILE_SIZE) as i32 + 1;
    for ty in first_ty..=first_ty + rows {
        for tx in first_tx..=first_tx + cols {
            let inside_map = tx >= 0 && ty >= 0 && tx < map.width as i32 && ty < map.height as i32;
            if !inside_map {
                continue;
            }
            match map.tile(tx, ty) {
                Tile::Solid => draw_tile(map, tx, ty, palette),
                Tile::Spikes => draw_spikes(map, tx, ty),
                Tile::Lava => draw_lava(map, tx, ty, tick),
                Tile::Empty => {}
            }
        }
    }
}

/// One tile, shaded according to which of its sides are exposed, in the scene's colors.
/// Light comes from above: exposed tops get moss (or beach grass), exposed bottoms and right sides are in shadow, exposed
/// left sides catch a highlight. Tiles buried inside walls are darker, so the walkable
/// surface reads clearly.
fn draw_tile(map: &Tilemap, tx: i32, ty: i32, p: &Palette) {
    let (x, y) = (tx as f32 * TILE_SIZE, ty as f32 * TILE_SIZE);
    let s = TILE_SIZE;
    let open_above = !map.is_solid(tx, ty - 1);
    let open_below = !map.is_solid(tx, ty + 1);
    let open_left = !map.is_solid(tx - 1, ty);
    let open_right = !map.is_solid(tx + 1, ty);
    let buried = !(open_above || open_below || open_left || open_right);

    rect(x, y, s, s, if buried { p.tile_deep } else { p.tile });

    // A couple of specks per tile at random spots, so the stone isn't flat.
    for k in 0..2 {
        if hash2(tx, ty, 40 + k) < 0.6 {
            let sx = x + 2.0 + (hash2(tx, ty, 50 + k) * 11.0).floor();
            let sy = y + 4.0 + (hash2(tx, ty, 60 + k) * 9.0).floor();
            let color = if buried { p.tile } else { p.tile_speck };
            rect(sx, sy, 2.0, 1.0, color);
        }
    }

    if open_left {
        rect(x, y, 1.0, s, p.tile_light_edge);
    }
    if open_right {
        rect(x + s - 1.0, y, 1.0, s, p.tile_shadow);
    }
    if open_below {
        rect(x, y + s - 2.0, s, 2.0, p.tile_shadow);
    }
    if open_above {
        rect(x, y, s, 3.0, p.top);
        rect(x, y, s, 1.0, p.top_light);
        for col in 0..s as i32 {
            let h = hash2(tx * 16 + col, ty, 70);
            if h < 0.2 {
                // Moss dripping a little further down the face.
                rect(x + col as f32, y + 3.0, 1.0, if h < 0.07 { 2.0 } else { 1.0 }, p.top);
            } else if h > 0.85 {
                // Grass tufts poking up above the surface (purely decorative; they
                // stick out into empty space but have no collision).
                rect(x + col as f32, y - 1.0, 1.0, 1.0, p.top_light);
                if h > 0.95 {
                    rect(x + col as f32, y - 2.0, 1.0, 1.0, p.top_light);
                }
            }
        }
    }
}

/// Two metal teeth per tile, pointing up from the floor (or down from a ceiling).
/// Each row of a tooth is one rectangle, narrowing toward the tip.
fn draw_spikes(map: &Tilemap, tx: i32, ty: i32) {
    let (x, y) = (tx as f32 * TILE_SIZE, ty as f32 * TILE_SIZE);
    let down = map.spikes_point_down(tx, ty);
    // Row 0 is the base; widths shrink 8, 6, 6, 4, 4, 2, 2.
    let rows = 7;
    for tooth in 0..2 {
        let tooth_x = x + tooth as f32 * 8.0;
        for r in 0..=rows {
            let row_y = if down { y + r as f32 } else { y + TILE_SIZE - 1.0 - r as f32 };
            if r == rows {
                // One dark pixel caps the tip, as part of the outline.
                rect(tooth_x + 3.0, row_y, 2.0, 1.0, COLOR_OUTLINE);
                continue;
            }
            let w = 8.0 - 2.0 * ((r + 1) / 2) as f32;
            let left = tooth_x + (8.0 - w) / 2.0;
            rect(left - 1.0, row_y, w + 2.0, 1.0, COLOR_OUTLINE);
            rect(left, row_y, (w / 2.0).max(1.0), 1.0, COLOR_SPIKE);
            if w > 2.0 {
                rect(left + w / 2.0, row_y, w / 2.0, 1.0, COLOR_SPIKE_SHADE);
            }
        }
    }
}

/// Lava: a pool that darkens with depth, a bright surface a couple of pixels down from
/// the tile's top (the rest is glowing air), ripples drifting along the surface, and
/// bubbles that rise and pop.
fn draw_lava(map: &Tilemap, tx: i32, ty: i32, tick: u64) {
    let (x, y) = (tx as f32 * TILE_SIZE, ty as f32 * TILE_SIZE);
    let s = TILE_SIZE;
    let surface = map.tile(tx, ty - 1) != Tile::Lava;
    if !surface {
        rect(x, y, s, s / 2.0, COLOR_LAVA);
        rect(x, y + s / 2.0, s, s / 2.0, COLOR_LAVA_DEEP);
        return;
    }
    rect(x, y + 2.0, s, 6.0, COLOR_LAVA);
    rect(x, y + 8.0, s, s - 8.0, COLOR_LAVA_DEEP);
    rect(x, y + 2.0, s, 2.0, COLOR_LAVA_BRIGHT);
    // Ripples: short bright streaks sliding along the surface, at a different speed in
    // each tile so the pool doesn't move in lockstep.
    for k in 0..2 {
        let speed = 3 + (hash2(tx, ty, 80 + k) * 4.0) as u64;
        let offset = (hash2(tx, ty, 82 + k) * 16.0) as u64;
        let px = ((tick / speed + offset) % 14) as f32;
        rect(x + px, y + 2.0, 3.0, 1.0, COLOR_LAVA_GLOW);
    }
    // A bubble every couple of seconds: rises through the pool, then pops on top.
    let period = 100 + (hash2(tx, ty, 84) * 80.0) as u64;
    let phase = (tick + (hash2(tx, ty, 85) * 200.0) as u64) % period;
    let bx = x + 2.0 + (hash2(tx, ty, 86) * 10.0).floor();
    if phase < 24 {
        rect(bx, y + 12.0 - (phase / 4) as f32, 2.0, 2.0, COLOR_LAVA_BRIGHT);
    } else if phase < 30 {
        rect(bx - 1.0, y + 1.0, 1.0, 1.0, COLOR_LAVA_GLOW); // pop
        rect(bx + 2.0, y, 1.0, 1.0, COLOR_LAVA_GLOW);
    }
}

// --- Level objects -------------------------------------------------------------------

/// A spinning coin: it narrows and widens like it's turning, and bobs slightly.
/// `index` staggers the animation so coins don't all spin in lockstep.
pub fn draw_coin(center: Vec2, index: usize, tick: u64) {
    let frame = (tick / 7 + index as u64 * 3) % 4;
    let w: f32 = [6.0, 4.0, 2.0, 4.0][frame as usize];
    let bob = if (tick / 24 + index as u64).is_multiple_of(2) { 0.0 } else { -1.0 };
    let (cx, top) = (center.x.floor(), (center.y - 3.0 + bob).floor());
    let left = cx - (w / 2.0).floor();
    rect(left - 1.0, top - 1.0, w + 2.0, 8.0, COLOR_OUTLINE);
    rect(left, top, w, 6.0, COLOR_COIN);
    if w > 2.0 {
        rect(left + w - 1.0, top, 1.0, 6.0, COLOR_COIN_SHADE);
        rect(left, top, 1.0, 2.0, COLOR_COIN_LIGHT);
    }
}

pub fn draw_platform(platform: &Platform, alpha: f32, camera_fraction: Vec2) {
    let pos = snap(platform.prev_pos.lerp(platform.pos, alpha), camera_fraction);
    let (w, h) = (platform.size.x, platform.size.y);
    rect(pos.x - 1.0, pos.y - 1.0, w + 2.0, h + 2.0, COLOR_OUTLINE);
    rect(pos.x, pos.y, w, h, COLOR_PLATFORM);
    rect(pos.x, pos.y, w, 1.0, COLOR_PLATFORM_LIGHT);
    rect(pos.x, pos.y + h - 2.0, w, 2.0, COLOR_PLATFORM_SHADE);
    // Plank seams every 8 px, and a bolt at each end.
    let mut seam = 8.0;
    while seam < w {
        rect(pos.x + seam, pos.y + 1.0, 1.0, h - 3.0, COLOR_PLATFORM_SHADE);
        seam += 8.0;
    }
    rect(pos.x + 2.0, pos.y + 2.0, 1.0, 1.0, COLOR_OUTLINE);
    rect(pos.x + w - 3.0, pos.y + 2.0, 1.0, 1.0, COLOR_OUTLINE);
}

/// A flag on a pole. Grey and drooping until touched, then green and waving.
pub fn draw_checkpoint(feet: Vec2, active: bool, tick: u64) {
    let pole_x = feet.x.floor();
    let top = feet.y - CHECKPOINT_H;
    rect(pole_x - 1.0, top - 1.0, 3.0, CHECKPOINT_H + 1.0, COLOR_OUTLINE);
    rect(pole_x, top, 1.0, CHECKPOINT_H, COLOR_FLAG_POLE);
    rect(pole_x - 2.0, feet.y - 2.0, 5.0, 2.0, COLOR_OUTLINE); // base
    if active {
        // Two frames of a wave: the flag's tip lifts a pixel on alternate frames.
        let wave = if (tick / 10).is_multiple_of(2) { 0.0 } else { 1.0 };
        rect(pole_x + 1.0, top, 7.0, 5.0, COLOR_OUTLINE);
        rect(pole_x + 1.0, top + 1.0, 5.0, 3.0, COLOR_FLAG_ACTIVE);
        rect(pole_x + 6.0, top + 1.0 + wave, 1.0, 2.0, COLOR_FLAG_ACTIVE);
    } else {
        rect(pole_x + 1.0, top + 1.0, 4.0, 7.0, COLOR_OUTLINE);
        rect(pole_x + 1.0, top + 2.0, 3.0, 5.0, COLOR_FLAG_IDLE);
    }
}

/// The exit: a stone doorway filled with shimmering light.
pub fn draw_exit(feet: Vec2, tick: u64) {
    let (w, h) = (EXIT_W, EXIT_H);
    let x = (feet.x - w / 2.0).floor();
    let y = feet.y - h;
    rect(x - 1.0, y + 1.0, w + 2.0, h - 1.0, COLOR_OUTLINE);
    rect(x + 1.0, y - 1.0, w - 2.0, 2.0, COLOR_OUTLINE); // rounded top corners
    rect(x, y + 1.0, w, h - 1.0, COLOR_EXIT_FRAME);
    rect(x + 1.0, y, w - 2.0, 1.0, COLOR_EXIT_FRAME);
    let (ix, iy, iw, ih) = (x + 3.0, y + 3.0, w - 6.0, h - 3.0);
    rect(ix, iy, iw, ih, COLOR_EXIT_GLOW);
    // Bright bands drifting upward through the doorway.
    for k in 0..3u64 {
        let band = ((tick / 3 + k * 7) % ih as u64) as f32;
        rect(ix, iy + ih - 1.0 - band, iw, 1.0, COLOR_EXIT_LIGHT);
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

pub fn draw_enemy(enemy: &Enemy, alpha: f32, camera_fraction: Vec2, tick: u64) {
    let pos = snap(enemy.prev_pos.lerp(enemy.pos, alpha), camera_fraction);
    let (body, shade) = match enemy.kind {
        EnemyKind::Walker => (COLOR_ENEMY, COLOR_ENEMY_SHADE),
        EnemyKind::Spiky => (COLOR_SPIKY, COLOR_SPIKY_SHADE),
        EnemyKind::Flyer => (COLOR_FLYER, COLOR_FLYER_SHADE),
    };
    let size = enemy.size();

    if !enemy.is_alive() {
        // Squashed flat, with its eyes as two dots.
        let (x, w, h) = (pos.x, size.x, 4.0);
        let y = pos.y + size.y - h;
        rect(x - 2.0, y - 1.0, w + 4.0, h + 1.0, COLOR_OUTLINE);
        rect(x - 1.0, y, w + 2.0, h - 1.0, shade);
        rect(x + 4.0, y + 1.0, 1.0, 1.0, COLOR_EYE);
        rect(x + w - 5.0, y + 1.0, 1.0, 1.0, COLOR_EYE);
        return;
    }

    match enemy.kind {
        EnemyKind::Walker => {
            draw_walker(pos, enemy.dir, body, shade);
        }
        EnemyKind::Spiky => {
            let bob = draw_walker(pos, enemy.dir, body, shade);
            // Three metal spikes along its back, sticking up out of the body.
            for k in 0..3 {
                let sx = pos.x + 1.0 + k as f32 * 4.5;
                let top = pos.y + bob - 4.0;
                rect(sx, top + 1.0, 4.0, 3.0, COLOR_OUTLINE);
                rect(sx + 1.0, top, 2.0, 1.0, COLOR_OUTLINE);
                rect(sx + 1.0, top + 1.0, 1.0, 3.0, COLOR_SPIKE);
                rect(sx + 2.0, top + 2.0, 1.0, 2.0, COLOR_SPIKE_SHADE);
            }
        }
        EnemyKind::Flyer => draw_flyer(pos, enemy.dir, tick, body, shade),
    }
}

/// A walker (or spiky) body with stepping feet and grumpy eyes. Returns how far the
/// body bobbed down this frame (0 or 1 px), so things drawn on top can follow it.
fn draw_walker(pos: Vec2, dir: f32, body: Color, shade: Color) -> f32 {
    let (x, w) = (pos.x, ENEMY_W);
    // Body bobs down a pixel on alternate steps; the feet (bottom 2 rows) take turns.
    let step = step_phase(pos.x, 3.0);
    let bob = if step { 1.0 } else { 0.0 };
    let body_h = ENEMY_H - 2.0;
    let y = pos.y + bob;
    rect(x - 1.0, y - 1.0, w + 2.0, body_h + 2.0, COLOR_OUTLINE);
    rect(x, y, w, body_h, body);
    rect(x, y + body_h - 2.0, w, 2.0, shade);

    let feet_y = pos.y + ENEMY_H - 2.0;
    let (lift_left, lift_right) = if step { (1.0, 0.0) } else { (0.0, 1.0) };
    rect(x + 1.0, feet_y - lift_left, 4.0, 2.0, COLOR_OUTLINE);
    rect(x + w - 5.0, feet_y - lift_right, 4.0, 2.0, COLOR_OUTLINE);

    // Grumpy eyes: the top row of each eye is covered by a dark "eyelid".
    let eyes_x = if dir > 0.0 { x + w - 9.0 } else { x + 2.0 };
    let eye_y = y + 2.0;
    for ex in [eyes_x, eyes_x + 4.0] {
        rect(ex, eye_y, 3.0, 3.0, COLOR_EYE);
        rect(ex, eye_y, 3.0, 1.0, COLOR_OUTLINE);
        let pupil_x = if dir > 0.0 { ex + 2.0 } else { ex };
        rect(pupil_x, eye_y + 1.0, 1.0, 2.0, COLOR_PUPIL);
    }
    bob
}

/// A round flying body with one big eye and flapping wings, bobbing gently in the air.
/// (The bob is only drawn; the collision box doesn't move with it.)
fn draw_flyer(pos: Vec2, dir: f32, tick: u64, body: Color, shade: Color) {
    let (w, h) = (FLYER_W, FLYER_H);
    let bob = if (tick / 15).is_multiple_of(2) { 0.0 } else { 1.0 };
    let (x, y) = (pos.x, pos.y + bob);
    // Wings: up on one frame, down the next.
    let wings_up = (tick / 5).is_multiple_of(2);
    let wing_y = if wings_up { y - 3.0 } else { y + 3.0 };
    for wx in [x - 4.0, x + w] {
        rect(wx, wing_y, 4.0, 4.0, COLOR_OUTLINE);
        rect(wx + 1.0, wing_y + 1.0, 2.0, 2.0, COLOR_WING);
    }
    // Body with the corners cut off, so it reads as round.
    rect(x, y - 1.0, w, h + 2.0, COLOR_OUTLINE);
    rect(x - 1.0, y, w + 2.0, h, COLOR_OUTLINE);
    rect(x + 1.0, y, w - 2.0, h, body);
    rect(x, y + 1.0, w, h - 2.0, body);
    rect(x + 1.0, y + h - 3.0, w - 2.0, 2.0, shade);
    // One big eye toward the way it's flying.
    let ex = if dir > 0.0 { x + w - 7.0 } else { x + 2.0 };
    rect(ex, y + 2.0, 5.0, 4.0, COLOR_EYE);
    let px = if dir > 0.0 { ex + 3.0 } else { ex };
    rect(px, y + 3.0, 2.0, 2.0, COLOR_PUPIL);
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
