# Waiting, and work side by side

## Waiting for a result

Call an `async def` with `await`, inside another `async def`. This applies to methods too,
including those in `implement`. Write `await fetch(url) or raise` to wait and then pass on the
error. `try` and `or stop` also handle errors after the wait. A loop that uses `await` waits for
one call to finish before it starts the next. Use `together` for independent calls.

`async def main()` starts one Tokio runtime on the current thread. `carnelian run` adds Tokio
and reports an error that escapes `main` with a nonzero exit code. In a Cargo project, run
`cargo add tokio --features rt,time,net`. The Rust entry point still calls `shop::main()`.
To reuse its work, move it to another `async def` and await that function instead of `main`.

An `async def` can also stand inside a function. A direct `await` borrows the names it reads
from outside until it returns. You can call it again. Passing its call to `tokio.spawn` instead
moves those names and the function itself into the task, so you cannot use them afterwards.
See [Async calls in Rust](../rust/async.md) for the difference between starting and waiting.

An async function cannot call itself, even indirectly. It cannot be stored as a callback,
be decorated or be exported to Python.

## Independent calls

A `together:` block starts one call per line. Give the results new names and use them after the
block. Calls may also stand alone, or give a tuple to several new names.

```python
def subtotal(xs: list[int]) -> int:
    return sum(xs)


def compare(left: list[int], right: list[int]) -> int:
    together:
        a = subtotal(left)
        b = subtotal(right)
    return a - b
```

The caller prepares the calls in order, including their receivers, arguments and defaults.
If preparation fails, none starts. Otherwise each line runs on a separate thread; the last
runs on the caller's thread. All finish before the first error in source order is reported.
Changes already made are not undone.

Workers can borrow plain data for the duration of the block. For example, `subtotal` reads the numbers
without copying the list or passing a thread-local handle to the worker. Both calls may read the same list.
A line cannot change or take what another uses, even through a different name. A function that changes
an input still needs `mutable`. If that function raises an error, `except` and the code after it see the
changes already made. The items of a list must also be safe to send to another thread.

`carnelian explain` shows which calls borrow data and which move it into a worker.

For network or file waits, put `await` on **every** call instead. All waits share one task.
If one fails, the others are cancelled. Entered `with` blocks and `finally` clauses finish
from the inside out before an outer `except` gets the error. Do not block the task to wait
for another line. This example reads two files. In a Cargo project, enable Tokio's `fs` feature.

```python
from rust.tokio.fs import read_to_string


async def read_pair(left: str, right: str) -> tuple[str, str] raise IoError:
    together:
        a = await read_to_string(left) or raise
        b = await read_to_string(right) or raise
    return a, b
```

Use `[size(path) together for path in paths]` for a list, or
`[await fetch(url) together for url in urls]` for independent waits. The source and filters
run first, in order. Each accepted item gets a job, with arguments evaluated when the job
starts. After an error no new job starts. Results follow input order, not completion order.
Synchronous comprehensions use at most the available parallelism. **Items must not wait for
one another**: use a block when threads need to coordinate.

If several jobs fail, the caller sees the first failure in the order the calls were written,
or in input order for a comprehension. The caller waits for every job that started. An `except`
around the group sees the error's class, fields and cause, just as it would for an ordinary call.

A synchronous job can raise a built-in error such as `ValueError("bad input")`. A function
that declares just `raise` can also raise a class of its own with numbers, text or a fresh list
of values. A helper can pass these errors on with `or raise`, including across files. For example,
`raise ValueError("invalid line") from error` keeps the original error as the cause, even when
that error has a cause of its own.

A job may call a method that raises an error. When different classes can supply that method,
the errors of every possible implementation need to be safe to send. An error class that
crosses a file boundary must be public. For several error families, write just `raise` in the
job's declaration instead of listing them separately.

Use independent data in the error, just as in a successful result. If the compiler
cannot tell what a cause holds, catch it in the job and raise a new error with the details
the caller needs, without attaching the original error.

A job can return a list it makes, without writing `own`. For example, if `todos(path)` returns a
new `list[str]`, `[todos(path) together for path in paths]` gives one list per path. The same
rule applies to a call in a `together:` block and to `spawn(lambda: todos(path))` followed by
`join()` for a function that cannot raise.

The job must be able to hand over the whole result. Nobody outside the job can keep a reference
to it. A new name does not make a new object: after `rows = items`, use `rows` rather than
`items`. You can fill a record's lists and dictionaries before adding the record to `rows`.
To add one record per iteration, make it inside the loop. The receiving thread gives the parts
their local handles without copying the data.

A job can build a grid with `rows = [[0] * width for i in range(height)]`, update its cells,
and return `rows`. Repeating `0` shares no objects. Repeating a row with `[[0] * width] * height`
would put the same list in every position. The same distinction applies to dictionary values:
`groups[key] = []` makes a fresh list that the job can fill with `groups[key].append(i)`.

If two parts refer to the same object, as in `[task, task]`, make two separate objects in the
job or call the function in a loop instead. Use a loop also when the compiler cannot establish
where every part of the result came from.

---

[The language: all pages](README.md)
