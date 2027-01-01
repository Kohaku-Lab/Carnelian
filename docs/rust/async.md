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

A task can take a list, dictionary or set of plain data. For `spawn(count(words))`, write
`async def count(words: own list[str]) -> int:`. A local async function or a `thread.spawn`
lambda that uses `words` takes it when you start the job. If another name still holds the list,
give the job a separate list with `words.copy()` first. For records, `list[own Player]` keeps
the data in the list instead of sharing the players with the calling thread.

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
