# Platformer

A small 2D platformer in Rust + [macroquad](https://macroquad.rs). Placeholder art only (colored rectangles).

## Run

    cargo run --release

Run tests with `cargo test`.

To put Platformer in your Linux program list, run `./linux/install.sh`. It builds the
game into `~/.local/bin/platformer`, copies the levels to `~/.local/share/platformer/assets`
and adds an icon and a menu entry for your user, no root needed. The menu entry starts
the game in that folder so it finds its levels. Run it again after pulling or editing
levels to update, or with `--uninstall` to remove it. Your save stays either way.

## Controls

| Key                   | Action                                  |
|-----------------------|-----------------------------------------|
| A / D or ← / →        | Move                                    |
| Space / Z / W / ↑     | Jump (hold = higher); start a level from the start screen |
| ← / → on start screen | Pick a level                            |
| Esc                   | Back to the start screen                |
| R                     | Reload levels from disk, restart this one |
| F2 / F3               | Previous / next level (for testing)     |
| M                     | Mute / unmute sound                     |
| F1                    | Toggle debug overlay                    |

## Levels

All 40 levels live in one [LDtk](https://ldtk.io) project, `assets/levels/world.ldtk`,
loaded at runtime (relative to the directory you run from). They're played in the order
of LDtk's level list, and the start screen lets you jump to any of them. Edit in LDtk,
save, and press R in game.

Each level needs:

- an IntGrid layer named `Collision` with a 16 px grid: value 1 = solid, 2 = spikes, 3 = lava
- one `PlayerStart` and one `Exit` entity

and can have any number of:

- `Enemy`: walks back and forth, turns at walls, ledges and spikes. Stomp it from above.
- `Spiky`: walks like an `Enemy`, a bit slower, but with spikes on its back: stomping it
  hurts you, so jump over it. Give it room: tests require 4 empty tiles above wherever it
  walks.
- `Flyer`: floats back and forth in the air, ignoring gravity and walls. Set its `end`
  point to the cell whose center it flies to (without one it hovers in place). Stomp it
  from above.
- `Coin`: collectible. Coins stay collected if you die, and reset when the level starts over.
- `Checkpoint`: touch it and you respawn there instead of at the start.
- `MovingPlatform`: resize it horizontally in LDtk, and set its `end` point to the cell
  where its top-left corner should travel to. You can jump up through it and land on top.

"Save levels to separate files" must be turned off. Outside a level, the left, right and
top edges count as solid. Falling off the bottom, touching spikes or lava, or touching an enemy
anywhere except from above sends you back to the last checkpoint.

The shipped levels were built with `tools/gen_world.py`, which writes the whole
`world.ldtk` from level-building functions. Editing in LDtk is the normal way to change
levels. The script is there if you'd rather design them in code. It won't overwrite a
file that's been edited in LDtk unless you pass `--force`. See the top of the script.

`cargo test` also checks that every level can be finished with every coin collected,
by trying runs and jumps from everywhere the player can stand, using the real player
physics (see `src/reachability.rs`). It ignores enemies and assumes you can wait for
moving platforms, so it catches impossible jumps rather than judging difficulty.

## Sound

All sound effects and the three scene tunes are synthesized in code at startup
(`src/synth.rs`): no audio files. On Linux this needs ALSA (`libasound`), which nearly
every desktop has (Gentoo: `media-libs/alsa-lib`). If no sound device can be opened, the
game runs silently. Volumes are `SFX_VOLUME` and `MUSIC_VOLUME` in `src/tuning.rs`.

## Saves

Progress saves automatically when you finish a level: which levels you've cleared, your
best coin count on each, and whether sound is muted. The start screen shows your record
for each level and opens on the first one you haven't cleared. The save file is:

- Linux: `~/.local/share/platformer/save.json` (or `$XDG_DATA_HOME/platformer/`)
- Windows: `%APPDATA%\platformer\save.json`
- macOS: `~/Library/Application Support/platformer/save.json`

Delete it to start over. Records are kept by level name, so renaming a level in LDtk
starts that level's record fresh.

## Tuning

Every movement constant lives in `src/tuning.rs`, with a comment on each one.
Physics runs at a fixed 60 Hz, so the "frames" in that file are physics ticks.
The same file has the knobs for the visual effects (squash & stretch, particles, screen
shake, hitstop, death fade) and the color palette.

## Look

Every 10 levels share a scene with its own sky, background and tile colors: levels 1–10
are dusk ruins (moon, stars, mossy stone), 11–20 a beach (sun, clouds, sea, palm trees,
sand), 21–30 lava caves (stalactites, a glowing lava sea, embers, volcanic rock), and
31–40 a sky city (floating marble islands above a sea of clouds at sunset, with nothing
below: falling means falling into the sky). Each scene has its own music. Scenes are defined in `src/theme.rs`; levels after the last scene cycle back to
the first.

Everything is drawn in code from rectangles and a few circles; there are no image files.
The game renders at 320×180 and is scaled up by whole numbers with sharp pixels, so the
window shows black bars when its size isn't an exact multiple.
