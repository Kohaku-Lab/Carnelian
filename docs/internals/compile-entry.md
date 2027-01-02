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
before publishing a target. Once selected, a target returns or raises without a retry.

`compile_info()` reports counts, reasons and per-signature state without showing argument values.
A rejected signature stays in Python. Warnings identify the source location and a suggested
change, once per distinct reason at that location for this wrapper.

## Background work and reuse

`carnelian.compiling.select` observes a signature. Only a frozen request with source text,
reachable names and concrete types goes to the worker. It builds an extension and returns its
path, entry name and checks. The caller verifies the original bindings before loading and again
before publishing the callable. Python arguments and live functions never become build inputs.
The synchronous `carnelian.compiling.native.submit` entry exercises the same translation in tests.

Concurrent requests for one key share a build. Its generated export name includes a digest of
the source and dependencies, signature, numeric semantics, translator version, Python ABI and
target. The extension cache stamps the generated Rust, manifest and runtime. A daemon thread
checks that stamp without starting a child. On a miss it sends just the translated module to a
separate process that checks again under the project lock and publishes the library atomically.
That process can finish even if the Python application exits. A new process still observes the
first call and checks its own bindings, even on a disk cache hit.

## Before and after the native boundary

The builder reads the verified AST, not argument values. It follows same-file calls and emits
one isolated Carnelian module. The module uses unbounded integers and binary64 floats and has
no imports, inline Rust or project discovery. The public interface of an ordinary `.crn` file is
not involved. `Dispatch` checks exact scalar positional calls in the binding. Keywords, containers,
text and any additional preconditions go through the general entry instead.

`native/bounds.py` relates loop indices to parameter lengths, row widths and integer bounds.
A proof that depends on a parameter installs a condition checked on **every** call. An irregular
matrix or a count outside the proven range can therefore select Python even on a ready route.
Numbers and text have the same values and types as in Python, including the bit patterns of
floats. A result may be another equal object, so `is` can differ. This also applies to tuples
made entirely of immutable values. `native/identity.py` protects lists, dictionaries and tuples
that contain mutable objects, including nested ones. Unproved aliases, recursion, writes to
inputs and non-ASCII text classification stay in Python. Native list updates are restricted to
fresh local storage.

An operation that may fail uses a checked function returning a value or a site number in a
private `CallFault` exception. Both operands have already been evaluated when the operation
checks them. The Python boundary translates only that module's own fault, using the original
file and line and, for a missing key, the original argument object. Index bounds are checked
before conversion to a machine integer. Integer true division tests the overflow threshold
before the runtime's single rounding. No exception handler calls the original function again.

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
