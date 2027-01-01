# Speed

The biggest difference here was in a loop that compares every pair of points. Reading and ranking
shop records also took less time in Carnelian. **Writing to SQLite took longer** than it did in
Python, and the two programs spent about the same time writing and reading the rows together.

These are elapsed milliseconds, **median of seven runs**. Lower is better. The numbers describe
these programs on one machine, not how fast another application will be.

| Work | CPython (ms) | Carnelian, release (ms) |
| --- | ---: | ---: |
| Find the closest two of 3,000 places | 834.949 | 22.856 |
| Read and rank a 180,000-line shop log | 135.599 | 50.605 |
| SQLite: insert 10,000 rows and commit | 7.828 | 8.841 |
| SQLite: fetch all 10,000 rows | 3.424 | 1.867 |
| SQLite: write and read together | 11.337 | 10.779 |

For the last row, each run adds its own write and read times **before** taking the median.
The two totals are close. The individual readings are printed alongside the medians.

## Run the comparisons

From the repository root, use an activated virtual environment with Carnelian installed from this
checkout. You need Python 3.11 or later, Cargo, Rust and a C compiler for bundled SQLite. Cargo
may need to download dependencies on the first run. Run the two commands separately on an idle
machine, without Python's `-O` flag:

```sh
python tests/speed/places.py
python tests/speed/records.py
```

[places.py](../tests/speed/places.py) builds a Python extension. [records.py](../tests/speed/records.py)
builds an executable in a temporary Cargo project and creates its own input file. Both use Cargo's
release profile, check the results of each run and alternate which implementation runs first.
The timers exclude compilation, process startup and printing. For a local comparison, use the same
Python interpreter for both commands and record `python --version` and `rustc --version`.

## What the timers include

**Places.** [The search](../tests/speed/places.crn) uses two nested loops and a distance method.
Python runs the same algorithm. Each implementation gets its own objects with the same names and
coordinates, generated with `random.Random(1)` before timing. The Carnelian time includes the call
from Python into the extension and the return of two names. It does not include constructing the
objects. Both must find `shop 191` and `shop 1465`. This measures one large call, not millions of
individual calls from Python.

**Shop.** [The log reader](../tests/speed/records/shop.crn) reads six lines repeated 30,000 times.
The timer includes opening the file, filtering by a timestamp pattern, parsing and storing the
150,000 events, summing payments, ranking customers, formatting the result and releasing the events.
The Python version uses `re` and slotted data classes. Each run starts in a fresh process and reads
the same file. The operating system can cache it. The expected leaders are `bo` at `900000.00` and
`ann` at `525000.00`.

**SQLite.** [The database program](../tests/speed/records/sql.crn) starts each run with a fresh
in-memory database. Creating the table is outside the timer. Both programs execute one parameterized
insert per row in a single transaction, not a bulk insert. The read fetches all rows in insertion
order into a list, then checks every name and age outside the timer. Python builds tuples and
Carnelian builds `User` objects. These are comparisons of two APIs, not identical row types or
SQLite builds. The Python interpreter stays open across database runs. The Carnelian executable
starts afresh each time, so the two processes may have different caches even though the databases
are new. The [Rust timing code](../tests/speed/records/main.rs) calls the generated functions
directly. Neither the shop nor the SQLite benchmark uses a Python extension.

## Recorded run

Measured on **2027-01-01** with Carnelian `75b2d401`, `rustc 1.101.0` (`4fe83d837`), CPython
3.13.18 and Windows 11 build 26300. The host reported an Intel 64 processor (family 6, model 173,
stepping 1) and 172 logical processors. The programs do not divide the work among those processors.
Python's `sqlite3` used SQLite 3.55.0. Carnelian used `rusqlite` with bundled SQLite.
The scripts use the compiler installed in your environment and the library in your checkout.
Compiler, dependency and machine changes can all affect the times.
