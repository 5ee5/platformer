# Platformer

A small 2D platformer in Rust + [macroquad](https://macroquad.rs). Placeholder art only (colored rectangles).

## Run

    cargo run --release

Run tests with `cargo test`.

## Controls

| Key                   | Action               |
|-----------------------|----------------------|
| A / D or ← / →        | Move                 |
| Space / Z / W / ↑     | Jump (hold = higher) |
| R                     | Reload level / restart |
| F1                    | Toggle debug overlay |

## Levels

Levels are [LDtk](https://ldtk.io) projects, loaded at runtime from `assets/levels/test.ldtk`
(relative to the directory you run from). Edit in LDtk, save, and press R in game.

The loader reads the first level in the project and expects:

- an IntGrid layer named `Collision` with a 16 px grid; any non-zero value is solid
- one `PlayerStart` entity and any number of `Enemy` entities (on any layer)
- "Save levels to separate files" turned off

Outside the level, the left, right and top edges count as solid. Falling off the bottom,
or touching an enemy anywhere except from above, restarts the level. Landing on an enemy
stomps it and bounces you.

## Tuning

Every movement constant lives in `src/tuning.rs`, with a comment on each one.
Physics runs at a fixed 60 Hz, so the "frames" in that file are physics ticks.
The same file has the knobs for the visual effects (squash & stretch, particles, screen
shake, hitstop, death fade) and the color palette.

## Look

Everything is drawn in code from rectangles and a few circles; there are no image files.
The game renders at 320×180 and is scaled up by whole numbers with sharp pixels, so the
window shows black bars when its size isn't an exact multiple.
