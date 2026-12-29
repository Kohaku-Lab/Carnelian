# Falling Sand

A small Noita-style cellular automaton, written in Carnelian and used from Python as a native extension.

- `src/sand.crn` has the materials, the world and its rules. It uses `std.random.Rng` for deterministic simulation, `std.seq.frequencies` for material counts, and `std.time.Instant` for native benchmarks. `export BoundsError, Cell, World to python` exports the enum `Cell`, the class `World` and the error `BoundsError`; Carnelian writes the Rust and the PyO3 binding during the Cargo build.
- `src/rules.crn` has the tests of the rules, which `cargo test` runs.
- `src/falling_sand/` is the Python package, with the type declarations that `carnelian stubs` writes.
- `demo.py` shows it in a terminal that knows 24-bit colors.

## Build and run

In this folder, inside of a virtual environment that has `carnelian` and `maturin`:

```console
carnelian check src/sand.crn
cargo test
maturin develop --release
python demo.py
python demo.py --headless
python demo.py --bench
```

After a change of what Python sees, write the declarations again:

```console
carnelian stubs src/sand.crn -o src/falling_sand/_rs.pyi
```

## The rules

| Material | In each tick |
|---|---|
| Sand | falls, piles up diagonally, and sinks through water and steam |
| Water | turns the fire beside it into steam, falls, and runs sideways up to four cells |
| Fire | burns out by chance and leaves a puff of steam, or spreads to the wood beside it |
| Acid | eats the stone, wood and sand beside it, is used up by chance, and flows like water |
| Steam | rises, and fades by chance |
| Stone, wood | stay where they are |

What a tick has changed is left alone until the next one, so nothing moves twice. Chance comes from the seeded
`std.random.Rng`, so the same scene always ends in the same way. `World.benchmark()` uses `std.time.Instant` inside
Carnelian and returns elapsed seconds to Python.

## From Python

```python
from falling_sand import BoundsError, Cell, World

world = World(72, 36)
world.paint(36, 8, 6, Cell.Sand)
world.step(10)
```

A radius of 0 paints one cell. A brush that does not fit into the world is a `BoundsError` and paints nothing.
`Cell` works in the `match` of Python, as `demo.py` shows. `render_rgba()` gives packed RGBA bytes for a canvas or an
image, `render_ansi()` a frame for the terminal, and `counts()` the number of cells of each material.

The generated `src/falling_sand/_rs.pyi` mirrors the names exported with `export ... to python`. Regenerate it after changing
those declarations with `carnelian stubs src/sand.crn -o src/falling_sand/_rs.pyi`.
