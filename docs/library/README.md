# The standard library

Modules that come with the compiler. `from std.json import parse` takes a name from one. They are written in Carnelian,
and a program holds only those that it uses. `carnelian eject` leaves them in the project as Rust.

Reading and writing files needs none of them: `open`, `read_text`, `write_text` and the ones for bytes are
[part of the language](../language/errors.md#files). Rust's own standard library is there as well, as
[`from rust.std...`](../rust/crates.md#rusts-standard-library).

| Page | What is there |
|---|---|
| [Data](data.md) | JSON, HTTP, SQLite, CSV, encodings, bytes, hashes, UUIDs |
| [Text and lists](text.md) | text, regular expressions, sequences, iterators, queues, differences |
| [Numbers](numbers.md) | math, decimals, statistics, random numbers, benchmarks |
| [The system](system.md) | files, paths, processes, arguments, logging, signals |
| [Time](time.md) | clocks, dates and durations |

## Find a module by task

| I want to… | Start here |
|---|---|
| Read or write data | [JSON](data.md#stdjson), [CSV](data.md#stdcsv), [Base64, hex and URLs](data.md#stdencoding), [binary data](data.md#stdbytes) |
| Keep data in a database | [SQLite](data.md#stdsqlite) |
| Call a web API or download a file | [HTTP](data.md#stdhttp) |
| Work with text | [Text](text.md#stdtext), [regular expressions](text.md#stdregex), [differences](text.md#stddiff) |
| Work with lists | [Sequences](text.md#stdseq), [iterators](text.md#stditertools), [queues and counters](text.md#stdcollections) |
| Calculate | [Math](numbers.md#stdmath), [decimal amounts](numbers.md#stddecimal), [statistics](numbers.md#stdstatistics) |
| Pick a sample or make a token | [Random samples](numbers.md#stdrandom), [secure tokens](numbers.md#stdsecrets) |
| Check data or generate an ID | [Hashes and checksums](data.md#stdhashlib), [UUIDs](data.md#stduuid) |
| Work with the system | [Files and folders](system.md#stdfs), [paths](system.md#stdpath), [environment](system.md#stdenv), [processes](system.md#stdprocess), [Ctrl+C](system.md#stdsignal) |
| Build a command-line tool | [Arguments](system.md#stdcli), [input and output](system.md#stdio), [colors and keys](system.md#stdterm), [logging](system.md#stdlogging) |
| Work with time | [Dates](time.md#stddatetime), [elapsed time and sleep](time.md#stdtime), [benchmarks](numbers.md#stdbench) |

## Example: average temperatures by town

```python
from std.csv import CsvError, parse_dicts
from std.json import Json
from std.math import round_to
from std.seq import grouped


def means(text: str) -> str raise CsvError:
    days = parse_dicts(text) or raise
    fields: dict[str, Json] = {}
    for town, rows in grouped(days, lambda day: day["town"]).items():
        degrees = [float(row["degrees"]) or stop for row in rows]
        fields[town] = Json.Float(round_to(sum(degrees) / len(degrees), 1))
    return Json.Object(fields).to_json(indent=2)
```

## What they have in common

- **Use Python's names for the same meanings.** Differences are noted below. For example, `position` gives `None`
  where `find` gives `-1`.
- **A mistake in the program stops it**, and names the line, as `items[9]` does: `sqrt(-1.0)`, a chunk of 0 items,
  an option that was never declared.
- **Something wrong with what comes from outside is an error** that `raise` shows: a text that is no JSON, a file that is
  not there, an option that the user left out.
- What a function gives is the caller's own. `T | None` says that there may be nothing.
- Fields of standard library classes are read-only. To change a date, write `day = day.replace(year=2027)`.
