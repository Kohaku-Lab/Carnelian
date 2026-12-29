# Same File, 30× Faster

[`fractal.crn`](fractal.crn) draws the Mandelbrot set and a Julia set in the terminal, in 24-bit color with two
pixels in each character. It is a Carnelian program, and as it stands it is a Python program too: plain Python
3.10 or later runs the very same file, with nothing installed and nothing translated.

From the main folder of the repository:

```sh
# Python reads the file and calls its `main`.
python3 -c "import runpy; runpy.run_path('examples/showcases/dual_fractal/fractal.crn')['main']()"

# Carnelian compiles it and runs it.
cargo run -- run examples/showcases/dual_fractal/fractal.crn
```

## The benchmark

```sh
python3 examples/showcases/dual_fractal/bench.py
```

It needs cargo and rustc. It compiles the file, runs the native program and Python three times each (`--times` for
more), stops unless both print the same bytes, and shows the fastest run of each:

```text
Both printed the same 200,038 bytes. The fastest of 5:

┌───────────────────┬───────────┐
│ Python 3.14.4     │   1.891 s │
│ Carnelian, native │   0.067 s │
└───────────────────┴───────────┘

The same file, 28× faster.
Built once: 0.06 s for the Rust, 0.26 s for rustc -O.
```

On the same machine it was 41× against Python 3.10 and 27× against Python 3.12.

- **What is timed:** a whole process, from its start to its end. Both sides pay for starting, for the pictures and
  for the checksums. Nearly all of the time goes into two sets of 720 × 480 pixels, with up to 100 steps for each.
- **What is not:** building, which has a line of its own. The compiler of this repository is built before that.
- **`carnelian run` is slower than this.** It builds without optimization, to start sooner. The benchmark
  gives the Rust of `carnelian build` to `rustc -O`.

## A native standard-library runner

`runner.crn` is a separate Carnelian command-line program. This keeps `fractal.crn` free of `std.*` imports so that the
same source remains runnable by plain Python. The runner imports its views from `.fractal` and uses `std.cli`, `std.env`,
`std.time`, `std.json` and `std.math` for argument parsing, timing and reports.

```sh
# See all options.
carnelian run examples/showcases/dual_fractal/runner.crn --help

# Benchmark a small Julia view and emit JSON.
carnelian run examples/showcases/dual_fractal/runner.crn \
  --mode julia --width 320 --height 240 --limit 80 --times 3 --json

# Render the first selected view as a portable PPM image.
carnelian run examples/showcases/dual_fractal/runner.crn --mode mandelbrot --ppm mandelbrot.ppm
```

The runner's checksums use the same `checksum` function as the dual-run file. `--mode both` is the default, and the
structured output includes the dimensions, limit, fastest elapsed time and checksums.

## Why Python can run it

The file uses only what both languages have. One thing is there for Python alone: `View` has an `__init__`. Carnelian
makes an object from the fields of a class without one, and Python does not.

Whole numbers are the same on both sides as long as they fit into 64 bits, and a larger one would stop
the native program. `checksum` stays below that: it takes the remainder after each step.

The benchmark ends with the Rust of the innermost loop, which looks as somebody would write it by hand.

## Standard-library opportunities

This showcase also points to useful next additions. A Python-compatible `std.*` shim would make dual-run files able to
use the standard library directly. `std.process` could provide subprocesses and exit statuses, allowing a benchmark like
`bench.py` to be written in Carnelian. `std.bench` could standardize repeated timings and summary statistics. A
`std.hash` module with SHA-256 and CRC32 would cover common file and image checksums, while `std.complex` would express
fractal arithmetic directly. Finally, `std.term` could centralize ANSI color and terminal-size handling.
