# Compile a Python calculation

Use `@carnelian.compile` when the loop is **inside** a function you call repeatedly. Keep a
one-line calculation in Python. Even a fast native function has to check its arguments, convert
them and convert the result. Passing a whole list of integers in and out, counting words or
repeatedly reversing slices may not pay for that work.

Install [Rust and Cargo](https://rustup.rs/) and save this in a Python file:

```py
import carnelian

@carnelian.compile
def squares(limit: int) -> int:
    total = 0
    for i in range(limit):
        total += i * i
    return total

assert squares(10) == 285
print(squares.compile_info())
```

The first successful call with a new set of argument types runs in Python. It starts a background
build. Keep calling the function normally: calls use Python while it builds. A subsequent call
or `compile_info()` checks for a completed build and loads it. Look at `native_calls`, not just
`signatures`, to see whether the compiled version ran. `python_calls` includes calls made while
building. A native call returns or raises; it never runs again in Python.

## What stays in Python

Use a synchronous top-level function. It can read unchanging constants and call plain helpers
in the same file. It can update its own temporary lists, not its arguments. Recursion, closures,
unsupported operations and calls with mismatched annotations stay in Python. If a notebook cell
has no readable source file, move the function to a `.py` file and import it. A normal script,
an imported module and a spawned Python process can each use the decorator.

Integers have no fixed width. Numbers and text have the same values and types as in Python, but
the function may return another equal object: `is` can differ. This also applies to tuples made
only of immutable values. Lists, dictionaries and tuples containing mutable objects must retain
their identity and sharing; calls where this cannot be proved stay in Python.

If Cargo is missing, put it on `PATH` and restart Python. The first build may need the network
to download crates. If a build fails, the function still works in Python. Check `compile_info()`
for the reason. A warning points to the original file and line and is not repeated on every call.

## Cost and reuse

A short program does not have to wait for the compiler at exit. A build already handed off can
finish after the program exits. A new process checks the source, types, compiler, runtime and
platform before reusing a complete extension. Changing the source or Python ABI can cause a
new build.

The shared cache is `carnelian-run` in the system temporary directory (`%TEMP%` on Windows,
usually `/tmp` on Linux). To clear it, close the programs that use Carnelian, let any builds
finish, then remove that directory. This also clears cached `.crn` builds, not Cargo's registry.

On one Windows x64 machine with Rust installed and both caches empty, `squares(100)` returned in
about 2 ms. Downloading dependencies and building took 17 s in the background. The shared build
directory used about 100 MiB and the Cargo registry another 40 MiB. In a ten-function test,
the second and tenth functions each added about 0.30 MiB. Across nine starts with a cached
extension, the first native result arrived a median of 13 ms after the first Python call began.
The costs depend on the machine, toolchain and network.

## Twelve examples

These are ratios of median Python time to median decorated time on Windows x64, CPython 3.13.18.
They include checks and conversions for each call, **not** compilation. The first column uses
16 alternating pairs; the second uses 20 rounds with the order rotated. Python means the call
did not enter native code. These are examples, not a guarantee for your own function.

| Calculation | 16 pairs | 20 rounds |
|---|---:|---:|
| Count primes | 23.24× | 23.46× |
| Edit distance | 4.90× | 4.87× |
| Count words | Python | Python |
| Mandelbrot set | 33.03× | 33.72× |
| One step of a two-dimensional n-body simulation | 6.43× | 6.25× |
| 0/1 knapsack | 5.26× | 5.19× |
| Matrix multiplication | 7.11× | 6.78× |
| Fannkuch | Python | Python |
| N queens | Python | Python |
| Merge sort | Python | Python |
| Floyd–Warshall | 7.49× | 7.23× |
| Split ASCII text into tokens | 4.54× | 4.53× |
