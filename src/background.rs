//! Parallax backgrounds: a gradient sky, then layers of scenery that scroll slower than
//! the level the farther away they are. Each scene (theme.rs) has its own scenery:
//! - Dusk ruins: stars, a moon, far hills, broken pillars, near hills.
//! - Beach: a sun, drifting clouds, the sea with distant islands, palm trees, dunes.
//! - Lava caves: stalactites, a glowing lava sea far below, rock spires lit by it,
//!   embers drifting up, jagged rocks.
//! - Sky city: a low sunset sun, distant floating islands, city spires with lit
//!   windows, and a sea of clouds below.
//!
//! Everything is generated from deterministic noise, so the scenery is identical every
//! run and needs no image files. Every color drawn is opaque; where something should
//! look faint it's blended toward the sky by hand (see the note at the top of render.rs).

use macroquad::color::Color;
use macroquad::math::{vec2, Vec2};
use macroquad::shapes::{draw_circle, draw_rectangle};

use crate::theme::*;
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
fn sky_color(palette: &Palette, row: f32) -> Color {
    let t = (row / VIEW_HEIGHT).clamp(0.0, 1.0);
    if t < 0.5 {
        lerp_color(palette.sky_top, palette.sky_mid, t / 0.5)
    } else {
        lerp_color(palette.sky_mid, palette.sky_horizon, (t - 0.5) / 0.5)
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
pub fn draw_background(scene: Scene, view_top_left: Vec2, level_size: Vec2, tick: u64) {
    let tl = view_top_left;
    let palette = scene.palette();

    // Sky: one 1-px band per row.
    for row in 0..VIEW_HEIGHT as i32 {
        draw_rectangle(tl.x, tl.y + row as f32, VIEW_WIDTH, 1.0, sky_color(palette, row as f32));
    }

    match scene {
        Scene::DuskRuins => {
            draw_stars(tl, level_size, tick, palette);
            draw_sky_light(tl, palette, vec2(0.78, 0.2), 10.0, true);
            draw_hills(tl, level_size, Hills { factor: 0.15, base_y: 100.0, height: 30.0, wavelength: 70.0, seed: 11 }, VIEW_HEIGHT, palette.far);
            draw_pillars(tl, level_size, 0.35, palette.mid);
            draw_hills(tl, level_size, Hills { factor: 0.6, base_y: 145.0, height: 22.0, wavelength: 45.0, seed: 12 }, VIEW_HEIGHT, palette.near);
        }
        Scene::Beach => {
            draw_sky_light(tl, palette, vec2(0.22, 0.2), 11.0, false);
            draw_clouds(tl, level_size, tick);
            let horizon = draw_sea(tl, level_size, tick);
            draw_islands(tl, level_size, horizon, palette.far);
            draw_palms(tl, level_size, 0.35, palette.mid);
            draw_hills(tl, level_size, Hills { factor: 0.6, base_y: 160.0, height: 14.0, wavelength: 60.0, seed: 31 }, VIEW_HEIGHT, palette.near);
        }
        Scene::LavaCaves => {
            draw_lava_sea(tl, level_size, tick);
            draw_stalactites(tl, level_size, 0.15, palette.far);
            draw_embers(tl, level_size, tick, palette);
            draw_spires(tl, level_size, 0.35, palette);
            draw_jagged_rocks(tl, level_size, palette.near);
        }
        Scene::SkyCity => {
            draw_sky_light(tl, palette, vec2(0.7, 0.66), 18.0, false);
            draw_cloud_sea(tl, level_size, tick, 0.12, 132.0, 0.55, palette);
            draw_floating_isles(tl, level_size, 0.18, palette.far);
            draw_city_spires(tl, level_size, 0.35, palette.mid);
            draw_cloud_sea(tl, level_size, tick, 0.6, 156.0, 1.0, palette);
        }
    }
}

// --- Shared pieces --------------------------------------------------------------------

/// The moon or the sun, fixed on screen: it's so far away that it doesn't parallax.
/// `at` is a fraction of the screen size. Two rings of glow are blended toward the sky.
fn draw_sky_light(tl: Vec2, palette: &Palette, at: Vec2, radius: f32, crater: bool) {
    let c = tl + at * vec2(VIEW_WIDTH, VIEW_HEIGHT);
    let sky = sky_color(palette, c.y - tl.y);
    draw_circle(c.x, c.y, radius + 6.0, lerp_color(sky, palette.sky_light, 0.12));
    draw_circle(c.x, c.y, radius + 3.0, lerp_color(sky, palette.sky_light, 0.3));
    draw_circle(c.x, c.y, radius, palette.sky_light);
    if crater {
        draw_circle(c.x + 3.0, c.y - 2.0, 2.0, lerp_color(palette.sky_light, palette.sky_mid, 0.25));
    }
}

/// A row of rolling hills: `base_y` is where hill bottoms sit on screen (px from the
/// top) when the camera is at the bottom of the level, `height` how tall they get,
/// `wavelength` roughly how wide each hill is.
struct Hills {
    factor: f32,
    base_y: f32,
    height: f32,
    wavelength: f32,
    seed: u32,
}

impl Hills {
    /// Height of the hills (0..1) at a horizontal position in the layer.
    fn noise(&self, x: f32) -> f32 {
        // Two octaves: big hills with smaller bumps on top.
        0.75 * smooth_noise(x / self.wavelength, self.seed) + 0.25 * smooth_noise(x / (self.wavelength * 0.3), self.seed + 7)
    }
}

/// Draw hills from their outline down to `bottom` (screen px from the top).
fn draw_hills(tl: Vec2, level_size: Vec2, hills: Hills, bottom: f32, color: Color) {
    let (scroll, offset_y) = layer_offset(tl, level_size, hills.factor);
    const COLUMN: f32 = 2.0; // narrow columns so the outline looks smooth
    for col in 0..=(VIEW_WIDTH / COLUMN) as i32 {
        let screen_x = col as f32 * COLUMN;
        let top = (hills.base_y - hills.noise(screen_x + scroll) * hills.height + offset_y).round();
        draw_rectangle(tl.x + screen_x, tl.y + top, COLUMN, bottom - top + 1.0, color);
    }
}

// --- Dusk ruins -----------------------------------------------------------------------

/// Stars in the upper sky, drifting very slightly. Each one is dimmed every so often so
/// they twinkle out of step with each other.
fn draw_stars(tl: Vec2, level_size: Vec2, tick: u64, palette: &Palette) {
    let (star_scroll, _) = layer_offset(tl, level_size, 0.03);
    for i in 0..70 {
        let x = (hash(i, 1) * VIEW_WIDTH * 2.0 - star_scroll).rem_euclid(VIEW_WIDTH).floor();
        let y = (hash(i, 2) * hash(i, 3) * VIEW_HEIGHT * 0.65).floor(); // denser near the top
        let twinkle = (tick / 6 + (hash(i, 4) * 50.0) as u64) % 50 < 3;
        let brightness = if twinkle { 0.25 } else { 0.4 + 0.6 * hash(i, 5) };
        draw_rectangle(tl.x + x, tl.y + y, 1.0, 1.0, lerp_color(sky_color(palette, y), DUSK_STAR, brightness));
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

// --- Beach ----------------------------------------------------------------------------

/// Puffy clouds made of overlapping circles on a flat base, drifting slowly sideways.
fn draw_clouds(tl: Vec2, level_size: Vec2, tick: u64) {
    let (scroll, _) = layer_offset(tl, level_size, 0.08);
    let span = VIEW_WIDTH + 80.0; // clouds wrap around over this width
    for i in 0..7 {
        let size = (7.0 + hash(i, 41) * 7.0).floor();
        let drift = tick as f32 * DT * (2.0 + hash(i, 42) * 3.0); // px, a few per second
        let x = ((hash(i, 43) * span - scroll - drift).rem_euclid(span) - 40.0).floor();
        let y = (12.0 + hash(i, 44) * 50.0).floor();
        let (px, py) = (tl.x + x, tl.y + y);
        // Shaded underside first, then the white puffs on top of it.
        draw_rectangle(px, py + size * 0.3, size * 3.2, size * 0.5 + 1.0, BEACH_CLOUD_SHADE);
        for (dx, dy, r) in [(0.6, 0.0, 0.6), (1.5, -0.35, 0.85), (2.5, 0.0, 0.6)] {
            draw_circle((px + size * dx).floor(), (py + size * dy).floor(), (size * r).floor(), BEACH_CLOUD);
        }
        draw_rectangle(px, py, size * 3.2, size * 0.3 + 1.0, BEACH_CLOUD);
    }
}

/// The sea, from the horizon to the bottom of the screen: pale near the horizon, deeper
/// blue up close, with short glints of light that drift and twinkle. Returns the
/// horizon's y on screen, for the islands to sit on.
fn draw_sea(tl: Vec2, level_size: Vec2, tick: u64) -> f32 {
    let (scroll, offset_y) = layer_offset(tl, level_size, 0.12);
    let horizon = (118.0 + offset_y).round();
    let depth = (VIEW_HEIGHT - horizon).max(1.0);
    for row in horizon as i32..VIEW_HEIGHT as i32 {
        let t = (row as f32 - horizon) / depth;
        draw_rectangle(tl.x, tl.y + row as f32, VIEW_WIDTH, 1.0, lerp_color(BEACH_SEA_FAR, BEACH_SEA_NEAR, t));
    }
    for k in 0..45 {
        if (tick / 9 + k as u64 * 5).is_multiple_of(11) {
            continue; // this glint is off for a moment: twinkling
        }
        let drift = tick as f32 * DT * 1.5;
        let x = (hash(k, 51) * VIEW_WIDTH * 2.0 - scroll - drift).rem_euclid(VIEW_WIDTH).floor();
        let y = (horizon + 2.0 + hash(k, 52) * (depth - 4.0)).floor();
        let len = (2.0 + hash(k, 53) * 4.0).floor();
        draw_rectangle(tl.x + x, tl.y + y, len, 1.0, BEACH_WAVE);
    }
    horizon
}

/// Distant islands rising out of the sea along the horizon, only where the noise is
/// high, so they come and go instead of forming a solid coastline.
fn draw_islands(tl: Vec2, level_size: Vec2, horizon: f32, color: Color) {
    let hills = Hills { factor: 0.12, base_y: horizon, height: 14.0, wavelength: 50.0, seed: 61 };
    let (scroll, _) = layer_offset(tl, level_size, hills.factor);
    const COLUMN: f32 = 2.0;
    for col in 0..=(VIEW_WIDTH / COLUMN) as i32 {
        let screen_x = col as f32 * COLUMN;
        let n = hills.noise(screen_x + scroll);
        if n > 0.55 {
            let height = ((n - 0.55) / 0.45 * hills.height).round();
            draw_rectangle(tl.x + screen_x, tl.y + horizon - height, COLUMN, height, color);
        }
    }
}

/// Palm tree silhouettes: a leaning trunk and a crown of drooping fronds.
fn draw_palms(tl: Vec2, level_size: Vec2, factor: f32, color: Color) {
    let (scroll, offset_y) = layer_offset(tl, level_size, factor);
    const SPACING: f32 = 36.0;
    let first = (scroll / SPACING).floor() as i32 - 1;
    for i in first..=first + (VIEW_WIDTH / SPACING) as i32 + 2 {
        if hash(i, 71) < 0.35 {
            continue;
        }
        let base_x = (i as f32 * SPACING - scroll + hash(i, 72) * 12.0).floor();
        let base_y = 156.0 + offset_y;
        let height = (26.0 + hash(i, 73) * 22.0).floor();
        let lean = (hash(i, 74) - 0.5) * 16.0; // how far the top leans sideways, in px

        // Trunk: 2-px slices that curve more toward the top.
        let mut top = vec2(base_x, base_y);
        let mut r = 0.0;
        while r < height {
            let t = r / height;
            let x = (base_x + lean * t * t).floor();
            let width = if t < 0.6 { 3.0 } else { 2.0 };
            top = vec2(x, (base_y - r).floor());
            draw_rectangle(tl.x + x, tl.y + top.y - 2.0, width, 2.0, color);
            r += 2.0;
        }

        // Fronds: each one heads out sideways and droops more the farther it goes.
        for (dir, spread, droop) in [(-1.0, 1.7, 0.11), (-1.0, 1.0, 0.2), (1.0, 1.7, 0.11), (1.0, 1.0, 0.2), (0.4, 0.5, 0.05)] {
            for j in 0..9 {
                let j = j as f32;
                let x = (top.x + 1.0 + dir * j * spread).floor();
                let y = (top.y - 3.0 + j * j * droop).floor();
                draw_rectangle(tl.x + x, tl.y + y, 2.0, 2.0, color);
            }
        }
    }
}

// --- Lava caves ------------------------------------------------------------------------

/// A distant sea of lava along the bottom of the view, glowing brighter at its surface,
/// with a slow shimmer moving across it.
fn draw_lava_sea(tl: Vec2, level_size: Vec2, tick: u64) {
    let (scroll, offset_y) = layer_offset(tl, level_size, 0.1);
    let surface = (150.0 + offset_y).round();
    for row in surface as i32..VIEW_HEIGHT as i32 {
        let t = ((row as f32 - surface) / 12.0).min(1.0);
        draw_rectangle(tl.x, tl.y + row as f32, VIEW_WIDTH, 1.0, lerp_color(COLOR_LAVA, COLOR_LAVA_DEEP, t));
    }
    draw_rectangle(tl.x, tl.y + surface, VIEW_WIDTH, 1.0, COLOR_LAVA_BRIGHT);
    for k in 0..25 {
        let drift = tick as f32 * DT * 4.0;
        let x = (hash(k, 91) * VIEW_WIDTH * 2.0 - scroll - drift).rem_euclid(VIEW_WIDTH).floor();
        let y = (surface + 1.0 + hash(k, 92) * 6.0).floor();
        draw_rectangle(tl.x + x, tl.y + y, (2.0 + hash(k, 93) * 4.0).floor(), 1.0, COLOR_LAVA_BRIGHT);
    }
}

/// Stalactites hanging from the cave roof: tapering teeth of different lengths.
fn draw_stalactites(tl: Vec2, level_size: Vec2, factor: f32, color: Color) {
    let (scroll, offset_y) = layer_offset(tl, level_size, factor);
    const SPACING: f32 = 9.0;
    let first = (scroll / SPACING).floor() as i32 - 1;
    // A solid strip of roof that the stalactites hang from.
    let roof = (6.0 + offset_y).max(0.0);
    draw_rectangle(tl.x, tl.y, VIEW_WIDTH, roof, color);
    for i in first..=first + (VIEW_WIDTH / SPACING) as i32 + 2 {
        let width = (3.0 + hash(i, 101) * 7.0).floor();
        let length = (8.0 + hash(i, 102) * hash(i, 103) * 50.0).floor();
        let x = (i as f32 * SPACING - scroll).floor();
        // Rows narrow from full width at the roof to a 1-px tip.
        let mut row = 0.0;
        while row < length {
            let w = (width * (1.0 - row / length)).ceil().max(1.0);
            let left = x + ((width - w) / 2.0).floor();
            draw_rectangle(tl.x + left, tl.y + roof + row, w, 2.0, color);
            row += 2.0;
        }
    }
}

/// Embers rising from the lava below, swaying a little, fading toward the top.
fn draw_embers(tl: Vec2, level_size: Vec2, tick: u64, palette: &Palette) {
    let (scroll, _) = layer_offset(tl, level_size, 0.2);
    let span = VIEW_HEIGHT + 20.0;
    for i in 0..40 {
        let speed = 6.0 + hash(i, 111) * 14.0; // px per second
        let rise = (tick as f32 * DT * speed + hash(i, 112) * span) % span;
        let y = (VIEW_HEIGHT - rise).floor();
        let sway = (tick as f32 * DT * 1.5 + hash(i, 113) * 6.0).sin() * 3.0;
        let x = (hash(i, 114) * VIEW_WIDTH * 2.0 - scroll + sway).rem_euclid(VIEW_WIDTH).floor();
        let brightness = (rise / span).min(1.0); // dimmer as they climb
        let color = lerp_color(COLOR_LAVA_GLOW, sky_color(palette, y), brightness * 0.8);
        draw_rectangle(tl.x + x, tl.y + y, 1.0, 1.0, color);
    }
}

/// Rock spires rising from below: tapering silhouettes with one edge lit orange by the
/// lava.
fn draw_spires(tl: Vec2, level_size: Vec2, factor: f32, palette: &Palette) {
    let (scroll, offset_y) = layer_offset(tl, level_size, factor);
    let rim = lerp_color(palette.mid, palette.sky_light, 0.45);
    const SPACING: f32 = 30.0;
    let first = (scroll / SPACING).floor() as i32 - 1;
    for i in first..=first + (VIEW_WIDTH / SPACING) as i32 + 2 {
        if hash(i, 121) < 0.3 {
            continue;
        }
        let width = (10.0 + hash(i, 122) * 12.0).floor();
        let height = (30.0 + hash(i, 123) * 50.0).floor();
        let x = (i as f32 * SPACING - scroll + hash(i, 124) * 10.0).floor();
        let base = VIEW_HEIGHT + offset_y;
        let mut row = 0.0;
        while row < height {
            // Wide at the base, narrowing to a point.
            let w = (width * (1.0 - row / height).powf(0.7)).ceil().max(1.0);
            let left = x + ((width - w) / 2.0).floor();
            let y = base - row - 2.0;
            draw_rectangle(tl.x + left, tl.y + y, w, 2.0, palette.mid);
            draw_rectangle(tl.x + left, tl.y + y, 1.0, 2.0, rim);
            row += 2.0;
        }
    }
}

/// Jagged rocks along the bottom: like hills, but with sharp steps instead of curves.
fn draw_jagged_rocks(tl: Vec2, level_size: Vec2, color: Color) {
    let (scroll, offset_y) = layer_offset(tl, level_size, 0.6);
    const COLUMN: f32 = 4.0;
    let first = (scroll / COLUMN).floor() as i32;
    for i in first..=first + (VIEW_WIDTH / COLUMN) as i32 + 1 {
        let height = (6.0 + hash(i, 131) * 10.0 + smooth_noise(i as f32 / 6.0, 132) * 14.0).floor();
        let x = (i as f32 * COLUMN - scroll).floor();
        let top = VIEW_HEIGHT - height + offset_y;
        draw_rectangle(tl.x + x, tl.y + top, COLUMN, VIEW_HEIGHT - top + 1.0, color);
    }
}

// --- Sky city ---------------------------------------------------------------------------

/// A sea of clouds: a bumpy top edge, shaded underneath, drifting slowly. `whiteness` 0
/// blends it all the way into the sky (far away), 1 is full cloud color (close up).
fn draw_cloud_sea(tl: Vec2, level_size: Vec2, tick: u64, factor: f32, base_y: f32, whiteness: f32, palette: &Palette) {
    let (scroll, offset_y) = layer_offset(tl, level_size, factor);
    let drift = tick as f32 * DT * 3.0 * factor;
    let hills = Hills { factor, base_y, height: 12.0, wavelength: 24.0, seed: 141 + (factor * 100.0) as u32 };
    let sky = sky_color(palette, base_y);
    let (cloud, shade) = (lerp_color(sky, SKY_CLOUD, whiteness), lerp_color(sky, SKY_CLOUD_SHADE, whiteness));
    const COLUMN: f32 = 2.0;
    for col in 0..=(VIEW_WIDTH / COLUMN) as i32 {
        let screen_x = col as f32 * COLUMN;
        let top = (base_y - hills.noise(screen_x + scroll + drift) * hills.height + offset_y).round();
        draw_rectangle(tl.x + screen_x, tl.y + top, COLUMN, VIEW_HEIGHT - top + 1.0, cloud);
        // A shaded band a few pixels below the top: clouds are lit from above.
        draw_rectangle(tl.x + screen_x, tl.y + top + 6.0, COLUMN, VIEW_HEIGHT - top, shade);
    }
}

/// Distant floating islands: a flat top tapering to a point underneath, some with a small
/// tower on top.
fn draw_floating_isles(tl: Vec2, level_size: Vec2, factor: f32, color: Color) {
    let (scroll, offset_y) = layer_offset(tl, level_size, factor);
    const SPACING: f32 = 64.0;
    let first = (scroll / SPACING).floor() as i32 - 1;
    for i in first..=first + (VIEW_WIDTH / SPACING) as i32 + 2 {
        if hash(i, 151) < 0.25 {
            continue;
        }
        let width = (14.0 + hash(i, 152) * 22.0).floor();
        let x = (i as f32 * SPACING - scroll + hash(i, 153) * 20.0).floor();
        let y = (40.0 + hash(i, 154) * 50.0 + offset_y).floor();
        // The rock underneath narrows row by row.
        let depth = (width * 0.6).floor();
        let mut row = 0.0;
        while row < depth {
            let w = (width * (1.0 - row / depth)).ceil().max(1.0);
            draw_rectangle(tl.x + x + ((width - w) / 2.0).floor(), tl.y + y + row, w, 2.0, color);
            row += 2.0;
        }
        if hash(i, 155) < 0.6 {
            // A little tower with a pointed roof.
            let tw = (3.0 + hash(i, 156) * 3.0).floor();
            let th = (6.0 + hash(i, 157) * 10.0).floor();
            let tx = x + ((width - tw) * hash(i, 158)).floor();
            draw_rectangle(tl.x + tx, tl.y + y - th, tw, th, color);
            draw_rectangle(tl.x + tx + 1.0, tl.y + y - th - 2.0, (tw - 2.0).max(1.0), 2.0, color);
        }
    }
}

/// The city: tall, thin towers with pointed roofs and a few lit windows.
fn draw_city_spires(tl: Vec2, level_size: Vec2, factor: f32, color: Color) {
    let (scroll, offset_y) = layer_offset(tl, level_size, factor);
    const SPACING: f32 = 22.0;
    let first = (scroll / SPACING).floor() as i32 - 1;
    for i in first..=first + (VIEW_WIDTH / SPACING) as i32 + 2 {
        if hash(i, 161) < 0.35 {
            continue;
        }
        let width = (6.0 + hash(i, 162) * 8.0).floor();
        let height = (40.0 + hash(i, 163) * 60.0).floor();
        let x = (i as f32 * SPACING - scroll + hash(i, 164) * 8.0).floor();
        let top = 160.0 - height + offset_y;
        draw_rectangle(tl.x + x, tl.y + top, width, VIEW_HEIGHT - top + 1.0, color);
        // Roof: narrowing rows up to a point.
        let mut w = width;
        let mut y = top;
        while w > 1.0 {
            w -= 2.0;
            y -= 2.0;
            draw_rectangle(tl.x + x + (width - w.max(1.0)) / 2.0, tl.y + y, w.max(1.0), 2.0, color);
        }
        // Lit windows.
        for k in 0..4 {
            if hash(i * 7 + k, 165) < 0.45 {
                let wy = top + 6.0 + k as f32 * 9.0;
                let wx = x + 1.0 + (hash(i * 7 + k, 166) * (width - 3.0)).floor();
                draw_rectangle(tl.x + wx, tl.y + wy, 1.0, 2.0, SKY_WINDOW);
            }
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

    #[test]
    fn sky_color_stays_opaque_even_off_screen() {
        // Rows above or below the screen (e.g. the moon's glow) clamp to the ends.
        for scene in [Scene::DuskRuins, Scene::Beach, Scene::LavaCaves, Scene::SkyCity] {
            for row in [-50.0, 0.0, 90.0, 180.0, 400.0] {
                assert_eq!(sky_color(scene.palette(), row).a, 1.0);
            }
        }
    }
}
