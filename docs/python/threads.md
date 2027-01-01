# Other threads

On Python builds with a global interpreter lock (GIL), a long-running function taking plain values can release
the lock while it runs. Loops, comprehensions, sorts, file access and calls into crates count as long-running.
Methods keep the lock. You can also ask a function to keep it:

```python
export Index to python
export total to python(release_gil=False)


class Index:
    words: list[str]

    def count(self, word: str) -> int:
        return self.words.count(word)


def total(numbers: list[int]) -> int:
    return sum(numbers)
```

Python threads can share exported objects. A worker can read or assign `tea.tags`, and the calling
thread sees the new value when the worker finishes.

A function can release the GIL while working with lists, dicts and sets of plain values.
It keeps the lock where it, or a function that it calls:

- uses an object, a function as a value, or a method
- has lines of `rust:`
- reads a constant with a list, a dict or a set in it, or one that is made with one
- may raise an error of the program; `ParseError` and `IoError` are fine
- calls a Carnelian function from another file

`release_gil=True` on such a function is a compile error that names the line.

---

[For Python: all pages](README.md)
