"""Rust lends a receiver or a row to a callback for one call."""

import subprocess
from pathlib import Path

from crates import TARGET, cargo_build, renew, to_rust
from test_examples import GUIDE, carnelian, guide_programs

CALLBACKS = """

implement Connection:
    def set_up(mutable self) raise SqlError:
        self.execute_batch("CREATE TABLE users(n); CREATE TABLE people(n);") or raise


def prepare(mutable db: view Connection) raise SqlError:
    db.set_up() or raise


def nested(db: Connection) -> int raise SqlError:
    return db.query_row(
        "SELECT 4", (),
        lambda row: (row.get[int](0) or raise) + (db.scalar[int]("SELECT 3") or raise)
    ) or raise


def bad_column(db: view Connection) -> int:
    try:
        value: int = db.query_row("SELECT 1", (), lambda row: row.get(2) or raise)
        return value
    except SqlError:
        return 7


def remember(mutable seen: list[int], value: int) -> int:
    seen.append(value)
    return value


def collect(db: view Connection) -> int raise SqlError:
    seen: list[int] = []
    statement = db.prepare("SELECT 4 UNION ALL SELECT 6") or raise
    count = 0
    for n in statement.query_map((), lambda row: remember(seen, row.get(0) or raise)) or raise:
        count += n
    return count + sum(seen)
"""


HOST = """
fn main() {
    let mut db = rusqlite::Connection::open_in_memory().unwrap();
    prepare(&mut db).unwrap();
    assert_eq!(db.scalar::<i64>("SELECT 42").unwrap(), 42);
    db.execute_batch("INSERT INTO people VALUES(1);").unwrap();
    assert_eq!(database::people(&db).unwrap(), 1);
    assert_eq!(bad_column(&db), 7);
    assert_eq!(collect(&db).unwrap(), 20);
    let shared = std::rc::Rc::new(std::cell::RefCell::new(db));
    assert!(is_empty(&shared).unwrap());
    assert_eq!(nested(&shared).unwrap(), 7);
}
"""


def test_calls_into_sqlite(monkeypatch, tmp_path: Path):
    """The README and the Rust guide borrow the same SQLite object from two layouts."""
    monkeypatch.setenv("CARNELIAN_STEPS", "1")
    project = TARGET / "callbacks"
    src = project / "src"
    renew(project / "Cargo.toml", GUIDE.replace('name = "guide"', 'name = "callbacks"'))
    programs = guide_programs()
    renew(src / "main.crn", programs["empty"] + CALLBACKS)
    renew(src / "database.crn", programs["database"])
    renew(src / "database.rs", to_rust(src / "database.crn"))
    renew(src / "main.rs", "mod database;\n" + to_rust(src / "main.crn") + HOST)
    binary = cargo_build(project) / "callbacks"
    subprocess.run([binary], cwd=tmp_path, check=True)


def test_extension_cannot_retain_a_borrowed_receiver(monkeypatch, tmp_path: Path):
    """A borrowed extension method has no object of its own to hand out."""
    monkeypatch.setenv("CARNELIAN_STEPS", "1")
    source = """from rust.rusqlite import Connection

implement Connection:
    def save(self) -> Connection:
        return self
"""
    (tmp_path / "save.crn").write_text(source, encoding="utf-8")
    ran = carnelian("check", "save.crn", folder=tmp_path)
    assert ran.returncode == 1, ran.stderr
    assert "return self" in ran.stderr and "belongs to somebody else" in ran.stderr
