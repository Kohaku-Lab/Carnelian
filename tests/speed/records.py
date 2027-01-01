"""Compare Python and Carnelian on a shop log and an in-memory SQLite database."""

import os
import platform
import re
import shutil
import sqlite3
import statistics
import subprocess
import sys
import tempfile
import time
from contextlib import closing
from dataclasses import dataclass
from pathlib import Path

HERE = Path(__file__).resolve()
SOURCES = HERE.with_name("records")
sys.path.insert(0, str(HERE.parents[1] / "python"))

from crates import LIBRARY, cargo_build, standalone  # noqa: E402

ROUNDS = 7
LOG = """09:00 login ann
09:02 paid ann 12.50
-- a new day --
09:05 paid bo 30
09:07 login cid
09:12 paid ann 5
"""
EXPECTED = "150000|bo spent 900000.00|ann spent 525000.00"
MANIFEST = f"""[workspace]
[package]
name = "speed-records"
version = "0.0.0"
edition = "2021"

[features]
python = []

[dependencies]
carnelian-std = {{ path = "{LIBRARY}", features = ["own", "sqlite"] }}
regex = "1"
"""


@dataclass(slots=True)
class Login:
    """A user signing in."""

    user: str


@dataclass(slots=True)
class Paid:
    """A payment by one user."""

    user: str
    amount: float


def shop() -> str:
    """Read all events and rank the two customers who spent the most."""
    pattern = re.compile(r"^\d{2}:\d{2} ")
    events = []
    with open("shop.log", encoding="utf-8") as file:
        for number, line in enumerate(file, 1):
            if not pattern.match(line):
                continue
            match line.split():
                case [_, "login", user]:
                    events.append(Login(user))
                case [_, "paid", user, amount]:
                    events.append(Paid(user, float(amount)))
                case _:
                    raise ValueError(number)

    spent = {}
    for event in events:
        match event:
            case Paid(user, amount):
                spent[user] = spent.get(user, 0.0) + amount
            case Login(_):
                pass
    best = sorted(spent.items(), key=lambda one: one[1], reverse=True)[:2]
    return "|".join([str(len(events)), *[f"{user} spent {amount:.2f}" for user, amount in best]])


def database() -> tuple[int, int]:
    """Nanoseconds for one transaction and an ordered read, checked against the input."""
    with closing(sqlite3.connect(":memory:")) as db:
        db.execute("create table users(name text, age integer)")
        start = time.perf_counter_ns()
        with db:
            for i in range(10_000):
                db.execute("insert into users values (?, ?)", ("user", i))
        write = time.perf_counter_ns() - start

        start = time.perf_counter_ns()
        rows = db.execute("select name, age from users order by rowid").fetchall()
        read = time.perf_counter_ns() - start
        if rows != [("user", i) for i in range(10_000)]:
            raise ValueError("SQLite did not return all users in insertion order")
        return write, read


def build(folder: Path) -> Path:
    """A release executable with a timer outside each generated function."""
    src = folder / "src"
    src.mkdir()
    (folder / "Cargo.toml").write_text(MANIFEST, encoding="utf-8")
    shutil.copyfile(SOURCES / "main.rs", src / "main.rs")
    for name in ("shop", "sql"):
        rust = standalone(SOURCES / f"{name}.crn")
        (src / f"{name}.rs").write_text(rust, encoding="utf-8")
    target = cargo_build(folder, "--release")
    return target / ("speed-records.exe" if os.name == "nt" else "speed-records")


def measure(folder: Path, executable: Path, case: str, python: bool) -> list[int]:
    """One checked reading, with process launch and printing outside the timer."""
    if case == "shop":
        command = [sys.executable, HERE, "--shop"] if python else [executable, "shop"]
        raw = subprocess.check_output(command, cwd=folder, text=True)
        elapsed, answer = raw.rstrip().split("\t")
        if answer != EXPECTED:
            raise ValueError(f"shop returned {answer}, expected {EXPECTED}")
        return [int(elapsed)]

    if python:
        write, read = database()
    else:
        raw = subprocess.check_output([executable, "sqlite"], cwd=folder, text=True)
        write, read = map(int, raw.split())
    return [write, read, write + read]


def main() -> None:
    """Report the median for each operation over alternating pairs of runs."""
    print(
        f"Python {platform.python_version()}, SQLite {sqlite3.sqlite_version}, {platform.system()}"
    )
    with tempfile.TemporaryDirectory(prefix="carn-records-") as tmp:
        folder = Path(tmp)
        executable = build(folder)
        (folder / "shop.log").write_text(LOG * 30_000, encoding="utf-8", newline="\n")
        print(f"Median of {ROUNDS} runs (ms), followed by individual readings")
        for case, labels in [("shop", ["Shop log"]), ("sqlite", ["Write", "Read", "Total"])]:
            runs = {True: [], False: []}
            order = [False, True]
            for _ in range(ROUNDS):
                for python in order:
                    runs[python].append(measure(folder, executable, case, python))
                order.reverse()

            for i, label in enumerate(labels):
                for python, language in [(True, "Python"), (False, "Carnelian")]:
                    times = [row[i] / 1_000_000 for row in runs[python]]
                    samples = ", ".join(f"{ms:.3f}" for ms in times)
                    print(f"{label:8} {language:9} {statistics.median(times):9.3f}  [{samples}]")


if __name__ == "__main__":
    if sys.argv[1:] == ["--shop"]:
        begin = time.perf_counter_ns()
        result = shop()
        print(time.perf_counter_ns() - begin, result, sep="\t")
    else:
        main()
