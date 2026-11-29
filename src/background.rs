//! Parallax background: a gradient sky with stars and a moon, then three layers of
//! silhouettes that scroll slower than the level the farther away they are.
//!
//! Everything is generated from deterministic noise, so the scenery is identical every
//! run and needs no image files.

use macroquad::color::Color;
use macroquad::math::{vec2, Vec2};
use macroquad::shapes::{draw_circle, draw_rectangle};

use crate::tuning::*;

/// Pseudo-random value in [0, 1) for integer `i`. Same inputs always give the same output.
pub fn hash(i: i32, seed: u32) -> f32 {
    // A standard integer mixing function: scrambles the bits so neighbouring inputs give
    // unrelated outputs.
    let mut x = (i as u32).wrapping_mul(0x27D4_EB2D) ^ seed.wrapping_mul(0x9E37_79B9);
    x ^= x >> 15;
    x = x.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 13;
    x = x.wrapping_mul(0xC2B2_AE35);
    x ^= x >> 16;
    (x >> 8) as f32 / (1u32 << 24) as f32
}

/// Pseudo-random value in [0, 1) for a 2D integer position, e.g. a tile.
pub fn hash2(x: i32, y: i32, seed: u32) -> f32 {
    hash(x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663), seed)
}

/// Smooth 1D noise in [0, 1): random values at whole numbers, eased in between.
fn smooth_noise(x: f32, seed: u32) -> f32 {
    let i = x.floor();
    let t = x - i;
    let t = t * t * (3.0 - 2.0 * t); // smoothstep, so hills have rounded tops
    let (a, b) = (hash(i as i32, seed), hash(i as i32 + 1, seed));
    a + (b - a) * t
}

/// Sky color at a given screen row (0 = top): top -> mid -> horizon.
fn sky_color(row: f32) -> Color {
    let t = row / VIEW_HEIGHT;
    if t < 0.5 {
        lerp_color(COLOR_SKY_TOP, COLOR_SKY_MID, t / 0.5)
    } else {
        lerp_color(COLOR_SKY_MID, COLOR_SKY_HORIZON, (t - 0.5) / 0.5)
    }
}

fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    Color::new(a.r + (b.r - a.r) * t, a.g + (b.g - a.g) * t, a.b + (b.b - a.b) * t, 1.0)
}

/// One scrolling layer's position: `factor` 0 = fixed to the screen (infinitely far),
/// 1 = moves with the level. Returns (horizontal scroll in px, vertical offset in px).
fn layer_offset(view_top_left: Vec2, level_size: Vec2, factor: f32) -> (f32, f32) {
    let scroll_x = (view_top_left.x * factor).round();
    // Layers sit at the bottom of the screen when the camera is at the bottom of the
    // level, and sink a little as the camera rises.
    let max_top = (level_size.y - VIEW_HEIGHT).max(0.0);
    let offset_y = ((max_top - view_top_left.y) * factor).round();
    (scroll_x, offset_y)
}

/// Draw the background. Call with the world camera active; `view_top_left` is the world
/// position of the screen's top-left corner.
pub fn draw_background(view_top_left: Vec2, level_size: Vec2, tick: u64) {
    let tl = view_top_left;

    // Sky: one 1-px band per row.
    for row in 0..VIEW_HEIGHT as i32 {
        draw_rectangle(tl.x, tl.y + row as f32, VIEW_WIDTH, 1.0, sky_color(row as f32));
    }

    // Stars in the upper sky, drifting very slightly. Each one is dimmed every so often
    // so they twinkle out of step with each other.
    let (star_scroll, _) = layer_offset(tl, level_size, 0.03);
    for i in 0..70 {
        let x = (hash(i, 1) * VIEW_WIDTH * 2.0 - star_scroll).rem_euclid(VIEW_WIDTH).floor();
        let y = (hash(i, 2) * hash(i, 3) * VIEW_HEIGHT * 0.65).floor(); // denser near the top
        let twinkle = (tick / 6 + (hash(i, 4) * 50.0) as u64) % 50 < 3;
        let brightness = if twinkle { 0.25 } else { 0.4 + 0.6 * hash(i, 5) };
        // Dim stars are blended toward the sky by hand rather than drawn translucent
        // (see the note at the top of render.rs).
        draw_rectangle(tl.x + x, tl.y + y, 1.0, 1.0, lerp_color(sky_color(y), COLOR_STAR, brightness));
    }

    // The moon is fixed on screen: it's so far away that it doesn't parallax at all.
    let moon = tl + vec2(VIEW_WIDTH * 0.78, VIEW_HEIGHT * 0.2);
    let glow = lerp_color(sky_color(moon.y - tl.y), COLOR_MOON, 0.15);
    draw_circle(moon.x, moon.y, 13.0, glow);
    draw_circle(moon.x, moon.y, 10.0, COLOR_MOON);
    draw_circle(moon.x + 3.0, moon.y - 2.0, 2.0, lerp_color(COLOR_MOON, COLOR_SKY_MID, 0.25)); // crater

    draw_hills(tl, level_size, 0.15, 100.0, 30.0, 70.0, 11, COLOR_HILLS_FAR);
    draw_pillars(tl, level_size, 0.35, COLOR_PILLARS_MID);
    draw_hills(tl, level_size, 0.6, 145.0, 22.0, 45.0, 12, COLOR_HILLS_NEAR);
}

/// Rolling hills: `base_y` is where the hill bottoms sit on screen (px from the top),
/// `height` how tall they get, `wavelength` roughly how wide each hill is.
#[allow(clippy::too_many_arguments)]
fn draw_hills(tl: Vec2, level_size: Vec2, factor: f32, base_y: f32, height: f32, wavelength: f32, seed: u32, color: Color) {
    let (scroll, offset_y) = layer_offset(tl, level_size, factor);
    const COLUMN: f32 = 2.0; // narrow columns so the outline looks smooth
    for col in 0..=(VIEW_WIDTH / COLUMN) as i32 {
        let screen_x = col as f32 * COLUMN;
        let world_x = screen_x + scroll;
        // Two octaves: big hills with smaller bumps on top.
        let n = 0.75 * smooth_noise(world_x / wavelength, seed) + 0.25 * smooth_noise(world_x / (wavelength * 0.3), seed + 7);
        let top = (base_y - n * height + offset_y).round();
        draw_rectangle(tl.x + screen_x, tl.y + top, COLUMN, VIEW_HEIGHT - top + 1.0, color);
    }
}

/// Ruined stone pillars of varying height, some missing, each with a wider cap.
fn draw_pillars(tl: Vec2, level_size: Vec2, factor: f32, color: Color) {
    let (scroll, offset_y) = layer_offset(tl, level_size, factor);
    const SPACING: f32 = 26.0;
    let first = (scroll / SPACING).floor() as i32 - 1;
    for i in first..=first + (VIEW_WIDTH / SPACING) as i32 + 2 {
        if hash(i, 21) < 0.3 {
            continue; // a gap in the row
        }
        let width = 8.0 + (hash(i, 22) * 8.0).floor();
        let height = 25.0 + (hash(i, 23) * 45.0).floor();
        let x = (i as f32 * SPACING - scroll + hash(i, 24) * 8.0).floor();
        let top = 150.0 - height + offset_y;
        draw_rectangle(tl.x + x, tl.y + top, width, VIEW_HEIGHT - top + 1.0, color);
        draw_rectangle(tl.x + x - 2.0, tl.y + top, width + 4.0, 3.0, color); // cap
        if hash(i, 25) < 0.5 {
            // A broken-off chunk on top of some pillars.
            draw_rectangle(tl.x + x + 1.0, tl.y + top - 4.0, (width * 0.5).floor(), 4.0, color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_is_deterministic_and_in_range() {
        for i in -500..500 {
            let h = hash(i, 3);
            assert!((0.0..1.0).contains(&h));
            assert_eq!(h, hash(i, 3));
        }
        assert_ne!(hash(1, 3), hash(2, 3));
    }

    #[test]
    fn smooth_noise_is_continuous() {
        // Small steps in x give small changes: no sudden cliffs in the hills.
        let mut prev = smooth_noise(0.0, 5);
        for step in 1..2000 {
            let n = smooth_noise(step as f32 * 0.01, 5);
            assert!((0.0..1.0).contains(&n));
            assert!((n - prev).abs() < 0.05);
            prev = n;
        }
    }

    #[test]
    fn layers_scroll_slower_than_the_level() {
        let level = vec2(1024.0, 256.0);
        let (near, _) = layer_offset(vec2(500.0, 0.0), level, 0.6);
        let (far, _) = layer_offset(vec2(500.0, 0.0), level, 0.15);
        assert!(far < near && near < 500.0);
        // At the bottom of the level there's no vertical offset.
        let (_, dy) = layer_offset(vec2(0.0, level.y - VIEW_HEIGHT), level, 0.6);
        assert_eq!(dy, 0.0);
    }
}
