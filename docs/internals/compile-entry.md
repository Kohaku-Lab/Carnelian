# Calling an existing Python function

`carnelian.compiling.select` is an internal entry point. Its builder gets a `Request` containing
only the source, names of the definitions involved and concrete types. It returns a future for a
callable. No public decorator or native builder is installed by this entry point.

The wrapper keeps `__wrapped__` and follows the original signature. It checks the code, defaults,
helpers, constants and builtins before dispatch. It reads type spellings from the source without
evaluating annotations. A mismatched hint, unsupported value, changed binding or unproved source
leaves execution to Python. It does not consume iterators to discover their item types.

A new signature runs in Python first. Exceptions propagate without submitting a build. While
observing the first call or waiting for a build, other calls use Python. A successful observation
is not proof that every branch has the observed result type: the builder must establish that
before publishing a target. Once selected, a target returns or raises without a retry.

`compile_info()` reports counts, reasons and per-signature state without showing argument values.
A rejected signature stays in Python. Warnings identify the source location and a suggested
change, once per distinct reason at that location for this wrapper.

## Measuring just the entry

Run `python tests/speed/compile_entry.py` with the installed package. Both paths invoke the same
Python callable, directly or through the ready route. The script checks the route counts. It
reports median nanoseconds per call and the median paired difference with its median absolute
deviation (MAD), for 24 alternating pairs of 50,000 calls after warmup.

On Windows x64 with CPython 3.13.18, the empty function cost 39.4 ns directly and 1,432.0 ns
through the Python entry (extra 1,391.9 ns, MAD 15.3 ns). `short(21)` returns `21 + 1`; it cost
44.7 ns directly and 1,987.2 ns through the entry (extra 1,940.1 ns, MAD 23.5 ns). These
measurements exclude compilation, native computation and PyO3 argument or result conversion.
