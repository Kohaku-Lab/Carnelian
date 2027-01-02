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
building.

## When native work stops

Carnelian discards the entire calculation and runs the original function from the beginning
with the original arguments. An error therefore costs the native work already done **plus one
Python call**. Python supplies the exception, traceback and missing key. An explicit `raise`
stops native work before constructing the exception. A replay can also return a value: for
example, `sum` of an empty list of floats returns the integer `0`. A keyboard interrupt may
be delayed while native code runs; it does not request a replay.

If a signature needs more than three replays **and** more than a quarter of its native attempts
need replay, it stays in Python. Four in 16 keep the native version; four in 15 disable it.
Calls that fail a guard before dispatch do not count. `compile_info()` reports the reason.

## What stays in Python

Use a synchronous top-level function. It can read literal constants, use `math`, call plain
helpers in the same file and update its own temporary containers. These cases stay in Python:

- The function or a helper changes an argument, prints, reads a file or has another external
  effect. Repeating such work could affect the caller twice.
- The function uses `try`, calls itself directly or indirectly, or relies on set order. For
  example, `list(s)` and `s.pop()` depend on order. `len(s)`, `x in s`, `sorted(s)`, `s | t`
  and `s & t` do not require the original set order.
- A call disagrees with an annotation, or the compiler cannot determine the types. Annotations
  are optional when the inputs are enough. For an empty list, specify the item type, for
  example `values: list[int]`.
- A constant was replaced, or the contents of a module list or dictionary changed.

If a notebook cell has no readable source file, move the function to a `.py` file and import
it. A normal script, an imported module and a spawned Python process can each use the decorator.

Integers have no fixed width. Numbers, text and tuples of immutable values keep their values
and types, but `is` can differ. A NaN remains a NaN; its exact bits are not guaranteed. Python
can treat two references to the same NaN as a match in a list, even though `nan == nan` is
false. With NaNs, list membership (`in`), `count`, `index` and list equality (`==`) can
therefore give different results. Keep the calculation in Python if that matters.

A function of `math`, such as `hypot`, can differ from Python in the last digit of a float. Python
itself does not promise that digit, and it varies between systems.

Lists, dictionaries and tuples containing mutable objects must retain their identity and
sharing. Calls where this cannot be proved stay in Python.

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
| Count primes | 23.39× | 23.29× |
| Edit distance | 13.90× | 13.55× |
| Count words | 1.84× | 1.87× |
| Mandelbrot set | 33.83× | 34.29× |
| One step of a two-dimensional n-body simulation | 6.53× | 6.60× |
| 0/1 knapsack | 13.86× | 13.70× |
| Matrix multiplication | 7.13× | 7.05× |
| Fannkuch | 1.79× | 1.82× |
| N queens | Python | Python |
| Merge sort | Python | Python |
| Floyd–Warshall | 7.26× | 7.32× |
| Split ASCII text into tokens | 4.37× | 4.40× |
