# Giving one item at a time

A [playlist](../../examples/language/iterators/iterators.crn) can give the first song without
reading the rest. Write `-> yield str` for the type of **one** item:

```python
def songs(lines: list[str]) -> yield str:
    for line in lines:
        title = line.strip()
        if title and not title.startswith("#"):
            yield title
```

`queue = songs(lines)` evaluates the arguments and defaults now. The first `next(queue)` starts
the body. Each `yield` gives one item and pauses. The next request resumes just after that line.
A bare `return` or the end of the function finishes the iterator. `yield None` gives an item.

- `next(queue, default)` evaluates `default` before asking, but returns it only at the end.
  Without a default, asking past the end stops the program. Use `for` if `None` is also an item.
- `other = queue` shares the same position. `list(other)` collects the remaining songs. To start
  over, call `songs` again. You cannot `clone` an iterator.
- `title in queue` searches from the current position and stops at the first match. It consumes
  that song too. `title not in queue` consumes the same songs and reverses the answer.
- `break` leaves the remaining items for another request if a name still holds the iterator.
  `queue.close()` ends it under every name. `with queue as it:` closes it when the block ends, even
  on `return` or error. Closing before the first request never enters the body.
- Closing a paused iterator runs its `finally` and `with` cleanups, not the rest of its ordinary
  lines. Do not yield in a cleanup. Calling `next` on a running iterator stops the program.

For example, this function can fail while reading, not when you call it:

```python
def lines(path: str) -> yield str raise IoError:
    with (open(path) or raise) as file:
        for line in file or raise:
            yield line
```

Handle the error where you ask: `for line in lines(path) or raise:`, `next(g, None) or raise`,
`list(g) or raise` or `g.close() or raise`. You can also use `or stop` or `fallback`, or surround the
request with `try`. An error that leaves the producer ends it and is delivered only once. Releasing the
last handle during a walk or `next` can also raise a cleanup error there. If the last handle
simply goes out of scope or is replaced, a cleanup error goes to standard error instead.

The factory type is `(str) -> yield str raise IoError`. A function returning an existing iterator
writes `-> (Iterator[str] raise IoError)`. Without parentheses, `-> Iterator[str] raise IoError`
means the **call** can fail, but reading cannot. `-> yield own T` hands over each item itself,
giving an `Iterator[own T]`. A producer takes no `view` arguments, yields no views and cannot
`await`. To return the items to Python, collect them in a list.

From Rust, `for line in lines(path)` gives a `Result<String, std::io::Error>` each time;
`songs` gives plain `String` items. To handle a cleanup error after an early exit, iterate over
`&mut g` and call `g.close()?`. A Rust drop can only report that error to standard error.

---

[The language: all pages](README.md)
