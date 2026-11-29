//! Tile map and axis-separated, swept box-vs-tile collision.
//!
//! Boxes are given as top-left `pos` + `size`, in pixels. A box covers the half-open
//! range [pos, pos + size), so a box whose bottom edge sits exactly on a floor's top
//! edge is touching the floor but not overlapping it.

use macroquad::math::{vec2, Vec2};

use crate::tuning::{LAVA_SURFACE_DROP, SPIKE_HITBOX_HEIGHT, SPIKE_HITBOX_INSET, TILE_SIZE};

/// Tolerance in pixels for edge tests. It absorbs float rounding, so a box resting
/// exactly on a tile edge isn't treated as overlapping the next row or column over.
/// Without it, running along a floor could "snag" on the seams between floor tiles.
const EPS: f32 = 0.001;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tile {
    Empty,
    Solid,
    /// Not solid (you can walk into them) but deadly to touch.
    Spikes,
    /// Not solid, deadly to touch. Fills pits and lakes.
    Lava,
}

impl Tile {
    /// Kills the player on touch.
    pub fn is_hazard(self) -> bool {
        matches!(self, Tile::Spikes | Tile::Lava)
    }
}

pub struct Tilemap {
    pub width: usize,
    pub height: usize,
    /// Row-major: index = y * width + x.
    tiles: Vec<Tile>,
}

impl Tilemap {
    pub fn new(width: usize, height: usize) -> Self {
        Tilemap { width, height, tiles: vec![Tile::Empty; width * height] }
    }

    /// Build a map from rows of text: '#' is solid, '^' is spikes, '~' is lava, anything
    /// else is empty. All rows must be the same length. Used by tests; real levels come
    /// from LDtk.
    #[cfg(test)]
    pub fn from_ascii(rows: &[&str]) -> Self {
        let width = rows.first().map_or(0, |r| r.chars().count());
        let mut map = Tilemap::new(width, rows.len());
        for (y, row) in rows.iter().enumerate() {
            assert_eq!(row.chars().count(), width, "row {y} has a different length");
            for (x, c) in row.chars().enumerate() {
                let tile = match c {
                    '#' => Tile::Solid,
                    '^' => Tile::Spikes,
                    '~' => Tile::Lava,
                    _ => Tile::Empty,
                };
                map.set(x, y, tile);
            }
        }
        map
    }

    pub fn set(&mut self, x: usize, y: usize, tile: Tile) {
        self.tiles[y * self.width + x] = tile;
    }

    /// The tile at (tx, ty). Outside the map, the left, right and top count as solid
    /// walls, and everything below the map is empty so the player can fall out.
    pub fn tile(&self, tx: i32, ty: i32) -> Tile {
        if ty >= self.height as i32 {
            return Tile::Empty;
        }
        if tx < 0 || ty < 0 || tx >= self.width as i32 {
            return Tile::Solid;
        }
        self.tiles[ty as usize * self.width + tx as usize]
    }

    pub fn is_solid(&self, tx: i32, ty: i32) -> bool {
        self.tile(tx, ty) == Tile::Solid
    }

    /// Do spikes point down? True when they hang from a ceiling with nothing under
    /// them; otherwise they point up (the usual case, sitting on a floor).
    pub fn spikes_point_down(&self, tx: i32, ty: i32) -> bool {
        self.is_solid(tx, ty - 1) && !self.is_solid(tx, ty + 1)
    }

    /// The deadly part of a spike tile as (top-left, size): the strip next to the
    /// spikes' base, a bit narrower than the tile. Brushing the tips is forgiven.
    pub fn spike_hitbox(&self, tx: i32, ty: i32) -> (Vec2, Vec2) {
        let size = vec2(TILE_SIZE - 2.0 * SPIKE_HITBOX_INSET, SPIKE_HITBOX_HEIGHT);
        let x = tx as f32 * TILE_SIZE + SPIKE_HITBOX_INSET;
        let y = if self.spikes_point_down(tx, ty) {
            ty as f32 * TILE_SIZE
        } else {
            (ty + 1) as f32 * TILE_SIZE - SPIKE_HITBOX_HEIGHT
        };
        (vec2(x, y), size)
    }

    /// The deadly part of a lava tile as (top-left, size). The top few pixels of a pool's
    /// surface are its glow, not the lava itself, so skimming the surface is forgiven.
    /// Lava under more lava is deadly all the way up.
    pub fn lava_hitbox(&self, tx: i32, ty: i32) -> (Vec2, Vec2) {
        let drop = if self.tile(tx, ty - 1) == Tile::Lava { 0.0 } else { LAVA_SURFACE_DROP };
        let pos = vec2(tx as f32 * TILE_SIZE, ty as f32 * TILE_SIZE + drop);
        (pos, vec2(TILE_SIZE, TILE_SIZE - drop))
    }

    /// The deadly part of a hazard tile (spikes or lava), if it is one.
    pub fn hazard_hitbox(&self, tx: i32, ty: i32) -> Option<(Vec2, Vec2)> {
        match self.tile(tx, ty) {
            Tile::Spikes => Some(self.spike_hitbox(tx, ty)),
            Tile::Lava => Some(self.lava_hitbox(tx, ty)),
            Tile::Empty | Tile::Solid => None,
        }
    }

    /// Does a box overlap any solid tile?
    pub fn overlaps_solid(&self, pos: Vec2, size: Vec2) -> bool {
        let (left, right) = tile_span(pos.x, pos.x + size.x);
        let (top, bottom) = tile_span(pos.y, pos.y + size.y);
        (top..=bottom).any(|ty| (left..=right).any(|tx| self.is_solid(tx, ty)))
    }

    /// Does a box touch the deadly part of any hazard tile?
    pub fn touches_hazard(&self, pos: Vec2, size: Vec2) -> bool {
        let (left, right) = tile_span(pos.x, pos.x + size.x);
        let (top, bottom) = tile_span(pos.y, pos.y + size.y);
        (top..=bottom).any(|ty| {
            (left..=right).any(|tx| {
                self.hazard_hitbox(tx, ty)
                    .is_some_and(|(hazard_pos, hazard_size)| boxes_overlap(pos, size, hazard_pos, hazard_size))
            })
        })
    }

    pub fn pixel_size(&self) -> Vec2 {
        vec2(self.width as f32 * TILE_SIZE, self.height as f32 * TILE_SIZE)
    }
}

/// Strict overlap test between two boxes: touching along an edge doesn't count.
pub fn boxes_overlap(a_pos: Vec2, a_size: Vec2, b_pos: Vec2, b_size: Vec2) -> bool {
    a_pos.x < b_pos.x + b_size.x
        && b_pos.x < a_pos.x + a_size.x
        && a_pos.y < b_pos.y + b_size.y
        && b_pos.y < a_pos.y + a_size.y
}

/// Which sides of the box hit a solid tile during a move.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Contacts {
    pub left: bool,
    pub right: bool,
    pub top: bool,
    pub bottom: bool,
}

/// Tile index containing pixel coordinate `p`. Uses floor() rather than `as i32`,
/// because `as` truncates toward zero, which would put -0.5 in tile 0 instead of -1.
fn tile_of(p: f32) -> i32 {
    (p / TILE_SIZE).floor() as i32
}

/// Inclusive range of tiles overlapped by the pixel span [min, max).
fn tile_span(min: f32, max: f32) -> (i32, i32) {
    (tile_of(min + EPS), tile_of(max - EPS))
}

/// Move a box by `delta`, stopping flush against solid tiles.
///
/// X is moved and resolved first, then Y. Doing the axes separately means a wall
/// can only stop horizontal movement and a floor only vertical movement, which is
/// what lets you slide along both.
///
/// Each axis is *swept*: we check every tile between the start and end positions
/// and stop at the first solid one. That makes it impossible to tunnel through thin
/// walls no matter how fast the box moves.
///
/// Assumes the box doesn't start out overlapping a solid tile.
pub fn move_and_collide(map: &Tilemap, pos: Vec2, size: Vec2, delta: Vec2) -> (Vec2, Contacts) {
    let mut contacts = Contacts::default();
    let mut pos = pos;

    // --- X axis: the rows the box covers stay fixed while we sweep across columns.
    let (row_top, row_bottom) = tile_span(pos.y, pos.y + size.y);
    let column_is_solid = |tx: i32| (row_top..=row_bottom).any(|ty| map.is_solid(tx, ty));

    if delta.x > 0.0 {
        let (_, first_col_now) = tile_span(pos.x, pos.x + size.x);
        let last_col = tile_of(pos.x + size.x + delta.x - EPS);
        pos.x += delta.x;
        for tx in first_col_now + 1..=last_col {
            if column_is_solid(tx) {
                pos.x = tx as f32 * TILE_SIZE - size.x;
                contacts.right = true;
                break;
            }
        }
    } else if delta.x < 0.0 {
        let (first_col_now, _) = tile_span(pos.x, pos.x + size.x);
        let last_col = tile_of(pos.x + delta.x + EPS);
        pos.x += delta.x;
        for tx in (last_col..first_col_now).rev() {
            if column_is_solid(tx) {
                pos.x = (tx + 1) as f32 * TILE_SIZE;
                contacts.left = true;
                break;
            }
        }
    }

    // --- Y axis: same thing, using the columns at the box's *new* x position.
    let (col_left, col_right) = tile_span(pos.x, pos.x + size.x);
    let row_is_solid = |ty: i32| (col_left..=col_right).any(|tx| map.is_solid(tx, ty));

    if delta.y > 0.0 {
        let (_, first_row_now) = tile_span(pos.y, pos.y + size.y);
        let last_row = tile_of(pos.y + size.y + delta.y - EPS);
        pos.y += delta.y;
        for ty in first_row_now + 1..=last_row {
            if row_is_solid(ty) {
                pos.y = ty as f32 * TILE_SIZE - size.y;
                contacts.bottom = true;
                break;
            }
        }
    } else if delta.y < 0.0 {
        let (first_row_now, _) = tile_span(pos.y, pos.y + size.y);
        let last_row = tile_of(pos.y + delta.y + EPS);
        pos.y += delta.y;
        for ty in (last_row..first_row_now).rev() {
            if row_is_solid(ty) {
                pos.y = (ty + 1) as f32 * TILE_SIZE;
                contacts.top = true;
                break;
            }
        }
    }

    (pos, contacts)
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: f32 = TILE_SIZE;
    const SIZE: Vec2 = Vec2::new(12.0, 14.0);

    /// 10 wide, 8 tall: walls left and right, floor at row 7, open above.
    fn room() -> Tilemap {
        Tilemap::from_ascii(&[
            "#........#",
            "#........#",
            "#........#",
            "#........#",
            "#........#",
            "#........#",
            "#........#",
            "##########",
        ])
    }

    /// Box standing on the floor of `room()` at pixel x.
    fn on_floor(x: f32) -> Vec2 {
        vec2(x, 7.0 * T - SIZE.y)
    }

    #[test]
    fn falls_and_lands_flush_on_floor() {
        let map = room();
        let (pos, c) = move_and_collide(&map, vec2(40.0, 20.0), SIZE, vec2(0.0, 500.0));
        assert_eq!(pos, on_floor(40.0));
        assert_eq!(c, Contacts { bottom: true, ..Default::default() });
    }

    #[test]
    fn free_movement_is_unchanged() {
        let map = room();
        let (pos, c) = move_and_collide(&map, vec2(40.0, 20.0), SIZE, vec2(3.5, -2.25));
        assert_eq!(pos, vec2(43.5, 17.75));
        assert_eq!(c, Contacts::default());
    }

    #[test]
    fn stops_at_wall_moving_right() {
        let map = room();
        let (pos, c) = move_and_collide(&map, on_floor(100.0), SIZE, vec2(200.0, 0.0));
        assert_eq!(pos.x, 9.0 * T - SIZE.x);
        assert!(c.right && !c.left && !c.top && !c.bottom);
    }

    #[test]
    fn stops_at_wall_moving_left() {
        let map = room();
        let (pos, c) = move_and_collide(&map, on_floor(40.0), SIZE, vec2(-200.0, 0.0));
        assert_eq!(pos.x, T);
        assert!(c.left && !c.right);
    }

    #[test]
    fn bonks_head_on_ceiling() {
        let map = Tilemap::from_ascii(&["#####", ".....", ".....", "#####"]);
        let (pos, c) = move_and_collide(&map, vec2(20.0, 30.0), SIZE, vec2(0.0, -100.0));
        assert_eq!(pos.y, T);
        assert_eq!(c, Contacts { top: true, ..Default::default() });
    }

    /// One-tile-thick wall at column 5 in an otherwise open strip.
    fn thin_vertical_wall() -> Tilemap {
        Tilemap::from_ascii(&["..........", ".....#....", ".....#....", ".....#....", "..........", ".........."])
    }

    /// One-tile-thick floor at row 5 in an otherwise open column.
    fn thin_horizontal_wall() -> Tilemap {
        Tilemap::from_ascii(&["....", "....", "....", "....", "....", "####", "....", "....", "....", "...."])
    }

    #[test]
    fn no_tunneling_right() {
        let map = thin_vertical_wall();
        // 8 tiles in one step, from well left of the wall to well past it.
        let (pos, c) = move_and_collide(&map, vec2(4.0, 2.0 * T), SIZE, vec2(8.0 * T, 0.0));
        assert_eq!(pos.x, 5.0 * T - SIZE.x);
        assert!(c.right);
    }

    #[test]
    fn no_tunneling_left() {
        let map = thin_vertical_wall();
        let (pos, c) = move_and_collide(&map, vec2(9.0 * T, 2.0 * T), SIZE, vec2(-8.0 * T, 0.0));
        assert_eq!(pos.x, 6.0 * T);
        assert!(c.left);
    }

    #[test]
    fn no_tunneling_down() {
        let map = thin_horizontal_wall();
        let (pos, c) = move_and_collide(&map, vec2(T, 0.0), SIZE, vec2(0.0, 9.0 * T));
        assert_eq!(pos.y, 5.0 * T - SIZE.y);
        assert!(c.bottom);
    }

    #[test]
    fn no_tunneling_up() {
        let map = thin_horizontal_wall();
        let (pos, c) = move_and_collide(&map, vec2(T, 9.0 * T), SIZE, vec2(0.0, -9.0 * T));
        assert_eq!(pos.y, 6.0 * T);
        assert!(c.top);
    }

    #[test]
    fn no_tunneling_with_diagonal_motion() {
        // Fast and slightly downward: X is swept first, so the wall still stops us.
        let map = thin_vertical_wall();
        let start = vec2(0.0, 2.0 * T + 1.0);
        let (pos, c) = move_and_collide(&map, start, SIZE, vec2(9.0 * T, 3.0));
        assert_eq!(pos.x, 5.0 * T - SIZE.x);
        assert!(c.right);
    }

    #[test]
    fn slides_along_floor_without_snagging_on_seams() {
        let map = room();
        let mut pos = on_floor(T);
        // Many small steps right, each also pushed slightly into the floor like gravity would.
        for _ in 0..40 {
            let (p, c) = move_and_collide(&map, pos, SIZE, vec2(2.3, 0.5));
            assert!(!c.right && !c.left, "snagged at x = {}", pos.x);
            assert!(c.bottom);
            assert_eq!(p.x, pos.x + 2.3);
            assert_eq!(p.y, pos.y, "must stay flush on the floor");
            pos = p;
        }
    }

    #[test]
    fn sliding_down_a_wall_does_not_catch() {
        let map = room();
        // Pressed flush against the right wall, moving down.
        let pos = vec2(9.0 * T - SIZE.x, 10.0);
        let (p, c) = move_and_collide(&map, pos, SIZE, vec2(0.0, 30.0));
        assert_eq!(p, vec2(pos.x, 40.0));
        assert_eq!(c, Contacts::default());
    }

    #[test]
    fn touching_is_not_overlapping() {
        let map = room();
        // Box flush against the left wall and resting on the floor: moving away from
        // either one must be free.
        let pos = vec2(T, 7.0 * T - SIZE.y);
        let (p, c) = move_and_collide(&map, pos, SIZE, vec2(5.0, -5.0));
        assert_eq!(p, pos + vec2(5.0, -5.0));
        assert_eq!(c, Contacts::default());
    }

    #[test]
    fn moving_exactly_onto_an_edge_does_not_overlap() {
        let map = room();
        // Ends with the bottom edge exactly on the floor's top: touching, so no contact yet.
        let (p, c) = move_and_collide(&map, vec2(40.0, 7.0 * T - SIZE.y - 10.0), SIZE, vec2(0.0, 10.0));
        assert_eq!(p.y, 7.0 * T - SIZE.y);
        assert!(!c.bottom);
    }

    #[test]
    fn diagonal_into_inside_corner_resolves_both_axes() {
        let map = room();
        let (pos, c) = move_and_collide(&map, vec2(100.0, 50.0), SIZE, vec2(300.0, 300.0));
        assert_eq!(pos, vec2(9.0 * T - SIZE.x, 7.0 * T - SIZE.y));
        assert!(c.right && c.bottom);
    }

    #[test]
    fn tile_of_handles_negative_coordinates() {
        assert_eq!(tile_of(-0.5), -1);
        assert_eq!(tile_of(-16.0), -1);
        assert_eq!(tile_of(-16.5), -2);
        assert_eq!(tile_of(0.0), 0);
        assert_eq!(tile_of(15.99), 0);
    }

    #[test]
    fn outside_left_right_and_top_is_solid() {
        let map = Tilemap::from_ascii(&["...", "...", "..."]);
        let (pos, c) = move_and_collide(&map, vec2(5.0, 5.0), vec2(4.0, 4.0), vec2(-50.0, -50.0));
        assert_eq!(pos, vec2(0.0, 0.0));
        assert!(c.left && c.top);
        let (pos, c) = move_and_collide(&map, vec2(5.0, 5.0), vec2(4.0, 4.0), vec2(500.0, 0.0));
        assert_eq!(pos.x, 3.0 * T - 4.0);
        assert!(c.right);
    }

    #[test]
    fn below_the_map_is_empty() {
        let map = Tilemap::from_ascii(&["...", "..."]);
        let (pos, c) = move_and_collide(&map, vec2(5.0, 5.0), vec2(4.0, 4.0), vec2(0.0, 500.0));
        assert_eq!(pos.y, 505.0);
        assert_eq!(c, Contacts::default());
    }

    #[test]
    fn spikes_are_not_solid() {
        let map = Tilemap::from_ascii(&["....", "..^.", "####"]);
        let (pos, c) = move_and_collide(&map, vec2(0.0, 2.0 * T - SIZE.y), SIZE, vec2(40.0, 0.0));
        assert_eq!(pos.x, 40.0);
        assert!(!c.right);
    }

    #[test]
    fn touching_spike_base_hurts_but_tips_are_forgiven() {
        let map = Tilemap::from_ascii(&["....", "..^.", "####"]);
        let floor_y = 2.0 * T - SIZE.y;
        // Standing in the spike tile: deadly.
        assert!(map.touches_hazard(vec2(2.0 * T, floor_y), SIZE));
        // Hovering just above the hitbox (inside the tile's top part): forgiven.
        let above_hitbox = 2.0 * T - SPIKE_HITBOX_HEIGHT - SIZE.y;
        assert!(!map.touches_hazard(vec2(2.0 * T, above_hitbox), SIZE));
        // Standing right beside the spikes: fine.
        assert!(!map.touches_hazard(vec2(T + SPIKE_HITBOX_INSET - SIZE.x, floor_y), SIZE));
    }

    #[test]
    fn lava_is_not_solid_and_its_surface_glow_is_forgiven() {
        // A lava pit two tiles deep in the floor.
        let map = Tilemap::from_ascii(&["......", "......", "##~~##", "##~~##"]);
        let (pos, c) = move_and_collide(&map, vec2(2.0 * T, 0.0), SIZE, vec2(0.0, 100.0));
        assert!(!c.bottom && pos.y > 2.0 * T, "falls into the lava");
        // Feet just inside the glow at the surface: fine. Any deeper: deadly.
        let skimming = 2.0 * T + LAVA_SURFACE_DROP - SIZE.y;
        assert!(!map.touches_hazard(vec2(2.0 * T, skimming), SIZE));
        assert!(map.touches_hazard(vec2(2.0 * T, skimming + 1.0), SIZE));
        // The lower lava tile is deadly right up to its top edge.
        let (lower, _) = map.lava_hitbox(2, 3);
        assert_eq!(lower.y, 3.0 * T);
    }

    #[test]
    fn ceiling_spikes_point_down() {
        let map = Tilemap::from_ascii(&["####", "..^.", "....", "####"]);
        assert!(map.spikes_point_down(2, 1));
        let (pos, _) = map.spike_hitbox(2, 1);
        assert_eq!(pos.y, T, "hitbox hugs the ceiling");
    }

    #[test]
    fn box_taller_than_a_tile_checks_every_row_it_covers() {
        // Wall only in row 2; a 40px-tall box spanning rows 0-2 must still hit it.
        let map = Tilemap::from_ascii(&["......", "......", "...#..", "......"]);
        let (pos, c) = move_and_collide(&map, vec2(0.0, 0.0), vec2(10.0, 40.0), vec2(80.0, 0.0));
        assert_eq!(pos.x, 3.0 * T - 10.0);
        assert!(c.right);
    }
}
