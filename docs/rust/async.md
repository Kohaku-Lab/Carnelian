# Async calls

Use `await` for an `async fn`, a function returning `impl Future<Output = T>`, or a concrete
future such as the one returned by `tokio::time::sleep`. The value of `await` is the result of
the call. If that result is a `Result`, handle the error as usual.

If a Rust value implements `Future`, you can also wait on its name. For example,
`print(await job or stop)` waits for a Tokio `JoinHandle` and prints the task's return value.
A cancelled or panicked task raises `JoinError` at the wait. Waiting consumes the handle:
wait once and keep the result if you need it again. This does not make a call to a Carnelian
`async def` a value you can store for later.

For a Rust parameter that expects a future, pass the async call directly. For example, with
`from rust.tokio import spawn`, `first = spawn(slow("tea", 60))` starts a task and returns
its handle. You can start `second = spawn(slow("milk", 20))` before `await first or stop`.
The arguments are evaluated before handing the work to Tokio. A task must handle its own
errors so that the wait has only `JoinError` to report. Do not put a `finally` that must run
on cancellation around a wait in a spawned function: Tokio can drop the work when aborted.

A worker can take a local list of plain data, or a record whose fields are plain data. A direct
call such as `spawn(count(words))` can use `async def count(words: list[str]) -> int:`. A worker
that changes a list still needs `mutable`. If another name or container holds the list, give the
worker a separate list with `words.copy()` instead. Items must also be safe to send: `list[own Player]`
keeps the data in the list instead of sharing the players with the calling thread.

```python
from rust.std.thread import spawn


def record(mutable xs: list[int]) -> int:
    xs.append(7)
    return len(xs)


def main():
    xs = [2, 3]
    job = spawn(lambda: record(xs))
    n = job.join() or stop
    print(n, xs)  # 3 [2, 3, 7]
```

The worker takes `xs` when it starts. The successful join brings the list back with the result,
without copying its contents or locking it. With Tokio, use `n = await job or stop`. Keep the start
and wait in the same block and assign the result directly. You cannot use `xs` while a worker
can change it. A cancelled or panicking worker cannot return it. A function that takes an explicit `own`
argument keeps it; the caller does not get it back.

If everyone only reads the data, the caller and several tasks can use it at once. For example,
`job = spawn(lambda: len(words))` can run alongside `print(words)`. This also works with a
record's read-only methods. Wait for **all** readers before changing the data. A list stored
inside a record or a record with opaque crate fields cannot use this path. `carnelian explain`
names the readers and the `Arc` allocation they share. Only the handles are copied.

If the work can raise, handle the error in the worker with `try` or `fallback`, or use a
[`together` block](../language/async.md#independent-calls).

A `futures_util` stream mapper can return an async call directly if the stream goes to
`buffered(n)`. This starts at most `n` jobs at once and yields results in input order. Use a
positive limit. A typed list such as `rows: list[Row] = await jobs.buffered(2).try_collect() or stop`
collects a stream of fallible calls. The first error in that order stops the collection.

The [inventory client](../../tests/projects/fetched/src/fetched.crn) sets request headers,
awaits `send()`, checks the HTTP status, then reads
`await checked.json[Stock]() or raise`. It uses `reqwest` with `json`, `serde` with `derive`
and `tokio` with `rt,time,net`. The loop waits for each shop before contacting the next one.
For a mapping of names to strings, use `data = await reply.json[dict[str, str]]() or stop`.
Use `reply.json[list[User]]()` with `@derive(Deserialize)` on `User`. Serde maps `dict` to a map
and `set` to a sequence, preserving insertion order. A repeated key updates its value in place.
Single files enable the `serde` feature of `carnelian-std` when needed. In a Cargo project, add
`"serde"` to that dependency's `features` list when reading or writing dictionaries or sets.

For an unknown shape, import `Value` from `rust.serde_json` and use
`data = await reply.json[Value]() or stop`.
To use `std.json` instead, read `body = await reply.text() or stop`, then `parse_json(body) or stop`.

Import `StatusCode` directly from `rust.reqwest`. `reply.status().as_u16()` gives the numeric code.
Compare it by name with `reply.status() == StatusCode.NOT_FOUND`. A public associated constant
such as `Duration.ZERO` or `Ipv4Addr.LOCALHOST` is a value you can pass to a function. In a
`match`, use a guard: `case value if value == StatusCode.NOT_FOUND:`.

`StatusCode.from_u16(404) or stop` converts a number back to a status. The error for an
invalid code belongs to `http` and `reqwest` does not re-export it. Handle it at the call
with `or stop`.

Both `rust.tokio.fs.write` and `rust.std.fs.write` take `AsRef<[u8]>` for the contents. Pass
`str` to write UTF-8 or `bytes` to write the bytes unchanged. A Rust parameter declared `&[u8]`
still requires `bytes`.

---

[For Rust: all pages](README.md)
