//! Loading levels from LDtk project files (https://ldtk.io).
//!
//! We only deserialize the handful of fields we use and ignore the rest, so this
//! keeps working across LDtk versions as long as these fields exist. The loader expects:
//! - an IntGrid layer named `Collision`, where any non-zero value is a solid tile
//! - an Entities layer containing one `PlayerStart` and any number of `Enemy` entities
//! - the grid size to match `TILE_SIZE`

use macroquad::math::{vec2, Vec2};
use serde::Deserialize;

use crate::collision::Tilemap;
use crate::tuning::TILE_SIZE;

pub const COLLISION_LAYER: &str = "Collision";
pub const PLAYER_START: &str = "PlayerStart";
pub const ENEMY: &str = "Enemy";

pub struct Level {
    pub map: Tilemap,
    /// Bottom-center ("feet") position of the player start.
    pub player_spawn: Vec2,
    /// Bottom-center ("feet") positions of enemies.
    pub enemy_spawns: Vec<Vec2>,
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
}

impl LdtkEntity {
    /// Bottom-center of the entity, whatever pivot it was placed with.
    fn feet(&self) -> Vec2 {
        let top_left = vec2(self.px[0] - self.pivot[0] * self.width, self.px[1] - self.pivot[1] * self.height);
        top_left + vec2(self.width / 2.0, self.height)
    }
}

// --- Loading ------------------------------------------------------------------------

pub fn load_ldtk_file(path: &str) -> Result<Level, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("can't read {path}: {e}"))?;
    parse_ldtk(&text).map_err(|e| format!("{path}: {e}"))
}

/// Parse the first level of an LDtk project.
pub fn parse_ldtk(json: &str) -> Result<Level, String> {
    let project: LdtkProject = serde_json::from_str(json).map_err(|e| format!("invalid LDtk JSON: {e}"))?;
    let level = project.levels.first().ok_or("project has no levels")?;
    let layers = level
        .layer_instances
        .as_ref()
        .ok_or("levels are saved as separate files; turn off \"Save levels separately\" in LDtk")?;

    let collision = layers
        .iter()
        .find(|l| l.identifier == COLLISION_LAYER)
        .ok_or_else(|| format!("level {:?} has no IntGrid layer named {COLLISION_LAYER:?}", level.identifier))?;
    if collision.grid_size != TILE_SIZE {
        return Err(format!("{COLLISION_LAYER} grid size is {}, expected {TILE_SIZE}", collision.grid_size));
    }
    if collision.int_grid_csv.len() != collision.width * collision.height {
        return Err(format!("{COLLISION_LAYER} has the wrong number of cells"));
    }

    let mut map = Tilemap::new(collision.width, collision.height);
    for (i, &value) in collision.int_grid_csv.iter().enumerate() {
        map.set_solid(i % collision.width, i / collision.width, value != 0);
    }

    // Entities may live on any layer, so look through all of them.
    let entities: Vec<&LdtkEntity> = layers.iter().flat_map(|l| &l.entity_instances).collect();
    let player_spawn = entities
        .iter()
        .find(|e| e.identifier == PLAYER_START)
        .map(|e| e.feet())
        .ok_or_else(|| format!("level {:?} has no {PLAYER_START} entity", level.identifier))?;
    let enemy_spawns = entities.iter().filter(|e| e.identifier == ENEMY).map(|e| e.feet()).collect();

    Ok(Level { map, player_spawn, enemy_spawns })
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_LEVEL: &str = include_str!("../assets/levels/test.ldtk");

    #[test]
    fn shipped_test_level_loads() {
        let level = parse_ldtk(TEST_LEVEL).expect("test.ldtk should parse");
        assert_eq!((level.map.width, level.map.height), (64, 16));
        assert_eq!(level.player_spawn, vec2(3.0 * TILE_SIZE + 8.0, 14.0 * TILE_SIZE));
        assert_eq!(level.enemy_spawns.len(), 5);
    }

    #[test]
    fn shipped_test_level_tiles_are_row_major() {
        let map = parse_ldtk(TEST_LEVEL).unwrap().map;
        assert!(map.is_solid(0, 5), "left wall");
        assert!(map.is_solid(29, 11), "top of the thin 3-tile wall");
        assert!(!map.is_solid(29, 10), "above the thin wall");
        assert!(!map.is_solid(10, 14), "gap in the floor");
        assert!(map.is_solid(9, 14), "floor next to the gap");
    }

    #[test]
    fn shipped_test_level_spawns_stand_on_ground() {
        let level = parse_ldtk(TEST_LEVEL).unwrap();
        let tile = |p: f32| (p / TILE_SIZE).floor() as i32;
        for feet in std::iter::once(level.player_spawn).chain(level.enemy_spawns) {
            let (tx, ty) = (tile(feet.x), tile(feet.y - 1.0));
            assert!(!level.map.is_solid(tx, ty), "spawn at {feet} is inside a wall");
            assert!(level.map.is_solid(tx, ty + 1), "spawn at {feet} is floating");
        }
    }

    /// A tiny hand-written project with one level, for error-case tests.
    fn project(layers: &str) -> String {
        format!(r#"{{ "levels": [ {{ "identifier": "L", "layerInstances": [ {layers} ] }} ] }}"#)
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

    const PLAYER_TOP_LEFT_PIVOT: &str =
        r#"{ "__identifier": "PlayerStart", "px": [16, 0], "__pivot": [0, 0], "width": 12, "height": 14 }"#;

    #[test]
    fn spawn_is_feet_position_regardless_of_pivot() {
        let json = project(&format!("{},{}", entity_layer(PLAYER_TOP_LEFT_PIVOT), collision_layer("0,0,0,0", 2, 2)));
        let level = parse_ldtk(&json).unwrap();
        assert_eq!(level.player_spawn, vec2(16.0 + 6.0, 14.0));
    }

    #[test]
    fn missing_collision_layer_is_an_error() {
        let json = project(&entity_layer(PLAYER_TOP_LEFT_PIVOT));
        assert!(parse_ldtk(&json).err().expect("should fail").contains("Collision"));
    }

    #[test]
    fn missing_player_start_is_an_error() {
        let json = project(&collision_layer("0,0,0,0", 2, 2));
        assert!(parse_ldtk(&json).err().expect("should fail").contains("PlayerStart"));
    }

    #[test]
    fn wrong_cell_count_is_an_error() {
        let json = project(&format!("{},{}", entity_layer(PLAYER_TOP_LEFT_PIVOT), collision_layer("0,0,0", 2, 2)));
        assert!(parse_ldtk(&json).is_err());
    }
}
