"""Transactions borrow their connection and row iterators borrow their statement."""

import subprocess
from pathlib import Path

import pytest
from test_crate_workers import binaries, project, refused

START = """from rust.rusqlite import Connection, Error as SqlError
from rust.std.mem import drop


def main():
    db = Connection.open_in_memory() or stop
"""

TRANSACTION = "    tx = db.transaction() or stop\n"
STATEMENT = TRANSACTION + '    query = tx.prepare("SELECT 1 UNION ALL SELECT 2") or stop\n'
ROWS = "    rows = query.query_map((), lambda row: row.get[int](0) or raise) or stop\n"


def test_shipment(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    """A constraint failure rolls back the entire second shipment before the next query."""
    folder = project(tmp_path, "stock_receipts", monkeypatch)
    for program in binaries(folder, "stock-receipts"):
        output = subprocess.check_output([program], timeout=10, text=True)
        assert output.splitlines() == ["shipment rejected", "milk 2", "tea 4"]


def test_release(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    """All exits from a map release its statement; failed commit still consumes the transaction."""
    folder = project(tmp_path, "stock_receipts", monkeypatch)
    tables = (
        '    db.execute_batch("PRAGMA foreign_keys=ON; CREATE TABLE p(id INTEGER PRIMARY KEY); '
        'CREATE TABLE c(id REFERENCES p(id) DEFERRABLE INITIALLY DEFERRED);") or stop\n'
    )
    source = START + tables + STATEMENT + ROWS + """    for n in rows or stop:
        print(n)
        break
    try:
        for i in query.query_map((7,), lambda r: r.get[int](0) or raise):
            print(i)
    except SqlError:
        print("bind", query.column_count())
    try:
        for j in query.query_map((), lambda r: r.get[int](2) or raise):
            print(j)
    except SqlError:
        print("read", query.column_count())
    drop(query)
    tx.execute("INSERT INTO c VALUES(2)", ()) or stop
    try:
        tx.commit()
    except SqlError:
        print("commit", db.is_autocommit())
    more = db.transaction() or stop
    more.rollback() or stop
    print(db.is_autocommit())
"""
    (folder / "main.crn").write_text(source, encoding="utf-8")
    _, made = binaries(folder, "stock-receipts")
    output = subprocess.check_output([made], timeout=10, text=True)
    assert output.splitlines() == ["1", "bind 1", "read 1", "commit True", "True"]


def test_loan_conflicts(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    """Neither a second name nor a delayed callback shortens a live loan."""
    folder = project(tmp_path, "stock_receipts", monkeypatch)
    refused(
        folder, START + TRANSACTION + "    print(db.is_autocommit())", "`tx` still borrows `db`"
    )
    alias = START + "    other = db\n" + TRANSACTION
    refused(folder, alias + "    print(other.is_autocommit())", "still borrows `other`")
    refused(folder, START + STATEMENT + "    tx.commit() or stop", "`query` still borrows `tx`")
    refused(folder, START + STATEMENT + "    tx.savepoint() or stop", "still borrows `tx`")
    use = "    for n in rows or stop:\n        print(n)\n"
    program = START + STATEMENT + ROWS
    refused(folder, program + "    print(query.column_count())\n" + use, "still borrows `query`")
    refused(folder, program + use + use, "already have been given away")
    mapper = "    rows = query.query_map((), lambda row: other.column_count()) or stop\n"
    refused(folder, START + STATEMENT + "    other = query\n" + mapper + use, "receiver alone")
    second = '    other = tx.prepare("SELECT 3") or stop\n'
    source = START + STATEMENT + second + mapper + "    drop(other)\n" + use
    refused(folder, source, "`rows` still borrows `other`")
    refused(
        folder,
        START + STATEMENT + ROWS.replace("row.get[int](0) or raise", "row"),
        "only lent here",
    )
    refused(folder, START + TRANSACTION + "    saved = (tx, 1)", "nobody else can keep it")
    commit = "    try:\n        tx.commit()\n    except SqlError:\n        drop(tx)"
    refused(folder, START + TRANSACTION + commit, "uses up the `Transaction`")
