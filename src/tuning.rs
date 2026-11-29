//! Every gameplay number lives here so it can be tuned in one place, along with the
//! main knobs for visual effects and the colors that are the same in every scene.
//! Scene colors (sky, background, tiles) are in theme.rs. Pixel-level drawing details,
//! like where the eyes sit or how tall the background hills are, live next to the code
//! that draws them in render.rs, background.rs and effects.rs.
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

/// The game is drawn at VIEW_WIDTH × VIEW_HEIGHT pixels, then scaled up to the window by
/// the largest whole number that fits (black bars fill the rest). Whole-number scaling
/// keeps every pixel square and sharp. The default 960×540 window is exactly 3×.
pub const VIEW_WIDTH: f32 = 320.0;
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
// Level objects
// ---------------------------------------------------------------------------

/// Spikes only hurt where they're solid metal: a strip this many px tall at the
/// spikes' base, inset SPIKE_HITBOX_INSET px from each side of the tile. The pointy
/// tips are forgiven, so near-misses don't feel unfair.
pub const SPIKE_HITBOX_HEIGHT: f32 = 7.0;
pub const SPIKE_HITBOX_INSET: f32 = 2.0;

/// Lava's top this many px are just its glow: touching only that is safe, so landing
/// right at the edge of a pool doesn't feel unfair.
pub const LAVA_SURFACE_DROP: f32 = 4.0;

/// Moving platform speed in px/s, and how long it waits at each end (frames).
pub const PLATFORM_SPEED: f32 = 40.0;
pub const PLATFORM_PAUSE_FRAMES: u32 = 30;

/// Coin pickup box, in px (square, centered on the coin).
pub const COIN_SIZE: f32 = 10.0;

/// Checkpoint flag touch box in px (bottom-centered on the flag pole).
pub const CHECKPOINT_W: f32 = 12.0;
pub const CHECKPOINT_H: f32 = 16.0;

/// Exit door touch box in px (bottom-centered on where it's placed).
pub const EXIT_W: f32 = 16.0;
pub const EXIT_H: f32 = 24.0;

/// Frames between touching the exit and the next level starting (the last
/// FADE_FRAMES of it fade to black).
pub const LEVEL_COMPLETE_FRAMES: u32 = 90;

/// Frames the level name stays on screen when a level starts.
pub const LEVEL_TITLE_FRAMES: u32 = 150;

/// Start screen: while left/right is held, the level selection moves once every this
/// many frames.
pub const MENU_REPEAT_FRAMES: u32 = 12;

/// Start screen: how fast the camera drifts across the level behind the title.
/// Higher = faster; at 0.25 a full sweep there and back takes about 25 seconds.
pub const TITLE_PAN_SPEED: f32 = 0.25;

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

/// Spiky enemies (can't be stomped) walk a little slower, to give you time to jump them.
pub const SPIKY_SPEED: f32 = 22.0;

/// Flyer collision box in px, and how fast it glides along its path (px/s).
pub const FLYER_W: f32 = 14.0;
pub const FLYER_H: f32 = 10.0;
pub const FLYER_SPEED: f32 = 35.0;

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
// Visual feedback. None of this changes how anything moves, but hitstop and the death
// sequence do pause the game for their duration.
// ---------------------------------------------------------------------------

/// On jumping, the player is drawn this much taller (0.25 = 25%) and proportionally
/// thinner, then springs back.
pub const JUMP_STRETCH: f32 = 0.25;

/// On landing at MAX_FALL_SPEED, the player is drawn this much shorter and wider.
/// Softer landings squash proportionally less.
pub const LAND_SQUASH: f32 = 0.35;

/// Landings slower than this (px/s) don't squash or kick up dust, so walking off a
/// small step doesn't look like a crash.
pub const LAND_EFFECT_MIN_SPEED: f32 = 120.0;

/// How quickly squash/stretch springs back: the fraction of the way back to normal
/// shape covered each frame.
pub const SQUASH_RECOVERY: f32 = 0.18;

/// Dust particles kicked up by a jump, and by a hard landing.
pub const DUST_ON_JUMP: u32 = 5;
pub const DUST_ON_LAND: u32 = 8;

/// Chunks that fly out when an enemy is stomped, and when the player dies.
pub const BURST_ON_STOMP: u32 = 14;
pub const BURST_ON_DEATH: u32 = 24;

/// The whole game freezes for this many frames when you stomp an enemy ("hitstop").
/// A tiny pause makes the hit feel weighty. 0 = off.
pub const HITSTOP_FRAMES: u32 = 3;

/// Screen shake is driven by a "trauma" value from 0 to 1. Each event adds to it, it
/// fades by SHAKE_DECAY per frame, and the shake distance is trauma² × SHAKE_MAX_OFFSET
/// px, so small bumps are subtle and big hits are strong.
pub const SHAKE_MAX_OFFSET: f32 = 4.0;
pub const SHAKE_DECAY: f32 = 0.04;
pub const SHAKE_ON_STOMP: f32 = 0.45;
pub const SHAKE_ON_DEATH: f32 = 0.8;

/// After being hit, frames until the level restarts. The screen fades to black over the
/// last FADE_FRAMES of this, then fades back in over FADE_FRAMES after the restart.
/// Falling into a pit skips straight to the fade, since there's nothing left to see.
pub const DEATH_FRAMES: u32 = 50;
pub const FADE_FRAMES: u32 = 20;

/// How often the player blinks (frames between blinks), and how long a blink lasts.
pub const BLINK_INTERVAL_FRAMES: u64 = 200;
pub const BLINK_FRAMES: u64 = 7;

// ---------------------------------------------------------------------------
// Sound
// ---------------------------------------------------------------------------

/// Volume of sound effects and of the background music, from 0.0 (silent) to 1.0.
pub const SFX_VOLUME: f32 = 0.5;
pub const MUSIC_VOLUME: f32 = 0.3;

// ---------------------------------------------------------------------------
// Colors
// ---------------------------------------------------------------------------

// The sky, background and tile colors depend on the scene (one per 10 levels) and
// live in theme.rs. The colors here are the same in every scene.

/// Characters. The outline is a dark border that keeps them readable on any background.
pub const COLOR_OUTLINE: Color = Color::new(0.08, 0.06, 0.12, 1.0);
pub const COLOR_PLAYER: Color = Color::new(1.0, 0.76, 0.27, 1.0);
pub const COLOR_PLAYER_SHADE: Color = Color::new(0.85, 0.54, 0.17, 1.0);
pub const COLOR_ENEMY: Color = Color::new(0.91, 0.31, 0.36, 1.0);
pub const COLOR_ENEMY_SHADE: Color = Color::new(0.64, 0.19, 0.29, 1.0);
pub const COLOR_SPIKY: Color = Color::new(0.56, 0.40, 0.82, 1.0);
pub const COLOR_SPIKY_SHADE: Color = Color::new(0.36, 0.24, 0.58, 1.0);
pub const COLOR_FLYER: Color = Color::new(0.96, 0.47, 0.72, 1.0);
pub const COLOR_FLYER_SHADE: Color = Color::new(0.72, 0.28, 0.52, 1.0);
pub const COLOR_WING: Color = Color::new(0.98, 0.92, 0.96, 1.0);
pub const COLOR_EYE: Color = Color::new(1.0, 0.97, 0.91, 1.0);
pub const COLOR_PUPIL: Color = Color::new(0.10, 0.08, 0.14, 1.0);

/// Particles.
pub const COLOR_DUST: Color = Color::new(0.85, 0.81, 0.91, 1.0);

/// Lava, from its bright surface glints down to the deep pool.
pub const COLOR_LAVA_GLOW: Color = Color::new(1.0, 0.97, 0.75, 1.0);
pub const COLOR_LAVA_BRIGHT: Color = Color::new(1.0, 0.82, 0.30, 1.0);
pub const COLOR_LAVA: Color = Color::new(1.0, 0.45, 0.10, 1.0);
pub const COLOR_LAVA_DEEP: Color = Color::new(0.72, 0.16, 0.05, 1.0);

/// Level objects.
pub const COLOR_SPIKE: Color = Color::new(0.78, 0.80, 0.88, 1.0);
pub const COLOR_SPIKE_SHADE: Color = Color::new(0.50, 0.52, 0.64, 1.0);
pub const COLOR_COIN: Color = Color::new(1.0, 0.80, 0.20, 1.0);
pub const COLOR_COIN_SHADE: Color = Color::new(0.85, 0.52, 0.10, 1.0);
pub const COLOR_COIN_LIGHT: Color = Color::new(1.0, 0.96, 0.70, 1.0);
pub const COLOR_PLATFORM: Color = Color::new(0.62, 0.45, 0.32, 1.0);
pub const COLOR_PLATFORM_LIGHT: Color = Color::new(0.80, 0.62, 0.45, 1.0);
pub const COLOR_PLATFORM_SHADE: Color = Color::new(0.42, 0.28, 0.20, 1.0);
pub const COLOR_FLAG_POLE: Color = Color::new(0.70, 0.70, 0.78, 1.0);
pub const COLOR_FLAG_IDLE: Color = Color::new(0.55, 0.50, 0.62, 1.0);
pub const COLOR_FLAG_ACTIVE: Color = Color::new(0.40, 0.90, 0.55, 1.0);
pub const COLOR_EXIT_FRAME: Color = Color::new(0.30, 0.26, 0.40, 1.0);
pub const COLOR_EXIT_GLOW: Color = Color::new(0.45, 0.80, 1.0, 1.0);
pub const COLOR_EXIT_LIGHT: Color = Color::new(0.85, 0.97, 1.0, 1.0);

/// Debug overlay: the player's collision box.
pub const COLOR_DEBUG_BOX: Color = Color::new(0.2, 1.0, 0.4, 1.0);
/// Debug overlay: solid tiles near the player (the ones collision is checking).
/// Debug colors are drawn into the low-res image, so keep them opaque (see render.rs).
pub const COLOR_DEBUG_TILE: Color = Color::new(0.3, 0.7, 1.0, 1.0);
/// Debug overlay: the side of the player that touched a tile this frame.
pub const COLOR_DEBUG_CONTACT: Color = Color::new(1.0, 0.25, 0.25, 1.0);
/// Debug overlay: spawn points loaded from the level file.
pub const COLOR_DEBUG_SPAWN: Color = Color::new(1.0, 0.4, 1.0, 1.0);
/// Debug overlay: camera center, and a line to the point it's following.
pub const COLOR_DEBUG_CAMERA: Color = Color::new(1.0, 1.0, 0.3, 1.0);
/// Debug overlay: enemy collision boxes, facing direction and ledge probe.
pub const COLOR_DEBUG_ENEMY: Color = Color::new(1.0, 0.6, 0.1, 1.0);
