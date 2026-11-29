//! Test-only check that levels can be beaten, using the real player physics.
//!
//! Starting from the player spawn, it tries a fixed set of moves from every place the
//! player can stand: walk or run left/right for a while, then optionally jump (full or
//! short), with different amounts of steering in the air. Each move is simulated tick
//! by tick with `Player::update`. Wherever a move lands safely becomes a new place to
//! try moves from. Coins and the exit count as reachable if some safe move touches them.
//!
//! It's an approximation, so a pass means "beatable in principle", not "fun":
//! - Enemies are ignored (they can be stomped or jumped over).
//! - Moving platforms are tested as a handful of frozen snapshots along their path, all
//!   present at once. Standing on any snapshot lets you ride to every other snapshot of
//!   that platform. Waiting for a platform to come to you is only possible on solid
//!   ground, so a move that starts on a platform must not land on a platform: going
//!   straight from one platform to another would depend on their timing, which the
//!   frozen snapshots can't see. (All platforms move at the same speed and start
//!   together, so two of them can stay out of reach of each other forever.)

use std::collections::{HashSet, VecDeque};

use macroquad::math::Vec2;
#[cfg(test)]
use macroquad::math::vec2;

use crate::collision::boxes_overlap;
use crate::game::{COIN_BOX, EXIT_SIZE};
use crate::input::Input;
use crate::level::{box_at_feet, Level};
use crate::platform::{Platform, PlatformDef};
use crate::player::Player;
use crate::tuning::*;

/// Snapshots per moving platform, evenly spaced from start to end.
const PLATFORM_SAMPLES: usize = 5;
/// Longest a single move may take before we give up on it.
const MAX_MOVE_TICKS: u32 = 200;

/// Where the player is standing: on a tile (by the tile cell its feet are in), or on
/// snapshot `sample` of platform `platform`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Spot {
    Tile(i32, i32),
    Platform { platform: usize, sample: usize },
}

/// One move: hold `dir` for `run_ticks` on the ground, then jump (holding the button for
/// `jump_hold` ticks; None = don't jump, just walk), steering `dir` for `air_ticks`.
#[derive(Clone, Copy, Debug)]
struct Move {
    dir: f32,
    run_ticks: u32,
    jump_hold: Option<u32>,
    air_ticks: u32,
}

fn all_moves() -> Vec<Move> {
    let mut moves = Vec::new();
    for dir in [-1.0, 1.0] {
        for run_ticks in [0, 6, 14, 30] {
            for jump_hold in [Some(40), Some(5)] {
                for air_ticks in [0, 8, 16, 26, 200] {
                    moves.push(Move { dir, run_ticks, jump_hold, air_ticks });
                }
            }
        }
        // Walking (off ledges, along floors) without jumping.
        for run_ticks in [4, 10, 25, 60] {
            moves.push(Move { dir, run_ticks, jump_hold: None, air_ticks: 200 });
        }
    }
    // Straight up.
    for jump_hold in [Some(40), Some(5)] {
        moves.push(Move { dir: 0.0, run_ticks: 0, jump_hold, air_ticks: 0 });
    }
    moves
}

pub struct Report {
    pub exit_reached: bool,
    /// Coins no move touched, by position.
    pub unreachable_coins: Vec<Vec2>,
    /// The tile cells the player could stand in, for drawing a map when a test fails.
    pub standable: HashSet<(i32, i32)>,
}

impl Report {
    /// The level's tiles with reachable standing spots marked '*' and unreachable coins
    /// marked '?', to show where the problem is.
    pub fn map(&self, level: &Level) -> String {
        let mut out = String::new();
        for ty in 0..level.map.height as i32 {
            for tx in 0..level.map.width as i32 {
                let at_coin = self.unreachable_coins.iter().any(|c| (c.x / TILE_SIZE) as i32 == tx && (c.y / TILE_SIZE) as i32 == ty);
                out.push(if at_coin {
                    '?'
                } else if self.standable.contains(&(tx, ty)) {
                    '*'
                } else {
                    match level.map.tile(tx, ty) {
                        crate::collision::Tile::Solid => '#',
                        crate::collision::Tile::Spikes => '^',
                        crate::collision::Tile::Lava => '~',
                        crate::collision::Tile::Empty => '.',
                    }
                });
            }
            out.push('\n');
        }
        out
    }
}

/// Frozen snapshots of every platform, plus which (platform, sample) each one is.
fn platform_snapshots(level: &Level) -> (Vec<Platform>, Vec<(usize, usize)>) {
    let mut snapshots = Vec::new();
    let mut ids = Vec::new();
    for (i, def) in level.platforms.iter().enumerate() {
        for s in 0..PLATFORM_SAMPLES {
            let t = s as f32 / (PLATFORM_SAMPLES - 1) as f32;
            let at = def.start.lerp(def.end, t);
            snapshots.push(Platform::new(&PlatformDef { start: at, end: at, size: def.size }));
            ids.push((i, s));
        }
    }
    (snapshots, ids)
}

pub fn check(level: &Level) -> Report {
    let (snapshots, snapshot_ids) = platform_snapshots(level);
    let moves = all_moves();
    let exit_box = box_at_feet(level.exit, EXIT_SIZE);

    let mut coin_taken = vec![false; level.coins.len()];
    let mut exit_reached = false;
    let mut seen: HashSet<Spot> = HashSet::new();
    let mut standable = HashSet::new();
    // Each entry: a spot and the top-left player position to start moves from.
    let mut queue: VecDeque<(Spot, Vec2)> = VecDeque::new();

    let start = Player::spawn_at_feet(level.player_spawn).pos;
    queue.push_back((spot_of(&settle(level, &snapshots, start), &snapshot_ids), start));

    while let Some((spot, pos)) = queue.pop_front() {
        if !seen.insert(spot) {
            continue;
        }
        if let Spot::Tile(tx, ty) = spot {
            standable.insert((tx, ty));
        }
        // Riding: standing on one snapshot of a platform means you can get to the others.
        if let Spot::Platform { platform, sample } = spot {
            let here = snapshots[platform * PLATFORM_SAMPLES + sample].pos;
            for other in 0..PLATFORM_SAMPLES {
                let there = snapshots[platform * PLATFORM_SAMPLES + other].pos;
                queue.push_back((Spot::Platform { platform, sample: other }, pos - here + there));
            }
        }

        let on_platform = matches!(spot, Spot::Platform { .. });
        for m in &moves {
            let Some(outcome) = simulate(level, &snapshots, pos, *m, exit_box) else {
                continue; // died or never landed
            };
            if on_platform && outcome.player.riding.is_some() {
                continue; // platform to platform: depends on timing, see the top of this file
            }
            for (i, taken) in outcome.coins.iter().enumerate() {
                coin_taken[i] |= *taken;
            }
            exit_reached |= outcome.touched_exit;
            let landed_spot = spot_of(&outcome.player, &snapshot_ids);
            if !seen.contains(&landed_spot) {
                queue.push_back((landed_spot, outcome.player.pos));
            }
        }
    }

    let unreachable_coins = level.coins.iter().zip(&coin_taken).filter(|(_, &t)| !t).map(|(&c, _)| c).collect();
    Report { exit_reached, unreachable_coins, standable }
}

/// Let a freshly placed player drop onto whatever is below it.
fn settle(level: &Level, snapshots: &[Platform], pos: Vec2) -> Player {
    let mut p = Player::new(pos);
    for _ in 0..30 {
        p.update(&Input::default(), &level.map, snapshots, DT);
        if p.grounded {
            break;
        }
    }
    p
}

fn spot_of(p: &Player, snapshot_ids: &[(usize, usize)]) -> Spot {
    match p.riding {
        Some(i) => {
            let (platform, sample) = snapshot_ids[i];
            Spot::Platform { platform, sample }
        }
        None => {
            let center = p.center();
            Spot::Tile((center.x / TILE_SIZE).floor() as i32, ((p.pos.y + PLAYER_H - 1.0) / TILE_SIZE).floor() as i32)
        }
    }
}

struct Outcome {
    player: Player,
    coins: Vec<bool>,
    touched_exit: bool,
}

/// Play one move from a standing start. None if the player dies or doesn't land.
fn simulate(level: &Level, snapshots: &[Platform], start: Vec2, m: Move, exit_box: Vec2) -> Option<Outcome> {
    let mut p = settle(level, snapshots, start);
    if !p.grounded {
        return None;
    }
    let mut coins = vec![false; level.coins.len()];
    let mut touched_exit = false;
    let mut was_airborne = false;
    let mut jumped_at = None;

    for tick in 0..MAX_MOVE_TICKS {
        let on_ground_phase = jumped_at.is_none() && tick < m.run_ticks + 1;
        let jump_now = m.jump_hold.is_some() && jumped_at.is_none() && tick >= m.run_ticks;
        if jump_now {
            jumped_at = Some(tick);
        }
        let since_jump = jumped_at.map(|t| tick - t);
        let steering = match since_jump {
            Some(t) => t < m.air_ticks,
            None => on_ground_phase || m.jump_hold.is_none() && tick < m.run_ticks,
        };
        let input = Input {
            left: steering && m.dir < 0.0,
            right: steering && m.dir > 0.0,
            jump_pressed: jump_now,
            jump_held: since_jump.is_some_and(|t| t < m.jump_hold.unwrap_or(0)),
        };
        p.update(&input, &level.map, snapshots, DT);

        let (pos, size) = (p.pos, p.size());
        if level.map.touches_hazard(pos, size) || pos.y > level.map.pixel_size().y {
            return None;
        }
        for (i, &c) in level.coins.iter().enumerate() {
            coins[i] |= boxes_overlap(pos, size, c - COIN_BOX / 2.0, COIN_BOX);
        }
        touched_exit |= boxes_overlap(pos, size, exit_box, EXIT_SIZE);

        was_airborne |= !p.grounded;
        let walking_done = m.jump_hold.is_none() && tick >= m.run_ticks && p.vel.x == 0.0;
        if p.grounded && (was_airborne || walking_done) {
            return Some(Outcome { player: p, coins, touched_exit });
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::tests::level_from_ascii;
    use crate::level::{parse_ldtk, WORLD_JSON};

    #[test]
    fn finds_a_simple_jump_and_rejects_an_impossible_one() {
        // A 3-tile pit is jumpable; the 8-tile pit in the second level isn't.
        let easy = level_from_ascii(&["#...........#", "#P.........X#", "####...######"]);
        assert!(check(&easy).exit_reached);
        let impossible = level_from_ascii(&["#................#", "#P..............X#", "###........#######"]);
        assert!(!check(&impossible).exit_reached);
    }

    #[test]
    fn spikes_block_the_way() {
        let blocked = level_from_ascii(&["#................#", "#P..............X#", "##^^^^^^^^^^^^^^##"]);
        assert!(!check(&blocked).exit_reached);
    }

    #[test]
    fn lava_blocks_the_way() {
        // (Extra empty rows on top: the space above the map counts as solid, so without
        // them there's no headroom to jump.)
        let open = "#................#";
        let blocked = level_from_ascii(&[open, open, open, "#P..............X#", "##~~~~~~~~~~~~~~##"]);
        assert!(!check(&blocked).exit_reached);
        let jumpable = level_from_ascii(&[open, open, open, "#P..............X#", "#####~~~##########"]);
        assert!(check(&jumpable).exit_reached);
    }

    #[test]
    fn a_too_high_coin_is_reported() {
        let level = level_from_ascii(&["#.......#", "#...o...#", "#.......#", "#.......#", "#.......#", "#P.....X#", "#########"]);
        let report = check(&level);
        assert!(report.exit_reached);
        assert_eq!(report.unreachable_coins.len(), 1);
    }

    #[test]
    fn platform_to_platform_jumps_do_not_count() {
        use crate::platform::PlatformDef;
        // Spikes everywhere between the two ledges; two ferries meet in the middle.
        let mut level = level_from_ascii(&["#....................#", "#P..................X#", "##^^^^^^^^^^^^^^^^^^##"]);
        let ferry = |from: f32, to: f32| PlatformDef { start: vec2(from, 32.0), end: vec2(to, 32.0), size: vec2(48.0, 8.0) };
        level.platforms.push(ferry(32.0, 112.0));
        level.platforms.push(ferry(176.0, 256.0));
        assert!(!check(&level).exit_reached, "needs a jump straight from one ferry to the other");
        // With a pillar to wait on in between, it's fine.
        level.map.set(10, 2, crate::collision::Tile::Solid);
        level.map.set(11, 2, crate::collision::Tile::Solid);
        assert!(check(&level).exit_reached);
    }

    #[test]
    fn every_shipped_level_is_beatable_with_every_coin() {
        // Check every level before failing, so one run shows all the problems.
        let mut problems = String::new();
        for level in parse_ldtk(WORLD_JSON).unwrap() {
            let report = check(&level);
            if !report.exit_reached || !report.unreachable_coins.is_empty() {
                problems += &format!(
                    "\n{}: exit reachable: {}, unreachable coins (marked ?): {:?}\n{}",
                    level.name,
                    report.exit_reached,
                    report.unreachable_coins,
                    report.map(&level)
                );
            }
        }
        assert!(problems.is_empty(), "{problems}");
    }
}
