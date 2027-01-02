# Calling an existing Python function

[`@carnelian.compile`](../python/compile.md) uses `carnelian.compiling.select` to specialize
an existing top-level Python function.

The wrapper keeps `__wrapped__` and follows the original signature. It checks the code, defaults,
helpers, constants and builtins before dispatch. It reads type spellings from the source without
evaluating annotations. A mismatched hint, unsupported value, changed binding or unproved source
leaves execution to Python. It does not consume iterators to discover their item types.

A new signature runs in Python first. Exceptions propagate without submitting a build. While
observing the first call or waiting for a build, other calls use Python. A successful observation
is not proof that every branch has the observed result type: the builder must establish that
before publishing a target. A native stop discards private work and requests a replay.

`compile_info()` reports counts, reasons and per-signature state without showing argument values.
A rejected signature stays in Python. Warnings identify the source location and a suggested
change, once per distinct reason at that location for this wrapper.

## Background work and reuse

`carnelian.compiling.select` observes a signature. Only a frozen request with source text,
reachable names and concrete types goes to the worker. It builds an extension and returns its
path and entry name. The caller verifies the original bindings before loading and again
before publishing the callable. Python arguments and live functions never become build inputs.
The synchronous `carnelian.compiling.native.submit` entry exercises the same compiler in tests.

Concurrent requests for one key share a build. Its generated export name includes a digest of
the source and dependencies, signature, numeric semantics, compiler version, Python ABI and
target. The extension cache stamps the generated Rust, manifest and runtime. A daemon thread
checks that stamp without starting a child. On a miss it sends just the source module to a
separate process that checks again under the project lock and publishes the library atomically.
That process can finish even if the Python application exits. A new process still observes the
first call and checks its own bindings, even on a disk cache hit.

## Before and after the native boundary

The builder supplies a typed signature and copies the original function bodies into a closed
module, preserving source lines. Only this module uses the Python source rules. The checker
binds verified math names to the embedded library, uses unbounded integers and binary64 floats,
and checks conversions to fixed-width argument slots. No inline Rust or project discovery is
allowed. `Dispatch` handles exact scalar positional calls; other calls use the general entry.

`cargo/running/python/` checks the typed functions for recursion, effects and mutable storage
that could escape or change through aliases. It inspects conversions after type checking,
including those in helpers, constants and defaults. Only arithmetic and comparison operands
can silently promote an integer to a float. Explicit `float(x)` is a separate operation.
A two-argument `sum` requires matching item and start types. For floats, CPython 3.11 uses
the uncorrected sum; later versions use the compensated result.

`check/tests/operations.tsv` groups operations by
family and verdict. `same` records equal results, `stop` includes fallible operations, and
`different` means an operation can succeed with a different answer. Such operations require
rejection or a guard at the operation, even when Python would have raised an exception.
The `arguments` rows are executable call shapes. `test_calculations.py` varies each numeric
argument independently over `int` and `float`, including defaults, empty sequences and
missing dictionary keys.

A source `raise` stops before constructing the exception. The private extension boundary turns
a stop into a marker. Both dispatch paths retry with the original arguments outside the native
exception handler and entry lock. A replay counts under `python_calls` and `replays`, not
`native_calls`. A route is disabled if `replays > 3` and `4 * replays > native_calls + replays`.

## Measuring just the entry

Run `python tests/speed/compile_entry.py` with the installed package. Both paths invoke the same
Python callable, directly or through the ready route. The script checks the route counts. It
reports median nanoseconds per call and the median paired difference with its median absolute
deviation (MAD), for 24 alternating pairs of 50,000 calls after warmup.

On Windows x64 with CPython 3.13.18, the empty function cost 39.4 ns directly and 1,432.0 ns
through the Python entry (extra 1,391.9 ns, MAD 15.3 ns). `short(21)` returns `21 + 1`; it cost
44.7 ns directly and 1,987.2 ns through the entry (extra 1,940.1 ns, MAD 23.5 ns). These
measurements exclude compilation, native computation and PyO3 argument or result conversion.

With the synchronous native builder, the same paired protocol measures 39.3 ns for the direct
PyO3 call to `short(21)` and 202.9 ns with dispatch (extra 163.3 ns, MAD 2.4 ns). The empty
native call costs an extra 145.0 ns with dispatch. These numbers include argument and result
conversion in both paths. Such short functions are still cheaper to call directly in Python.
