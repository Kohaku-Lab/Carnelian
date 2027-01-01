# Journal

Keeps a journal in a file, one line for each entry, and tells what is in it. All of it is Carnelian, in three files, and
uses nothing but the standard library of Rust.

- `days.crn` has `Day`. It can be put in order by `__lt__`, and `__hash__` makes it a key: `list_of[day]`.
- `book.crn` writes the entries with `with open(path, "w") as file:` and reads them line by line, so that a journal of
  any length needs little room. Every line that cannot be understood is an error with its number.
- `main.crn` writes a journal, reads it again, and counts the words with a `#` before them.

```sh
carnelian run examples/programs/journal/main.crn
```
