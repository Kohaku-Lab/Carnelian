# Text and lists

## `std.text`

`split_once("a=b=c", "=")` gives `("a", "b=c")`.

| Name | What it does |
|---|---|
| `split_lines(text, keep_ends=False)` | the lines, optionally with their endings |
| `split_once(text, separator)`, `rsplit_once(text, separator)` | split at the first or last separator, or give `None` |
| `position(text, needle, start=0)`, `last_position(text, needle)` | index or `None` where `text.find(needle)` gives `-1` |
| `indent(text, prefix, skip_blank=True)`, `dedent(text)` | add a prefix to lines or remove common indentation |
| `wrap_words(text, width)` | a list of lines wrapped at word boundaries |
| `upper_first(text)`, `title_case(text)`, `reverse_chars(text)` | capitalize the first letter, title-case words or reverse text |
| `is_ascii_digit(text)`, `is_ascii_alpha(text)`, `is_ascii_alnum(text)` | test the characters |

Use string methods for `text.lstrip()`, `text.rstrip()`, `text.isspace()`, `text.removeprefix(prefix)`,
`text.removesuffix(suffix)` and `text.count(needle)`. To pad on the left, use `text.rjust(width)`;
to pad on the right, use `text.ljust(width)`. `text.center(width, "-")` pads on both sides.

`upper_first("aBC")` gives `"ABC"`; `"aBC".capitalize()` gives `"Abc"`.

## `std.regex`

`find(r"\d+", "é12")` finds `12` at character positions `1:3`.

| Name | What it does |
|---|---|
| `is_match(pattern, text)` | whether the pattern matches anywhere in the text |
| `find(pattern, text)`, `find_iter(pattern, text)` | the first `Match` or `None`, or an iterator over non-overlapping matches |
| `Match` | `text`, `start`, `end`; the match owns its text and counts characters as in `text[start:end]` |
| `replace_first(pattern, text, replacement)`, `replace_all(pattern, text, replacement)` | replace one or all matches |
| `split(pattern, text)` | the pieces between matches |
| `Regex(pattern)` | a compiled pattern with the same methods, as in `digits.find(text)` |
| `parse_regex(text)` | a compiled pattern from external input, or `RegexError` |

`find_iter` compiles the pattern immediately and searches on demand. Positions count characters, not Rust byte offsets.
Use `list(find_iter(pattern, text))` to keep the matches. An invalid pattern stops the program. Use `parse_regex` for patterns supplied by users. Patterns follow
[Rust regex syntax](https://docs.rs/regex/latest/regex/#syntax). In replacements `$1` and `${name}` refer to
captured text and `$$` gives a dollar sign. In a Cargo project run `cargo add regex`.

## `std.itertools`

`list(islice(count(5, 2), 4))` gives `[5, 7, 9, 11]`. The tools return iterators. Use `next` or `for` to
read one item at a time. `list` needs a finite source.

Pass a list or an iterator that can advance without raising. Each list argument starts a separate walk of the
original list. Passing an iterator shares its current position. For other sources, write `(x for x in source)`.

| Call | What it gives |
|---|---|
| `count(start=0, step=1)` | integers, adding the step on each advance |
| `cycle(items)` | the first pass as it arrives, then replays of the saved items; an empty input ends immediately |
| `repeat(object, times)` | the same object each time; omit `times` to repeat indefinitely |
| `chain(first, second)` | both sources in order; also accepts any number of same-type lists |
| `accumulate(items, func, initial=...)` | running results with a binary function, or running integer sums without `func` |
| `pairwise(items)` | overlapping pairs; zero or one item gives no pairs |
| `islice(items, stop)`, `islice(items, start, stop, step)` | a slice with nonnegative indices and a positive step (default 1); `None` for stop means no limit |
| `takewhile(predicate, items)`, `dropwhile(predicate, items)` | the matching prefix or the items after it |
| `filterfalse(predicate, items)` | the items for which the predicate is false |
| `starmap(function, items)` | the results of calling a two-argument function on each pair |
| `groupby(items, key=...)` | a key and an iterator for each consecutive run; the key defaults to the item |
| `zip_longest(first, second, fillvalue=...)` | pairs through the longer input, using `None` for missing items by default |
| `product(first, second)` | every pair, with the right input changing fastest; collects both finite inputs at the call |

`takewhile` consumes the first item that fails the test. `dropwhile` gives that item and never tests another.
`islice` consumes skipped items only as requested. Exhausting it consumes up to the larger of start and stop.
`cycle` keeps all the items seen so far. Each advancing `groupby` invalidates the previous group, even if the
same key occurs again. Collect a group before asking for the next one if you need to keep its items.

A custom accumulator takes and returns the item type. Omit `initial` for optional items. For `zip_longest`,
use same-type inputs and an explicit fill value if items can be `None`. Without a fill value the two item
types may differ. `product` and `zip_longest` take two sources. Batches and combinations of variable tuple
length are not available. Use `std.seq.chunked` for a list of lists.

## `std.seq`

For `xs = [1, 1, 2, 1]`, `unique(xs)` gives `[1, 2]` and `remove_adjacent_duplicates(xs)` gives `[1, 2, 1]`.

| Name | What it does |
|---|---|
| `unique(items)` | keeps the first occurrence of each key, in order |
| `remove_adjacent_duplicates(items)` | keeps the first item of each run of equal items |
| `chunked(items, size)` | splits a list into groups; the last may be shorter |
| `windowed(items, size, step=1)` | gives full windows starting `step` items apart |
| `flatten(groups)`, `interleave(first, second)`, `reversed(items)` | joins groups, alternates two lists, or reverses a list |
| `grouped(items, key)`, `frequencies(items)` | groups by a key or counts each item |
| `partition(items, predicate)` | two lists: matches first, then the rest |
| `find(items, predicate)`, `find_index(items, predicate)` | the first match or its index, or `None` |
| `count_where(items, predicate)` | counts matches |
| `bisect_left(items, value)`, `bisect_right(items, value)` | insertion index before or after equals in sorted items |
| `reduce(step, items, initial)` | combine items from left to right; an empty input gives `initial` |

`reduce` accepts a list or an iterator without errors and requires an initial value.
`grouped` puts all items with the same key together. `std.itertools.groupby` only does that with neighbours.

## `std.collections`

`Counter(["tea", "tea", "milk"]).most_common(1)` gives `[("tea", 2)]`.

| Name | What it does |
|---|---|
| `Heap(items=[])` | smallest first: `push(item)`, `peek()`, `pop()`, `pop_all()` |
| `Deque(items=[])` | queue at both ends: `appendleft(item)`, `append(item)`, `popleft()`, `pop()` |
| `d[0]`, `d[-1]`, `d[i]`, `d.to_list()` | read a deque without removing anything |
| `clear()`, `is_empty()` | empty a heap or deque, or check whether it is empty |
| `Counter(items=[])` | counts occurrences: `counts["tea"]`, `most_common(n=None)`, `total()`, `keys()`, `items()` |
| `counts[item] += 1`, `update(items)`, `subtract(other)` | count an item, add counts or subtract another counter |

An empty deque cannot be popped. An invalid subscript stops the program, just as for a list.
A missing counter key reads as zero without adding the key. `update` counts items of a list or adds the counts
from a dictionary or another counter. Ties in `most_common` keep first-seen order. Zero and negative counts stay.

All of them know `len(...)` and `==`. `Heap[int]()` is an empty one. To take the front item from a `list` moves all others,
and a `Deque` does not.

## `std.diff`

`diff_lines("tea", "milk")` gives `[Change.Delete("tea"), Change.Insert("milk")]`.

| Name | What it does |
|---|---|
| `Change` | `Equal(line)`, `Insert(line)` or `Delete(line)` |
| `diff_lines(before, after)` | the changes between two texts, ignoring line endings |
| `unified_diff(before, after, from_label="before", to_label="after", context=3)` | a patch that keeps line endings and marks a missing final newline |

A Cargo project needs `features = ["diff"]` on [its `carnelian-std` dependency](../rust/cargo-project.md).

---

[The standard library: all pages](README.md)
