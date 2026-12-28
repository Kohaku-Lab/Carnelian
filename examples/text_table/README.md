# Text table

Reads text with commas and writes it as a Markdown table with straight columns. Numbers stand at the right.

- `[header] + rows` makes a list of its own, so the widths of the header and of the rows are found together.
- `for cell, width in zip(...)` goes through two lists at once, also inside a list comprehension.
- `_line` and the other names with `_` stay inside the module; Rust sees `table` and `cells`.
