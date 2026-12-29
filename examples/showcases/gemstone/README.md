# Spinning Carnelian gemstone

Run the animation from this directory in a truecolor terminal with at least
46 columns and 24 rows. Press Ctrl+C to stop, or use `--frames` to finish
after a set number of frames.

```sh
carnelian run main.crn
carnelian run main.crn -- --mode spin --size 60 --frames 96
carnelian run main.crn -- --help
```

For a single deterministic ANSI frame or a binary P6 portable pixmap, run
one of these commands. Both work with redirected output.

```sh
carnelian run main.crn -- --mode frame
carnelian run main.crn -- --mode ppm
carnelian run main.crn -- --mode ppm --size 800 --output closeup.ppm
```

- `--mode` overrides `GEMSTONE_MODE`. With neither set, the stone spins.
  In a POSIX shell, `GEMSTONE_MODE=frame carnelian run main.crn` still works.
- `--size` sets the square image's side in pixels. Terminal modes default to
  46 and need an even size. Each `▀` displays two pixels, so allow one column
  per pixel and half as many rows plus one for the prompt.
- `--output` selects the PPM file. The default is a 400×400 image written to
  `gemstone.ppm` in the current directory. Existing files are replaced.
- `--frames` limits spin playback to a positive number of frames. A finite
  run lets the screen guard restore the cursor on exit. If an interrupt
  leaves it hidden, run `printf '\033[?25h\033[0m'` in a POSIX shell.

## How it works

The renderer is entirely Carnelian. Overloaded `Vec3` and `Color` operators
describe rays and light. An exhaustive `match` walks a recursive `Sdf` tree
of intersecting, rotated cuts. A second ray bends through the stone to the
far facets, giving each face a different depth and glow.

`std.cli` parses options and generates help. `std.env` supplies arguments
and the fallback mode. `std.math` handles rotations, vector lengths and
display clipping. The animation caches 32 frames spanning the repeating
45° turn. `std.io` writes and flushes each complete frame, and `std.time`
measures the work and sleeps for the rest of a 28 ms interval. The PPM
encoder packs RGB samples with `list[u8]`, `bytes` and `write_bytes`.
