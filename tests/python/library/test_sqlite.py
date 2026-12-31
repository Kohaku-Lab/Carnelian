"""SQLite statements, transaction outcomes and independent on-disk witnesses."""

import json
import sqlite3
from contextlib import closing
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from threading import Thread

import pytest
from programs import lines, run


class Contacts(BaseHTTPRequestHandler):
    """Serve contact batches without reaching the network outside the process."""

    def do_GET(self):
        """Each path sends a batch that is accepted, rejected or interrupted."""
        names = {"/first": ["O'Neil"], "/second": ["new", "O'Neil"], "/stop": ["aborted"]}
        people = [{"name": name, "age": 27, "note": None} for name in names[self.path]]
        body = json.dumps(people).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def test_contacts_from_json_survive_only_after_commit(folder: Path):
    """Reopen the same file after a commit, a unique violation and a stop inside with."""
    program = Path(__file__).with_name("contacts.crn")
    database = str(folder / "contacts.db")
    with ThreadingHTTPServer(("127.0.0.1", 0), Contacts) as server:
        thread = Thread(target=server.serve_forever)
        thread.start()
        url = f"http://127.0.0.1:{server.server_port}"
        try:
            assert run(program, url + "/first", database) == (0, "O'Neil 27 None\n", "")
            assert run(program, url + "/second", database) == (
                0,
                "rejected 2067 True\nO'Neil 27 None\n",
                "",
            )
            code, _, why = run(program, url + "/stop", database, "stop")
            assert code != 0 and "constraint" in why.lower(), why
        finally:
            server.shutdown()
            thread.join()
    with closing(sqlite3.connect(database)) as db:
        assert db.execute("select * from users").fetchall() == [("O'Neil", 27, None)]


def test_storage_classes_and_exact_digits(folder: Path):
    """Witness each representation with Python's sqlite3, not with the writer's decoder."""
    program = folder / "store.crn"
    program.write_text(r"""from std.sqlite import connect
from std.decimal import Decimal
from std.env import args


def main():
    db = connect(args()[0]) or stop
    db.execute(t"create table t(a text, b text, c, d, e)") or stop
    amount = Decimal("123456789012345678901234567890.1200")
    n = -(bigint(2) ** 200)
    data = b"\x00\xff"
    db.execute(t"insert into t values ({amount}, {n}, {data}, {None}, {True})") or stop
    db.execute(t"insert into t values ({None}, {None}, {b''}, {1.25}, {''})") or stop
""")
    file = folder / "store.db"
    assert run(program, str(file)) == (0, "", "")
    with closing(sqlite3.connect(file)) as db:
        assert db.execute("select * from t order by rowid").fetchall() == [
            ("123456789012345678901234567890.1200", str(-(2**200)), b"\x00\xff", None, 1),
            (None, None, b"", 1.25, ""),
        ]
        assert db.execute("select typeof(a), typeof(b), typeof(c) from t").fetchone() == (
            "text",
            "text",
            "blob",
        )


def test_invalid_data_and_empty_results(folder: Path):
    """Decode strict storage types and validate the schema even if the query found nothing."""
    calls = [
        "db.rows[str](t\"select cast(x'ff' as text)\")",
        'db.rows[bool](t"select 2")',
        'db.rows[bool](t"select 1.0")',
        'db.rows[int](t"select 1, 2 where 0")',
        'db.rows[Pair](t"select 1 a, 2 b, 3 c, 4 c where 0")',
        'db.rows[Pair](t"select 1 a, 2 b, 3 c where 0", allow_extra=False)',
        'db.rows[Pair](t"select 1 a, null b")',
        'connect(":memory:", timeout=-1.0)',
        'connect(":memory:", timeout=3000000.0)',
    ]
    checks = "".join(
        f"    try:\n        {call}\n        assert False\n"
        f"    except SqliteError:\n        print({i})\n"
        for i, call in enumerate(calls)
    )
    program = """from std.sqlite import connect, SqliteError


class Pair:
    a: int
    b: int = 0


def main():
    db = connect(":memory:", timeout=0.0) or stop
    try:
        db.execute(t"create tab ab(a)")
    except SqliteError as error:
        print(error.code, error.is_constraint)
"""
    assert lines(folder, program + checks) == ["1 False", *map(str, range(len(calls)))]


def test_schema_refresh_on_first_step_and_done(folder: Path):
    """A cached statement may acquire a different column order, even for an empty query."""
    program = """from std.sqlite import connect, SqliteError


class Pair:
    a: int
    b: int


def main():
    db = connect(":memory:") or stop
    db.execute(t"create view v as select 1 a, 2 b") or stop
    print(db.rows[Pair](t"select * from v") or stop)
    db.execute(t"drop view v") or stop
    db.execute(t"create view v as select 4 b, 3 a") or stop
    print(db.rows[Pair](t"select * from v") or stop)
    db.execute(t"drop view v") or stop
    db.execute(t"create view v as select 6 a, 7 c where 0") or stop
    try:
        db.rows[Pair](t"select * from v")
    except SqliteError as error:
        print(error.message)
"""
    assert lines(folder, program) == [
        "[Pair(a=1, b=2)]",
        "[Pair(a=3, b=4)]",
        "missing required column b",
    ]


def test_trigger_error_does_not_return_a_bound_value(folder: Path):
    """SQLite can use bound data as the trigger's error text."""
    program = """from std.sqlite import connect, SqliteError


def main():
    db = connect(":memory:") or stop
    db.execute(t"create table t(x)") or stop
    db.execute(t"create trigger r before insert on t begin select raise(abort, new.x); end") or stop
    private = "the value must not escape"
    try:
        db.execute(t"insert into t values ({private})")
    except SqliteError as error:
        assert private not in error.message
        print(error.code, error.is_constraint)
"""
    assert lines(folder, program) == ["1811 True"]


@pytest.mark.parametrize(
    ("call", "repair"),
    [
        ('execute("select 1")', 't"'),
        ('execute(f"insert into t values ({1})")', 't"'),
        ('execute(t"insert into t values ({[1]})")', "scalar"),
        ('rows[list[int]](t"select 1")', "scalar"),
    ],
)
def test_wrong_templates_and_row_types_are_rejected(folder: Path, call: str, repair: str):
    """No malformed call should reach the Rust compiler."""
    program = folder / "bad.crn"
    program.write_text(
        'from std.sqlite import connect\n\ndef main():\n    db = connect(":memory:") or stop\n'
        f"    db.{call} or stop\n"
    )
    code, _, why = run(program)
    assert code != 0 and repair in why and "rust:" not in why, why
