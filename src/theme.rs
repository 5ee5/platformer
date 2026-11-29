//! Scenes: each group of LEVELS_PER_SCENE levels has its own look, with a color palette
//! for the sky, background and tiles, and its own background scenery (background.rs).
//! Characters, coins, spikes and the exit keep the same colors everywhere, so they're
//! always recognizable.
//!
//! To add a scene: add a variant to `Scene`, a palette below, its scenery in
//! background.rs, and put it in `SCENES`. Levels past the last scene cycle back to the
//! first.

use macroquad::color::Color;

/// Levels 1-10 use the first scene, 11-20 the second, and so on.
pub const LEVELS_PER_SCENE: usize = 10;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scene {
    /// Night falling over mossy stone ruins: moon, stars, hills and broken pillars.
    DuskRuins,
    /// A sunny beach: sea, clouds, distant islands, palm trees and dunes.
    Beach,
    /// Deep underground: a lava sea glowing below, stalactites, rock spires, embers.
    LavaCaves,
    /// Marble towers floating above the clouds at sunset.
    SkyCity,
}

const SCENES: [Scene; 4] = [Scene::DuskRuins, Scene::Beach, Scene::LavaCaves, Scene::SkyCity];

impl Scene {
    pub fn for_level(level_index: usize) -> Scene {
        SCENES[(level_index / LEVELS_PER_SCENE) % SCENES.len()]
    }

    pub fn palette(self) -> &'static Palette {
        match self {
            Scene::DuskRuins => &DUSK_RUINS,
            Scene::Beach => &BEACH,
            Scene::LavaCaves => &LAVA_CAVES,
            Scene::SkyCity => &SKY_CITY,
        }
    }
}

/// All colors must be fully opaque (alpha 1): translucent colors darken the low-res
/// image when it's shown (see the note at the top of render.rs).
pub struct Palette {
    /// Sky gradient, from the top of the screen to the horizon.
    pub sky_top: Color,
    pub sky_mid: Color,
    pub sky_horizon: Color,
    /// The moon or the sun; in the caves, the lava's glow (rim light and embers).
    pub sky_light: Color,
    /// Background layers, farthest to nearest. Farther ones sit closer to the sky color,
    /// like distant things seen through haze.
    pub far: Color,
    pub mid: Color,
    pub near: Color,
    /// Level tiles: the main color, a darker one for tiles buried inside walls, small
    /// specks, and the lit (left) and shadowed (right, bottom) edges.
    pub tile: Color,
    pub tile_deep: Color,
    pub tile_speck: Color,
    pub tile_light_edge: Color,
    pub tile_shadow: Color,
    /// What grows on walkable tops (moss, beach grass), plus its highlight.
    pub top: Color,
    pub top_light: Color,
}

pub const DUSK_RUINS: Palette = Palette {
    sky_top: Color::new(0.07, 0.07, 0.18, 1.0),
    sky_mid: Color::new(0.22, 0.15, 0.36, 1.0),
    sky_horizon: Color::new(0.66, 0.36, 0.46, 1.0),
    sky_light: Color::new(0.98, 0.88, 0.72, 1.0),
    far: Color::new(0.33, 0.22, 0.42, 1.0),
    mid: Color::new(0.20, 0.15, 0.31, 1.0),
    near: Color::new(0.12, 0.10, 0.21, 1.0),
    tile: Color::new(0.24, 0.29, 0.42, 1.0),
    tile_deep: Color::new(0.18, 0.22, 0.33, 1.0),
    tile_speck: Color::new(0.30, 0.36, 0.50, 1.0),
    tile_light_edge: Color::new(0.33, 0.39, 0.54, 1.0),
    tile_shadow: Color::new(0.13, 0.15, 0.25, 1.0),
    top: Color::new(0.37, 0.68, 0.54, 1.0),
    top_light: Color::new(0.61, 0.88, 0.69, 1.0),
};

/// Dusk ruins only: stars.
pub const DUSK_STAR: Color = Color::new(0.92, 0.88, 1.0, 1.0);

/// The beach background is kept pale and cool (hazy), so the warm, saturated sand tiles
/// you walk on stand out clearly from the dunes behind them.
pub const BEACH: Palette = Palette {
    sky_top: Color::new(0.25, 0.55, 0.85, 1.0),
    sky_mid: Color::new(0.48, 0.75, 0.93, 1.0),
    sky_horizon: Color::new(0.98, 0.90, 0.74, 1.0),
    sky_light: Color::new(1.0, 0.93, 0.55, 1.0),
    far: Color::new(0.50, 0.70, 0.72, 1.0),
    mid: Color::new(0.25, 0.50, 0.48, 1.0),
    near: Color::new(0.86, 0.84, 0.72, 1.0),
    tile: Color::new(0.89, 0.71, 0.45, 1.0),
    tile_deep: Color::new(0.75, 0.56, 0.34, 1.0),
    tile_speck: Color::new(0.80, 0.62, 0.39, 1.0),
    tile_light_edge: Color::new(0.96, 0.82, 0.58, 1.0),
    tile_shadow: Color::new(0.55, 0.38, 0.24, 1.0),
    top: Color::new(0.42, 0.68, 0.33, 1.0),
    top_light: Color::new(0.66, 0.86, 0.42, 1.0),
};

/// Dark volcanic rock, lit from below by lava: the "sky" is cave darkness turning red
/// toward the bottom, and walkable tops glow like heated stone.
pub const LAVA_CAVES: Palette = Palette {
    sky_top: Color::new(0.05, 0.03, 0.04, 1.0),
    sky_mid: Color::new(0.13, 0.05, 0.05, 1.0),
    sky_horizon: Color::new(0.45, 0.13, 0.06, 1.0),
    sky_light: Color::new(1.0, 0.55, 0.15, 1.0),
    far: Color::new(0.20, 0.08, 0.07, 1.0),
    mid: Color::new(0.12, 0.06, 0.06, 1.0),
    near: Color::new(0.07, 0.04, 0.04, 1.0),
    tile: Color::new(0.24, 0.20, 0.22, 1.0),
    tile_deep: Color::new(0.16, 0.13, 0.15, 1.0),
    tile_speck: Color::new(0.31, 0.25, 0.26, 1.0),
    tile_light_edge: Color::new(0.40, 0.28, 0.25, 1.0),
    tile_shadow: Color::new(0.09, 0.07, 0.08, 1.0),
    top: Color::new(0.60, 0.25, 0.10, 1.0),
    top_light: Color::new(1.0, 0.60, 0.22, 1.0),
};

/// White marble with gold trim, against a violet-to-gold sunset. The background is kept
/// soft and hazy so the bright marble you stand on stands out.
pub const SKY_CITY: Palette = Palette {
    sky_top: Color::new(0.20, 0.18, 0.45, 1.0),
    sky_mid: Color::new(0.78, 0.45, 0.60, 1.0),
    sky_horizon: Color::new(1.0, 0.74, 0.45, 1.0),
    sky_light: Color::new(1.0, 0.90, 0.60, 1.0),
    far: Color::new(0.62, 0.45, 0.65, 1.0),
    mid: Color::new(0.42, 0.30, 0.52, 1.0),
    near: Color::new(1.0, 0.90, 0.88, 1.0),
    tile: Color::new(0.88, 0.86, 0.92, 1.0),
    tile_deep: Color::new(0.72, 0.70, 0.80, 1.0),
    tile_speck: Color::new(0.80, 0.78, 0.86, 1.0),
    tile_light_edge: Color::new(0.98, 0.97, 1.0, 1.0),
    tile_shadow: Color::new(0.50, 0.46, 0.62, 1.0),
    top: Color::new(0.92, 0.70, 0.28, 1.0),
    top_light: Color::new(1.0, 0.90, 0.52, 1.0),
};

/// Sky city only: clouds lit warm by the sunset, and the city's lit windows.
pub const SKY_CLOUD: Color = Color::new(1.0, 0.92, 0.90, 1.0);
pub const SKY_CLOUD_SHADE: Color = Color::new(0.92, 0.72, 0.78, 1.0);
pub const SKY_WINDOW: Color = Color::new(1.0, 0.86, 0.50, 1.0);

/// Beach only: the sea (near the horizon, and close up), wave glints, and clouds.
pub const BEACH_SEA_FAR: Color = Color::new(0.55, 0.80, 0.88, 1.0);
pub const BEACH_SEA_NEAR: Color = Color::new(0.20, 0.55, 0.75, 1.0);
pub const BEACH_WAVE: Color = Color::new(0.88, 0.97, 1.0, 1.0);
pub const BEACH_CLOUD: Color = Color::new(1.0, 1.0, 1.0, 1.0);
pub const BEACH_CLOUD_SHADE: Color = Color::new(0.85, 0.91, 0.97, 1.0);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_ten_levels_get_the_next_scene() {
        assert_eq!(Scene::for_level(0), Scene::DuskRuins);
        assert_eq!(Scene::for_level(9), Scene::DuskRuins);
        assert_eq!(Scene::for_level(10), Scene::Beach);
        assert_eq!(Scene::for_level(19), Scene::Beach);
        assert_eq!(Scene::for_level(20), Scene::LavaCaves);
        assert_eq!(Scene::for_level(29), Scene::LavaCaves);
        assert_eq!(Scene::for_level(30), Scene::SkyCity);
        assert_eq!(Scene::for_level(39), Scene::SkyCity);
        assert_eq!(Scene::for_level(40), Scene::DuskRuins, "cycles after the last scene");
    }

    #[test]
    fn all_scene_colors_are_opaque() {
        for scene in SCENES {
            let p = scene.palette();
            let colors = [
                p.sky_top, p.sky_mid, p.sky_horizon, p.sky_light, p.far, p.mid, p.near, p.tile, p.tile_deep,
                p.tile_speck, p.tile_light_edge, p.tile_shadow, p.top, p.top_light,
            ];
            for c in colors {
                assert_eq!(c.a, 1.0, "{scene:?} has a translucent color");
            }
        }
        use crate::tuning::{COLOR_LAVA, COLOR_LAVA_BRIGHT, COLOR_LAVA_DEEP, COLOR_LAVA_GLOW};
        let extras = [DUSK_STAR, BEACH_SEA_FAR, BEACH_SEA_NEAR, BEACH_WAVE, BEACH_CLOUD, BEACH_CLOUD_SHADE, SKY_CLOUD, SKY_CLOUD_SHADE, SKY_WINDOW];
        for c in extras.into_iter().chain([COLOR_LAVA, COLOR_LAVA_BRIGHT, COLOR_LAVA_DEEP, COLOR_LAVA_GLOW]) {
            assert_eq!(c.a, 1.0);
        }
    }
}
