# One galaxy, twice

In this folder with the repository's Python environment active:

```sh
uv pip install pygame-ce
cargo fetch --manifest-path ../../../Cargo.toml
python showcase.py
```

Drag in either panel to pull the stars toward a black hole in both. Press Esc to quit.
The first start takes longer: `carnelian.allow_imports()` builds a Python extension
offline with the PyO3 crates fetched during setup.

Both processes read [galaxy.crn](galaxy.crn). On the left, the repository's
[Python reader](../../../tests/python/as_python.py) removes `mutable` and `export`
and supplies class constructors. Python's `math` stands in for `std.math`. On the
right, the extension runs the compiled simulation. The window opens after comparing
the first pair of RGB buffers byte for byte.

Each step moves 24,000 stars by 1/60 simulated second and draws a picture. The
window requests a new step as soon as it shows the last one from that side. FPS
counts pictures displayed in the last second; step time excludes interprocess
transfer and display. The slower side advances less simulated time and samples
the drag less often. This is not a comparison with vectorized Python libraries.
