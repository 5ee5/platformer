//! Loading levels from an LDtk project file (https://ldtk.io).
//!
//! We only deserialize the handful of fields we use and ignore the rest, so this
//! keeps working across LDtk versions as long as these fields exist. Every level in
//! the project is loaded, in the order of LDtk's level list. Each level needs:
//! - an IntGrid layer named `Collision`: value 1 = solid, 2 = spikes, 3 = lava,
//!   0 = empty (any other value counts as solid)
//! - one `PlayerStart` and one `Exit` entity, on any layer
//! - optionally `Enemy`, `Spiky`, `Flyer`, `Coin`, `Checkpoint` and `MovingPlatform`
//!   entities. A MovingPlatform has a Point field named `end`: the grid cell its
//!   top-left corner travels to. A Flyer has one too: the cell whose center it flies
//!   to. Without an `end`, they stay put (a flyer hovers).
//! - the grid size to match `TILE_SIZE`

use macroquad::math::{vec2, Vec2};
use serde::Deserialize;

use crate::collision::{Tile, Tilemap};
use crate::enemy::FlyerDef;
use crate::platform::PlatformDef;
use crate::tuning::*;

pub const COLLISION_LAYER: &str = "Collision";
pub const PLAYER_START: &str = "PlayerStart";
pub const ENEMY: &str = "Enemy";
pub const SPIKY: &str = "Spiky";
pub const FLYER: &str = "Flyer";
pub const EXIT: &str = "Exit";
pub const CHECKPOINT: &str = "Checkpoint";
pub const COIN: &str = "Coin";
pub const MOVING_PLATFORM: &str = "MovingPlatform";
pub const PLATFORM_END_FIELD: &str = "end";

/// The shipped levels, for tests.
#[cfg(test)]
pub const WORLD_JSON: &str = include_str!("../assets/levels/world.ldtk");

pub struct Level {
    /// Shown when the level starts. From the LDtk identifier, underscores as spaces.
    pub name: String,
    pub map: Tilemap,
    /// Bottom-center ("feet") positions.
    pub player_spawn: Vec2,
    pub enemy_spawns: Vec<Vec2>,
    pub spiky_spawns: Vec<Vec2>,
    pub flyers: Vec<FlyerDef>,
    pub exit: Vec2,
    pub checkpoints: Vec<Vec2>,
    /// Center of each coin.
    pub coins: Vec<Vec2>,
    pub platforms: Vec<PlatformDef>,
}

/// Top-left of a box of `size` standing with its bottom-center at `feet`.
pub fn box_at_feet(feet: Vec2, size: Vec2) -> Vec2 {
    feet - vec2(size.x / 2.0, size.y)
}

// --- The subset of the LDtk JSON format that we read. --------------------------------

#[derive(Deserialize)]
struct LdtkProject {
    levels: Vec<LdtkLevel>,
}

#[derive(Deserialize)]
struct LdtkLevel {
    identifier: String,
    /// `null` when the project uses "save levels to separate files", which we don't support.
    #[serde(rename = "layerInstances")]
    layer_instances: Option<Vec<LdtkLayer>>,
}

#[derive(Deserialize)]
struct LdtkLayer {
    #[serde(rename = "__identifier")]
    identifier: String,
    #[serde(rename = "__cWid")]
    width: usize,
    #[serde(rename = "__cHei")]
    height: usize,
    #[serde(rename = "__gridSize")]
    grid_size: f32,
    /// Row-major cell values: index = y * width + x. 0 = empty.
    #[serde(rename = "intGridCsv")]
    int_grid_csv: Vec<i32>,
    #[serde(rename = "entityInstances")]
    entity_instances: Vec<LdtkEntity>,
}

#[derive(Deserialize)]
struct LdtkEntity {
    #[serde(rename = "__identifier")]
    identifier: String,
    /// Position of the entity's pivot point, in px relative to the level.
    px: [f32; 2],
    /// Where the pivot sits inside the entity: (0,0) = top-left, (0.5,1) = bottom-center.
    #[serde(rename = "__pivot")]
    pivot: [f32; 2],
    width: f32,
    height: f32,
    #[serde(rename = "fieldInstances", default)]
    field_instances: Vec<LdtkField>,
}

#[derive(Deserialize)]
struct LdtkField {
    #[serde(rename = "__identifier")]
    identifier: String,
    /// Depends on the field's type; a Point is `{"cx": 3, "cy": 7}` or null.
    #[serde(rename = "__value")]
    value: serde_json::Value,
}

impl LdtkEntity {
    /// Top-left corner, whatever pivot it was placed with.
    fn top_left(&self) -> Vec2 {
        vec2(self.px[0] - self.pivot[0] * self.width, self.px[1] - self.pivot[1] * self.height)
    }

    fn feet(&self) -> Vec2 {
        self.top_left() + vec2(self.width / 2.0, self.height)
    }

    fn center(&self) -> Vec2 {
        self.top_left() + vec2(self.width, self.height) / 2.0
    }

    /// A Point field, as the top-left pixel of the grid cell it names.
    fn point_field(&self, name: &str, grid_size: f32) -> Option<Vec2> {
        let value = &self.field_instances.iter().find(|f| f.identifier == name)?.value;
        let cx = value.get("cx")?.as_f64()? as f32;
        let cy = value.get("cy")?.as_f64()? as f32;
        Some(vec2(cx, cy) * grid_size)
    }
}

// --- Loading ------------------------------------------------------------------------

pub fn load_ldtk_file(path: &str) -> Result<Vec<Level>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("can't read {path}: {e}"))?;
    parse_ldtk(&text).map_err(|e| format!("{path}: {e}"))
}

/// Parse every level of an LDtk project.
pub fn parse_ldtk(json: &str) -> Result<Vec<Level>, String> {
    let project: LdtkProject = serde_json::from_str(json).map_err(|e| format!("invalid LDtk JSON: {e}"))?;
    if project.levels.is_empty() {
        return Err("project has no levels".to_owned());
    }
    project
        .levels
        .iter()
        .map(|level| parse_level(level).map_err(|e| format!("level {:?}: {e}", level.identifier)))
        .collect()
}

fn parse_level(level: &LdtkLevel) -> Result<Level, String> {
    let layers = level
        .layer_instances
        .as_ref()
        .ok_or("levels are saved as separate files; turn off \"Save levels separately\" in LDtk")?;

    let collision = layers
        .iter()
        .find(|l| l.identifier == COLLISION_LAYER)
        .ok_or(format!("no IntGrid layer named {COLLISION_LAYER:?}"))?;
    if collision.grid_size != TILE_SIZE {
        return Err(format!("{COLLISION_LAYER} grid size is {}, expected {TILE_SIZE}", collision.grid_size));
    }
    if collision.int_grid_csv.len() != collision.width * collision.height {
        return Err(format!("{COLLISION_LAYER} has the wrong number of cells"));
    }

    let mut map = Tilemap::new(collision.width, collision.height);
    for (i, &value) in collision.int_grid_csv.iter().enumerate() {
        let tile = match value {
            0 => Tile::Empty,
            2 => Tile::Spikes,
            3 => Tile::Lava,
            _ => Tile::Solid,
        };
        map.set(i % collision.width, i / collision.width, tile);
    }

    // Entities may live on any layer, so look through all of them.
    let entities: Vec<&LdtkEntity> = layers.iter().flat_map(|l| &l.entity_instances).collect();
    let all = |name: &'static str| entities.iter().filter(move |e| e.identifier == name);
    let one = |name: &'static str| all(name).next().ok_or(format!("no {name} entity"));

    let platforms = all(MOVING_PLATFORM)
        .map(|e| {
            let start = e.top_left();
            let end = e.point_field(PLATFORM_END_FIELD, collision.grid_size).unwrap_or(start);
            PlatformDef { start, end, size: vec2(e.width, e.height) }
        })
        .collect();

    Ok(Level {
        name: level.identifier.replace('_', " "),
        player_spawn: one(PLAYER_START)?.feet(),
        exit: one(EXIT)?.feet(),
        enemy_spawns: all(ENEMY).map(|e| e.feet()).collect(),
        spiky_spawns: all(SPIKY).map(|e| e.feet()).collect(),
        flyers: all(FLYER)
            .map(|e| {
                let start = e.center();
                let half_cell = vec2(collision.grid_size, collision.grid_size) / 2.0;
                let end = e.point_field(PLATFORM_END_FIELD, collision.grid_size).map_or(start, |cell| cell + half_cell);
                FlyerDef { start, end }
            })
            .collect(),
        checkpoints: all(CHECKPOINT).map(|e| e.feet()).collect(),
        coins: all(COIN).map(|e| e.center()).collect(),
        platforms,
        map,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> Vec<Level> {
        parse_ldtk(WORLD_JSON).expect("world.ldtk should parse")
    }

    fn tile(p: f32) -> i32 {
        (p / TILE_SIZE).floor() as i32
    }

    #[test]
    fn shipped_world_has_named_levels() {
        let levels = world();
        assert!(levels.len() >= 5);
        for level in &levels {
            assert!(!level.name.is_empty() && !level.name.contains('_'));
            assert!(!level.coins.is_empty(), "{}: every level should have coins", level.name);
        }
    }

    #[test]
    fn shipped_level_objects_stand_on_ground() {
        for level in world() {
            let standing = std::iter::once(level.player_spawn)
                .chain(level.enemy_spawns.iter().copied())
                .chain(level.spiky_spawns.iter().copied())
                .chain(level.checkpoints.iter().copied())
                .chain(std::iter::once(level.exit));
            for feet in standing {
                let (tx, ty) = (tile(feet.x), tile(feet.y - 1.0));
                assert_eq!(level.map.tile(tx, ty), Tile::Empty, "{}: object at {feet} is inside a tile", level.name);
                assert!(level.map.is_solid(tx, ty + 1), "{}: object at {feet} is floating", level.name);
            }
        }
    }

    #[test]
    fn shipped_coins_and_platforms_are_in_open_space() {
        for level in world() {
            for &c in &level.coins {
                assert_eq!(level.map.tile(tile(c.x), tile(c.y)), Tile::Empty, "{}: coin at {c} is inside a tile", level.name);
            }
            for p in &level.platforms {
                for corner in [p.start, p.end] {
                    for (x, y) in [(corner.x, corner.y), (corner.x + p.size.x - 1.0, corner.y + p.size.y - 1.0)] {
                        let t = level.map.tile(tile(x), tile(y));
                        assert_eq!(t, Tile::Empty, "{}: platform at {corner} overlaps a tile", level.name);
                    }
                }
            }
        }
    }

    /// A player riding any moving platform must be able to stay on it, wherever on it
    /// they stand: at either edge, overhanging by nearly their whole width, or in the
    /// middle. Played out with the real physics over a full trip there and back. This
    /// catches, for example, a rising elevator that stops flush against a ledge: someone
    /// at its front edge hits the ledge's underside on the way up and is left behind.
    #[test]
    fn riders_can_stay_on_every_moving_platform() {
        use crate::input::Input;
        use crate::platform::Platform;
        use crate::player::Player;
        for level in world() {
            for (i, def) in level.platforms.iter().enumerate() {
                let trip = (def.end - def.start).length() / (PLATFORM_SPEED * DT);
                let cycle = 2 * (trip.ceil() as u32 + PLATFORM_PAUSE_FRAMES) + 4;
                let overhang = PLAYER_W - 1.0;
                for x in [def.start.x - overhang, def.start.x + (def.size.x - PLAYER_W) / 2.0, def.start.x + def.size.x - 1.0] {
                    let mut platforms: Vec<Platform> = level.platforms.iter().map(Platform::new).collect();
                    let mut p = Player::new(vec2(x, def.start.y - PLAYER_H));
                    let start_tile = |v: f32| (v / TILE_SIZE).floor() as i32;
                    let blocked = (start_tile(x)..=start_tile(x + PLAYER_W - 0.01))
                        .any(|tx| (start_tile(p.pos.y)..=start_tile(p.pos.y + PLAYER_H - 0.01)).any(|ty| level.map.tile(tx, ty) != Tile::Empty));
                    if blocked {
                        continue; // a wall is there: nobody can stand overhanging into it
                    }
                    // Land on it first (as you would have by the time it sets off).
                    p.update(&Input::default(), &level.map, &platforms, DT);
                    for tick in 0..cycle {
                        for pl in &mut platforms {
                            pl.update(DT);
                        }
                        p.update(&Input::default(), &level.map, &platforms, DT);
                        assert!(
                            p.grounded && !level.map.touches_hazard(p.pos, p.size()),
                            "{}: a rider at x = {x} on platform {i} (starting at {}) {} on tick {tick}, at {}",
                            level.name,
                            def.start,
                            if p.grounded { "touched a hazard" } else { "fell off" },
                            p.pos
                        );
                    }
                }
            }
        }
    }

    // --- Hand-written projects for the format details and error cases. ---

    fn project(layers: &str) -> String {
        format!(r#"{{ "levels": [ {{ "identifier": "My_level", "layerInstances": [ {layers} ] }} ] }}"#)
    }

    fn collision_layer(csv: &str, w: usize, h: usize) -> String {
        format!(
            r#"{{ "__identifier": "Collision", "__cWid": {w}, "__cHei": {h}, "__gridSize": 16,
                 "intGridCsv": [{csv}], "entityInstances": [] }}"#
        )
    }

    fn entity_layer(entities: &str) -> String {
        format!(
            r#"{{ "__identifier": "Entities", "__cWid": 2, "__cHei": 2, "__gridSize": 16,
                 "intGridCsv": [], "entityInstances": [ {entities} ] }}"#
        )
    }

    fn entity(name: &str, px: [f32; 2], pivot: [f32; 2], size: [f32; 2], fields: &str) -> String {
        format!(
            r#"{{ "__identifier": "{name}", "px": [{}, {}], "__pivot": [{}, {}], "width": {}, "height": {},
                 "fieldInstances": [{fields}] }}"#,
            px[0], px[1], pivot[0], pivot[1], size[0], size[1]
        )
    }

    fn player_and_exit() -> String {
        format!(
            "{},{}",
            entity(PLAYER_START, [16.0, 0.0], [0.0, 0.0], [12.0, 14.0], ""),
            entity(EXIT, [8.0, 32.0], [0.5, 1.0], [16.0, 24.0], "")
        )
    }

    fn single_level(entities: &str, csv: &str) -> Result<Level, String> {
        let json = project(&format!("{},{}", entity_layer(entities), collision_layer(csv, 2, 2)));
        parse_ldtk(&json).map(|mut levels| levels.remove(0))
    }

    #[test]
    fn positions_account_for_pivot() {
        let level = single_level(&player_and_exit(), "0,0,0,0").unwrap();
        assert_eq!(level.player_spawn, vec2(16.0 + 6.0, 14.0), "top-left pivot -> feet");
        assert_eq!(level.exit, vec2(8.0, 32.0), "bottom-center pivot is already the feet");
        assert_eq!(level.name, "My level");
    }

    #[test]
    fn intgrid_values_map_to_tiles() {
        let json = project(&format!("{},{}", entity_layer(&player_and_exit()), collision_layer("0,1,2,3,7,0", 3, 2)));
        let level = parse_ldtk(&json).unwrap().remove(0);
        assert_eq!(level.map.tile(0, 0), Tile::Empty);
        assert_eq!(level.map.tile(1, 0), Tile::Solid);
        assert_eq!(level.map.tile(2, 0), Tile::Spikes);
        assert_eq!(level.map.tile(0, 1), Tile::Lava);
        assert_eq!(level.map.tile(1, 1), Tile::Solid, "unknown values are solid");
    }

    #[test]
    fn reads_coins_and_platform_end_point() {
        let platform_end = r#"{ "__identifier": "end", "__value": { "cx": 5, "cy": 1 } }"#;
        let entities = format!(
            "{},{},{}",
            player_and_exit(),
            entity(COIN, [40.0, 40.0], [0.5, 0.5], [8.0, 8.0], ""),
            entity(MOVING_PLATFORM, [32.0, 16.0], [0.0, 0.0], [48.0, 8.0], platform_end)
        );
        let level = single_level(&entities, "0,0,0,0").unwrap();
        assert_eq!(level.coins, vec![vec2(40.0, 40.0)]);
        assert_eq!(level.platforms[0].start, vec2(32.0, 16.0));
        assert_eq!(level.platforms[0].end, vec2(80.0, 16.0));
        assert_eq!(level.platforms[0].size, vec2(48.0, 8.0));
    }

    #[test]
    fn reads_spikies_and_flyers() {
        let flyer_end = r#"{ "__identifier": "end", "__value": { "cx": 6, "cy": 2 } }"#;
        let entities = format!(
            "{},{},{}",
            player_and_exit(),
            entity(SPIKY, [40.0, 32.0], [0.5, 1.0], [14.0, 12.0], ""),
            entity(FLYER, [24.0, 40.0], [0.5, 0.5], [14.0, 10.0], flyer_end)
        );
        let level = single_level(&entities, "0,0,0,0").unwrap();
        assert_eq!(level.spiky_spawns, vec![vec2(40.0, 32.0)]);
        assert_eq!(level.flyers, vec![FlyerDef { start: vec2(24.0, 40.0), end: vec2(6.5 * 16.0, 2.5 * 16.0) }]);
    }

    #[test]
    fn platform_without_end_point_stays_put() {
        let null_end = r#"{ "__identifier": "end", "__value": null }"#;
        let entities = format!("{},{}", player_and_exit(), entity(MOVING_PLATFORM, [32.0, 16.0], [0.0, 0.0], [48.0, 8.0], null_end));
        let level = single_level(&entities, "0,0,0,0").unwrap();
        assert_eq!(level.platforms[0].end, level.platforms[0].start);
    }

    #[test]
    fn missing_collision_layer_is_an_error() {
        let json = project(&entity_layer(&player_and_exit()));
        assert!(parse_ldtk(&json).err().expect("should fail").contains("Collision"));
    }

    #[test]
    fn missing_player_start_or_exit_is_an_error() {
        let only_exit = entity(EXIT, [8.0, 32.0], [0.5, 1.0], [16.0, 24.0], "");
        assert!(single_level(&only_exit, "0,0,0,0").err().expect("should fail").contains(PLAYER_START));
        let only_player = entity(PLAYER_START, [16.0, 0.0], [0.0, 0.0], [12.0, 14.0], "");
        assert!(single_level(&only_player, "0,0,0,0").err().expect("should fail").contains(EXIT));
    }

    #[test]
    fn errors_name_the_level() {
        let err = single_level("", "0,0,0,0").err().expect("should fail");
        assert!(err.contains("My_level"), "{err}");
    }

    #[test]
    fn wrong_cell_count_is_an_error() {
        assert!(single_level(&player_and_exit(), "0,0,0").is_err());
    }
}
