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
| F1                    | Toggle debug overlay |

## Tuning

Every movement constant lives in `src/tuning.rs`, with a comment on each one.
Physics runs at a fixed 60 Hz, so the "frames" in that file are physics ticks.
