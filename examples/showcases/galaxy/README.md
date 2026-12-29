# One galaxy, twice

24,000 stars go around in two windows side by side. On the left Python runs [`galaxy.crn`](galaxy.crn), on the right
the same file is compiled. Drag a black hole through them, and see who keeps up.

## Run it

In the main folder of the repository:

```sh
uv venv
uv pip install -e ".[dev]" pygame-ce pillow
.venv/bin/python examples/showcases/galaxy/showcase.py
```

The first start takes longer, because the file is compiled.

| | |
|---|---|
| drag | moves a black hole, at the same place in both |
| `S` | shows the lines that both sides run |
| `R` | begins again |
| `Esc` | ends |

## What is compared

- Each side has a process of its own, which moves the stars, draws them, and gives a picture as `bytes`. Neither waits for
  the other. Python and pygame show the pictures.
- Both make steps of 1/60 of a second, and at most 60 of them in a second. Who needs longer for a step falls behind: that is
  why the left galaxy turns more slowly. Above each are the pictures that were shown in the last second, the time of the last
  step, and the seconds that were simulated.
- Python runs the file by way of `tests/python/as_python.py`, which leaves out the few words that Python does not have, such as
  `mutable` and `export`. Its `math` stands in for `std.math`. NumPy would be faster than the loops here, and would be another
  program.
- The pull toward the middle grows with the distance, so that all stars need about the same time for a turn. Real galaxies
  are not like that, and their arms are no fixed groups of stars.

How fast each side is depends on the machine. To measure it on yours:

```sh
SDL_VIDEODRIVER=dummy .venv/bin/python examples/showcases/galaxy/check_galaxy.py
```

This also checks that both ways make the same pictures, byte for byte, that the arms last, and that the black hole is below
the pointer. `showcase.py --record galaxy.gif` makes the clip.
