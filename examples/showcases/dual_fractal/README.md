# One file, two ways to draw a fractal

Run these commands in this folder. Both call `main` in [fractal.crn](fractal.crn) and
print the Mandelbrot and Julia sets in a truecolor terminal, followed by checksums
of two larger views. Python needs no packages: `View` has an explicit `__init__` and
the file uses only syntax and built-ins that the two languages share.

```sh
python -X utf8 -c "import runpy; runpy.run_path('fractal.crn')['main']()"
carnelian run fractal.crn
python bench.py
```

`bench.py` uses the installed Carnelian compiler and `rustc -O` to build a native
program in a temporary directory. It compares the output of every run (after
normalizing Windows line endings) and reports the fastest of three for each.
The times include process startup, rendering, checksums and output to a pipe,
not compilation or display. `carnelian run` builds without optimization.
