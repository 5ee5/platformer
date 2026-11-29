//! Every gameplay number lives here so it can be tuned in one place.
//!
//! Units:
//! - Distances are in world pixels. One tile is 16 px.
//! - Speeds are in px/second. Accelerations are in px/second².
//! - +y points DOWN (screen convention): negative y velocity means moving up.
//! - "Frames" means physics ticks, which run at `PHYSICS_HZ` no matter what the
//!   monitor refresh rate is. At 60 Hz, 1 frame = 1/60 s ≈ 16.7 ms.

use macroquad::color::Color;

// ---------------------------------------------------------------------------
// Simulation
// ---------------------------------------------------------------------------

/// Physics ticks per second. All movement is simulated in fixed steps of 1/PHYSICS_HZ.
pub const PHYSICS_HZ: f32 = 60.0;

/// Length of one physics tick in seconds (derived, don't edit).
pub const DT: f32 = 1.0 / PHYSICS_HZ;

/// Max physics ticks to run in a single rendered frame. If the game stalls
/// (window drag, breakpoint) we drop the backlog instead of fast-forwarding.
pub const MAX_STEPS_PER_FRAME: u32 = 5;

// ---------------------------------------------------------------------------
// World
// ---------------------------------------------------------------------------

/// Size of one level tile in px (tiles are square).
pub const TILE_SIZE: f32 = 16.0;

// ---------------------------------------------------------------------------
// View
// ---------------------------------------------------------------------------

/// How many world pixels tall the visible area is. The window is scaled to fit,
/// so a smaller number = more zoomed in.
pub const VIEW_HEIGHT: f32 = 180.0;

/// Camera smoothing: each frame the camera moves this fraction of the remaining
/// distance to the player. 1.0 = locked to the player, smaller = lazier.
/// At 0.12 it covers ~90% of a sudden jump in distance in about 18 frames (0.3 s).
/// Note it's per physics frame, so changing PHYSICS_HZ changes the feel.
pub const CAMERA_LERP: f32 = 0.12;

// ---------------------------------------------------------------------------
// Player size
// ---------------------------------------------------------------------------

/// Player collision box width in px.
pub const PLAYER_W: f32 = 12.0;
/// Player collision box height in px. Kept under one tile (16) so the player fits
/// through 1-tile-high corridors.
pub const PLAYER_H: f32 = 14.0;

// ---------------------------------------------------------------------------
// Horizontal movement
// ---------------------------------------------------------------------------

/// Top running speed in px/s.
pub const MAX_RUN_SPEED: f32 = 140.0;

/// How fast you speed up toward MAX_RUN_SPEED while holding a direction (px/s²).
/// MAX_RUN_SPEED / RUN_ACCEL = seconds from standstill to full speed (~0.12 s).
pub const RUN_ACCEL: f32 = 1200.0;

/// How fast you slow to a stop when no direction is held (px/s²).
/// Lower = more slide.
pub const RUN_DECEL: f32 = 1600.0;

/// Acceleration used when holding the direction opposite to your current
/// velocity (px/s²). Higher than RUN_ACCEL so turning around feels snappy.
pub const TURN_ACCEL: f32 = 2400.0;

/// Multiplier on all horizontal acceleration/deceleration while airborne.
/// 1.0 = same control as on the ground, 0.0 = no air control at all.
pub const AIR_ACCEL_MULT: f32 = 0.65;

// ---------------------------------------------------------------------------
// Vertical movement
// ---------------------------------------------------------------------------

/// Downward acceleration while rising (px/s²). Together with JUMP_SPEED this sets
/// the jump height.
pub const GRAVITY: f32 = 1100.0;

/// Gravity is multiplied by this while falling (vel.y >= 0). Values > 1 make jumps
/// rise floatily but come down fast, which feels heavier and more controllable.
pub const FALL_GRAVITY_MULT: f32 = 1.6;

/// Terminal velocity: falling speed is capped at this (px/s).
pub const MAX_FALL_SPEED: f32 = 400.0;

/// Upward speed applied at the moment of jumping (px/s).
/// Peak height ≈ JUMP_SPEED² / (2 · GRAVITY) ≈ 56 px ≈ 3.5 tiles.
pub const JUMP_SPEED: f32 = 350.0;

/// Variable jump height: if jump is released while still rising, upward speed is
/// multiplied by this once. 1.0 = no effect, 0.0 = stop rising instantly.
/// Height scales with speed², so 0.4 cuts the remaining rise to 0.4² = 16%.
pub const JUMP_CUT_MULT: f32 = 0.4;

/// Coyote time: after walking off a ledge you can still jump for this many frames.
/// 0 = disabled.
pub const COYOTE_FRAMES: u32 = 6;

/// Jump buffering: a jump pressed up to this many frames before you can jump
/// (e.g. just before landing) is remembered and fires as soon as it's possible.
/// 0 = disabled.
pub const JUMP_BUFFER_FRAMES: u32 = 6;

// ---------------------------------------------------------------------------
// Enemy
// ---------------------------------------------------------------------------

/// Enemy collision box width in px.
pub const ENEMY_W: f32 = 14.0;
/// Enemy collision box height in px.
pub const ENEMY_H: f32 = 12.0;

/// Enemy walking speed in px/s. Enemies use the same GRAVITY and MAX_FALL_SPEED
/// as the player.
pub const ENEMY_SPEED: f32 = 30.0;

/// Upward speed given to the player after stomping an enemy (px/s).
/// Peak bounce height ≈ STOMP_BOUNCE_SPEED² / (2 · GRAVITY) ≈ 31 px.
pub const STOMP_BOUNCE_SPEED: f32 = 260.0;

/// How far below the enemy's top edge (px) the player's feet may have been on the
/// previous frame and still count as a stomp. Larger = more forgiving stomps;
/// too large and brushing the enemy's upper side counts as a stomp.
pub const STOMP_TOLERANCE: f32 = 4.0;

/// How many frames a stomped enemy stays on screen (flattened) before disappearing.
pub const ENEMY_SQUASH_FRAMES: u32 = 20;

// ---------------------------------------------------------------------------
// Colors (placeholder art)
// ---------------------------------------------------------------------------

pub const COLOR_BACKGROUND: Color = Color::new(0.10, 0.11, 0.16, 1.0);
pub const COLOR_PLAYER: Color = Color::new(0.95, 0.75, 0.25, 1.0);
pub const COLOR_ENEMY: Color = Color::new(0.88, 0.28, 0.28, 1.0);
pub const COLOR_TILE: Color = Color::new(0.35, 0.38, 0.48, 1.0);
/// Debug overlay: the player's collision box.
pub const COLOR_DEBUG_BOX: Color = Color::new(0.2, 1.0, 0.4, 1.0);
/// Debug overlay: solid tiles near the player (the ones collision is checking).
pub const COLOR_DEBUG_TILE: Color = Color::new(0.3, 0.7, 1.0, 0.8);
/// Debug overlay: the side of the player that touched a tile this frame.
pub const COLOR_DEBUG_CONTACT: Color = Color::new(1.0, 0.25, 0.25, 1.0);
/// Debug overlay: spawn points loaded from the level file.
pub const COLOR_DEBUG_SPAWN: Color = Color::new(1.0, 0.4, 1.0, 1.0);
/// Debug overlay: camera center, and a line to the point it's following.
pub const COLOR_DEBUG_CAMERA: Color = Color::new(1.0, 1.0, 0.3, 0.8);
/// Debug overlay: enemy collision boxes, facing direction and ledge probe.
pub const COLOR_DEBUG_ENEMY: Color = Color::new(1.0, 0.6, 0.1, 1.0);
