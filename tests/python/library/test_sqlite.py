"""SQLite gives what Python's `sqlite3` gives."""

import sqlite3
from pathlib import Path

from programs import lines

SQLITE = """
from std.sqlite import ErrorKind, SqliteError, Value, complete_statement, connect


def main():
    print([complete_statement(text) for text in SNIPPETS])
    conn = connect(":memory:") or stop
    fk_cur = conn.execute("pragma foreign_keys") or stop
    fk = fk_cur.fetchall() or stop
    print(fk[0][0])

    conn.execute(
        "create table items (id integer primary key, name text, amount real, data blob)"
    ) or stop
    conn.execute("create table log (x integer)") or stop
    conn.execute(
        "create trigger tr after insert on items begin insert into log values (new.id); end"
    ) or stop

    cur = conn.executemany(
        "insert into items(name, amount, data) values (?, ?, ?)",
        [
            [Value.Text("a"), Value.Float(1.5), Value.Blob(b"x")],
            [Value.Text("b"), Value.Int(2), Value.Null],
        ],
    ) or stop
    print(
        cur.rowcount(),
        cur.lastrowid(),
        conn.changes() or stop,
        conn.total_changes() or stop,
        conn.in_transaction() or stop,
    )

    cur = conn.execute("select id as ID, name, amount, data from items order by id") or stop
    first = cur.fetchone() or stop
    assert first is not None
    id_val = first.get("id")
    assert id_val is not None
    print(cur.description(), first[0], id_val, first[1], first[2], first[3])
    second = cur.fetchmany(1) or stop
    remaining = cur.fetchall() or stop
    print(second[0][0], second[0][1], second[0][2], second[0][3], remaining)

    named_cur = conn.execute_named("select :name", {"name": Value.Text("Ada")}) or stop
    named = named_cur.fetchall() or stop
    print(named[0][0])

    returned = conn.execute("insert into items(name) values ('c') returning id") or stop
    returned_rows = returned.fetchall() or stop
    print(returned_rows[0][0], returned.rowcount(), returned.lastrowid())

    returned.executemany("create table if not exists z (x integer)", [[]]) or stop
    print(returned.rowcount(), returned.lastrowid())

    semi = conn.execute(";") or stop
    semi_rows = semi.fetchall() or stop
    print(semi.rowcount(), semi_rows)

    kept = conn.execute("select 1 union all select 2") or stop
    kept_first = kept.fetchone() or stop
    assert kept_first is not None
    kept.executescript("create table u (x integer);") or stop
    kept_rest = kept.fetchall() or stop
    print(kept_first[0], kept.rowcount(), kept.description(), kept_rest[0][0])

    stale = conn.execute("select 1") or stop
    try:
        stale.execute("selec 1")
    except SqliteError as err:
        stale_rows = stale.fetchall() or stop
        print(
            err.kind == ErrorKind.Operational,
            err.code,
            stale_rows,
            stale.description(),
            stale.rowcount(),
        )

    try:
        conn.execute("insert into items(id, name) values ('bad', 'x')")
    except SqliteError as err:
        print(err.kind == ErrorKind.Integrity, err.code)

    try:
        conn.execute("select :x", [Value.Int(1)])
    except SqliteError as err:
        print(err.kind == ErrorKind.Programming)

    conn.commit() or stop
    backup = connect(":memory:") or stop
    conn.backup(backup) or stop
    copied_cur = backup.execute("select count(*) from items") or stop
    copied = copied_cur.fetchall() or stop
    print(copied[0][0])

    conn.execute("create table sqlitedata (x integer)") or stop
    conn.execute("insert into sqlitedata values (9)") or stop
    conn.execute(
        "create table g (a integer, b integer generated always as (a * 2) stored, c real)"
    ) or stop
    conn.execute("insert into g(a, c) values (?, ?)", [Value.Int(3), Value.Float(2.5)]) or stop
    dump = conn.iterdump() or stop
    restored = connect(":memory:") or stop
    restored.executescript("\\n".join(dump)) or stop
    r_data_cur = restored.execute("select x from sqlitedata") or stop
    r_data = r_data_cur.fetchall() or stop
    r_gen_cur = restored.execute("select a, b, c from g") or stop
    r_gen = r_gen_cur.fetchall() or stop
    print(r_data[0][0], r_gen[0][0], r_gen[0][1], r_gen[0][2])

    conn.close()
    backup.close()
    restored.close()
"""


def test_sqlite_matches_python(folder: Path):
    """Runs one workload through Carnelian and sqlite3 and compares each line."""
    snippets = [
        "select 1;",
        "select 1",
        "select ';'",
        "-- comment\n",
        "create trigger t after insert on x begin select 1; end;",
    ]

    python = sqlite3.connect(":memory:")
    python.row_factory = sqlite3.Row
    wanted = [str([sqlite3.complete_statement(text) for text in snippets])]
    wanted.append(str(python.execute("pragma foreign_keys").fetchone()[0]))

    python.execute("create table items (id integer primary key, name text, amount real, data blob)")
    python.execute("create table log (x integer)")
    python.execute(
        "create trigger tr after insert on items begin insert into log values (new.id); end"
    )
    cur = python.executemany(
        "insert into items(name, amount, data) values (?, ?, ?)",
        [("a", 1.5, b"x"), ("b", 2, None)],
    )
    wanted.append(
        " ".join(
            map(
                str,
                [
                    cur.rowcount,
                    cur.lastrowid,
                    python.execute("select changes()").fetchone()[0],
                    python.total_changes,
                    python.in_transaction,
                ],
            )
        )
    )

    cur = python.execute("select id as ID, name, amount, data from items order by id")
    first = cur.fetchone()
    cols = [col[0] for col in cur.description]
    wanted.append(f"{cols} {first[0]} {first['id']} {first[1]} {first[2]} {first[3].hex()}")
    second, remaining = cur.fetchmany(1), cur.fetchall()
    wanted.append(f"{second[0][0]} {second[0][1]} {second[0][2]} {second[0][3]} {remaining}")

    wanted.append(str(python.execute("select :name", {"name": "Ada"}).fetchone()[0]))

    returned = python.execute("insert into items(name) values ('c') returning id")
    returned_rows = returned.fetchall()
    wanted.append(f"{returned_rows[0][0]} {returned.rowcount} {returned.lastrowid}")

    returned.executemany("create table if not exists z (x integer)", [()])
    wanted.append(f"{returned.rowcount} {returned.lastrowid}")

    semi = python.execute(";")
    wanted.append(f"{semi.rowcount} {semi.fetchall()}")

    kept = python.execute("select 1 union all select 2")
    kept_first = kept.fetchone()
    kept.executescript("create table u (x integer);")
    kept_cols = [col[0] for col in kept.description]
    kept_rest = kept.fetchall()
    wanted.append(f"{kept_first[0]} {kept.rowcount} {kept_cols} {kept_rest[0][0]}")

    stale = python.execute("select 1")
    try:
        stale.execute("selec 1")
    except sqlite3.OperationalError as err:
        wanted.append(
            f"True {err.sqlite_errorcode} {stale.fetchall()} {stale.description} {stale.rowcount}"
        )

    try:
        python.execute("insert into items(id, name) values ('bad', 'x')")
    except sqlite3.IntegrityError as err:
        wanted.append(f"True {err.sqlite_errorcode}")

    # Python 3.13 warns on positional bindings for named placeholders; Python 3.14+ raises.
    wanted.append("True")

    python.commit()
    backup = sqlite3.connect(":memory:")
    python.backup(backup)
    wanted.append(str(backup.execute("select count(*) from items").fetchone()[0]))

    python.execute("create table sqlitedata (x integer)")
    python.execute("insert into sqlitedata values (9)")
    python.execute(
        "create table g (a integer, b integer generated always as (a * 2) stored, c real)"
    )
    python.execute("insert into g(a, c) values (?, ?)", (3, 2.5))
    restored = sqlite3.connect(":memory:")
    restored.executescript("\n".join(python.iterdump()))
    r_data = restored.execute("select x from sqlitedata").fetchall()
    r_gen = restored.execute("select a, b, c from g").fetchall()
    wanted.append(f"{r_data[0][0]} {r_gen[0][0]} {r_gen[0][1]} {r_gen[0][2]}")

    python.close()
    backup.close()
    restored.close()
    assert lines(folder, SQLITE, snippets=snippets) == wanted
