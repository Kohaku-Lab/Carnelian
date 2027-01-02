# Unicode Table Layout Formatter

Implement a table formatter that reads column specifications and tab-separated rows from `stdin`, wraps long text within each column's maximum width, aligns text, and prints an ASCII box-bordered table to `stdout`.

## Character Width Rule

Text width is measured in **Unicode characters (scalar values)**, not UTF-8 byte length and not terminal display columns. Every character—ASCII letters, accented letters (`é`), CJK characters (`台北`), and emoji (`🚀`)—counts as width `1`.

## Input Format

- Input is UTF-8 text separated by `\n`.
- Line 1 defines the columns, separated by TAB (`\t`). Each column specification has the exact format:
  `<title>:<align>:<max_width>`
  - `<title>`: non-empty string (not containing `:` or `\t`).
  - `<align>`: one of `left`, `right`, or `center`.
  - `<max_width>`: base-10 integer `>= 1`.
- Lines 2 through the end of input are data rows, each containing TAB-separated cell strings matching the number of columns. (If there are no lines after line 1, the table has zero data rows.)

## Error Handling

Validate in order; on the first error, print the error message and exit:

1. Input has no lines (empty stdin):
   `ERROR: empty input`
2. Inspect each column specification on line 1 from left to right (1-based column index `<c>`):
   - If splitting on `:` does not produce exactly 3 parts, or `<title>` is empty (after trimming spaces, `title.strip() == ""`):
     `ERROR: invalid header spec at column <c>`
   - If `<align>` is not `left`, `right`, or `center`:
     `ERROR: invalid alignment at column <c>`
   - If `<max_width>` is not a base-10 integer or `< 1`:
     `ERROR: invalid width at column <c>`
3. Inspect each data row (1-based line number `<L>`, starting at 2):
   - If splitting on `\t` does not produce `<expected>` columns:
     `ERROR line <L>: expected <expected> columns, got <actual>`

## Wrapping Rules

Wrap every cell (including each header `<title>`) to fit within its column's `<max_width>`:

1. Split the cell text on ASCII space `' '`, discarding empty segments (consecutive spaces and leading/trailing spaces are collapsed).
2. If no words remain, the wrapped cell is a single empty line `[""]`.
3. Otherwise, build lines greedily from left to right:
   - Maintain a `current` line (initially empty).
   - For each `word`:
     - If `len(word) > max_width`:
       - If `current` is non-empty, emit `current` and reset `current = ""`.
       - Split `word` into consecutive chunks of length `max_width` (the final chunk may be shorter than `max_width`).
       - For every chunk except the last, emit it immediately; set `current` to the last chunk.
     - Else if `current` is empty:
       - Set `current = word`.
     - Else if `len(current) + 1 + len(word) <= max_width`:
       - Append `' ' + word` to `current`.
     - Else:
       - Emit `current` and set `current = word`.
   - After all words, if `current` is non-empty, emit `current`.

## Column Widths and Alignment

1. After wrapping the header and all data rows, compute each column's actual rendered width `w`:
   `w = max(1, max(len(line) for all wrapped lines in header and data rows of that column))`
   (Note that `w` never exceeds `max_width`.)
2. For a row whose cells have different wrapped line counts, let `row_height = max(len(cell_lines) for cell_lines in row)`. Pad shorter cells at the bottom with empty strings `""`.
3. Pad each line `text` to column width `w` with `pad = w - len(text)` ASCII spaces:
   - `left`: `text + ' ' * pad`
   - `right`: `' ' * pad + text`
   - `center`: `left_pad = pad // 2`, `right_pad = pad - left_pad`, `' ' * left_pad + text + ' ' * right_pad`
   - Header cells use the same alignment as their column.

## Output Format

- Horizontal border with character `ch` (`'-'` or `'='`):
  `+` followed by `(ch * (w + 2)) + "+"` for each column.
- Content row line:
  `|` followed by `' ' + aligned_cell + ' |'` for each column.
- Print:
  1. Top border (`'-'`)
  2. Header wrapped lines
  3. Header separator (`'='`)
  4. For each data row: its wrapped lines, followed by a row border (`'-'`). (If there are zero data rows, print nothing after the header separator.)
