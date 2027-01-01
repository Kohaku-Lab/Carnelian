"""Rust results used for one statement and default parameters referring to another slot."""

import os
import subprocess
from pathlib import Path

import pytest
from crates import LIBRARY, cargo_build, to_rust
from test_crate_checks import check
from test_crate_workers import ATOMIC, refused
from test_run import run

SOURCE = """from rust.itertools import EitherOrBoth
from rust.reqwest.redirect import Attempt
from rust.tokio.sync import Mutex, RwLock, Semaphore, SetOnce
from rust.tokio.sync.mpsc import Sender
from rust.tokio.sync.watch import Receiver


def previous(attempt: view Attempt):
    attempt.previous()


def pair(item: EitherOrBoth[int]) -> tuple[int, int]:
    item.as_ref()
    item.map_left(lambda n: n + 1)
    item.map_right(lambda n: str(n))
    item.map_any(lambda n: n + 2, lambda n: n + 3)
    return item.or(1, 2)


async def locks(m: view Mutex[int], rw: view RwLock[int], sem: view Semaphore):
    _ = await m.lock()
    _ = await rw.read()
    _ = await rw.write()
    _ = await sem.acquire() or stop
    _ = await sem.acquire_many(2) or stop
    print(sem.available_permits())


async def shared(lock: Mutex[int], cell: RwLock[int], mutable watched: Receiver[int]):
    try:
        _ = await lock.lock()
        _ = await cell.read()
        _ = await cell.write()
        watched.borrow_and_update()
    finally:
        _ = lock.try_lock() or stop
        _ = cell.try_write() or stop
        watched.borrow_and_update()
        print("released")


async def messages(sent: view Sender[int], ready: view SetOnce[int]):
    await ready.wait()
    await sent.reserve() or stop
    for _ in await sent.reserve_many(2) or stop:
        break
    print(sent.capacity())
    for _ in await sent.reserve_many(2) or stop:
        await ready.wait()
    print(sent.capacity())


class Aborted(Exception):
    pass


async def fail() raise Aborted:
    raise Aborted()


async def wait(sem: view Semaphore):
    try:
        _ = await sem.acquire() or stop
        print("acquired", sem.available_permits())
    finally:
        print("closed", sem.available_permits())


async def leave(sent: view Sender[int], fail_now: bool) raise Aborted:
    for _ in await sent.reserve_many(2) or stop:
        if fail_now:
            raise Aborted()
        return


async def exits(sent: view Sender[int]):
    await leave(sent, False) or stop
    print("returned", sent.capacity())
    try:
        await leave(sent, True) or raise
    except Aborted:
        print("caught", sent.capacity())
    for _ in await sent.reserve_many(2) or stop:
        pass
    print("again", sent.capacity())


async def cancel(sem: view Semaphore):
    try:
        together:
            await wait(sem)
            await fail() or raise
    except Aborted:
        print("aborted")
"""

DRIVER = """fn main() {
    use tokio::sync::{Mutex, RwLock, Semaphore, SetOnce};
    let item = itertools::EitherOrBoth::Right(7);
    assert_eq!(pair(&item), (1, 7));
    let (sender, _recv) = tokio::sync::mpsc::channel(2);
    let ready = SetOnce::new();
    ready.set(4).unwrap();
    let (m, rw, sem) = (Mutex::new(2), RwLock::new(3), Semaphore::new(2));
    tokio::runtime::Builder::new_current_thread().build().unwrap().block_on(async {
        locks(&m, &rw, &sem).await;
        assert!(m.try_lock().is_ok() && rw.try_write().is_ok());
        let m = crn::Shared::new(std::cell::RefCell::new(m));
        let rw = crn::Shared::new(std::cell::RefCell::new(rw));
        let (changed, watch) = tokio::sync::watch::channel(1);
        let watch = crn::Shared::new(std::cell::RefCell::new(watch));
        changed.send(2).unwrap();
        shared(&m, &rw, &watch).await;
        assert!(m.borrow_mut().try_lock().is_ok() && rw.borrow_mut().try_write().is_ok());
        assert!(!watch.borrow_mut().has_changed().unwrap());
        messages(&sender, &ready).await;
        assert_eq!(sender.capacity(), 2);
        exits(&sender).await;
        cancel(&Semaphore::new(0)).await;
        cancel(&sem).await;
    });
}
"""


def test_conditional_clone(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    """A defaulted type can require more than the visible type promises."""
    monkeypatch.setenv("CARGO_NET_OFFLINE", "true")
    manifest = '[package]\nname = "pairs"\nversion = "0.0.0"\nedition = "2021"\n'
    provider = tmp_path / "pairs"
    (provider / "src").mkdir(parents=True)
    (provider / "Cargo.toml").write_text(manifest)
    (provider / "src/lib.rs").write_text("""use std::marker::PhantomData;

pub struct Ticket;
pub struct Pair<T, U=T>(PhantomData<(T, U)>);
impl<T, U: Into<T> + Clone> Clone for Pair<T, U> {
    fn clone(&self) -> Self { Self(PhantomData) }
}
pub fn issue() -> Pair<Ticket> { Pair(PhantomData) }
pub fn copies<T:Clone>(_: &T) -> i64 { 1 }
""")
    (tmp_path / "Cargo.toml").write_text(
        manifest.replace('"pairs"', '"client"')
        + '\n[workspace]\n[dependencies]\npairs = { path = "pairs" }\n'
    )
    (tmp_path / "src").mkdir()
    (tmp_path / "src/main.rs").write_text("fn main() {}")
    (tmp_path / "src/main.crn").write_text(
        "from rust.pairs import issue, copies\n\ndef main():\n    print(copies(issue()))\n"
    )
    rejected = check(tmp_path, "src/main.crn")
    assert rejected.returncode == 1 and "Clone" in rejected.stderr, rejected.stderr

    (tmp_path / "src/main.crn").write_text(
        "from rust.pairs import issue\n\ndef main():\n    x = clone(issue())\n"
    )
    rejected = check(tmp_path, "src/main.crn")
    assert rejected.returncode == 1 and "does not implement Rust's `Clone`" in rejected.stderr


def test_explicit_crate_copy(tmp_path: Path):
    """A handle can implement Clone without offering a deep copy of the data it points to."""
    imports = ATOMIC + "from rust.std.path import PathBuf\n\n\n"
    main = imports + "def main():\n"
    direct = main + """    token = Arc(AtomicI64(2))
    other = clone(token)
    print(Arc.ptr_eq(token, other))
    copy = clone(PathBuf.new())
    print(copy.is_absolute())
"""
    assert run(tmp_path, direct) == (0, "True\nFalse\n", "")
    refused(tmp_path, main + "    x = clone(AtomicI64(1))\n", "does not implement Rust's `Clone`")
    for expr in ("[PathBuf.new()]", "(PathBuf.new(), 1)", '{"a": [PathBuf.new()]}'):
        refused(tmp_path, main + f"    x = clone({expr})\n", "deep copy of `PathBuf`")
    refused(tmp_path, main + "    x = clone((Arc(AtomicI64(2)), 10))\n", "no deep copy")
    optional = imports + "def copied(x: Arc[AtomicI64] | None):\n    y = clone(x)\n"
    refused(tmp_path, optional, "no deep copy")


def test_nested_copy_bounds(tmp_path: Path):
    """Fields and open parameters need the same deep copy as a collection element."""
    source = """from rust.std.path import PathBuf


class Request:
    path: PathBuf


def copied[T](x: T) -> T:
    return clone(x)


def main():
    path = PathBuf.new()
"""
    refused(tmp_path, source + "    x = copied(path)\n", "deep copy of `PathBuf`")
    refused(tmp_path, source + "    x = clone(Request(path))\n", "`path` cannot be copied")


def test_copy_inherited_fields(tmp_path: Path):
    """Copying the leaf also copies the fields declared by each ancestor, even in other files."""
    base = """from rust.std.path import PathBuf


class Base:
    path: PathBuf


class Middle(Base):
    n: int


"""
    leaf = """class Sub(Middle):
    s: str


def main():
    entry = Sub(PathBuf.new(), 1, "one")
    copy = clone(entry)
"""
    refused(tmp_path, base + leaf, "`path` cannot be copied")
    (tmp_path / "parent.crn").write_text(base, encoding="utf8")
    prefix = "from .parent import Middle\nfrom rust.std.path import PathBuf\n\n\n"
    refused(tmp_path, prefix + leaf, "because it uses `PathBuf` from a Rust crate")
    # Cross-file inheritance allows a callback field, but copying it still needs its own proof.
    parent = base.replace("from rust.std.path import PathBuf\n", "").replace(
        "path: PathBuf", "action: (int, int, int, int, int) -> int"
    )
    (tmp_path / "parent.crn").write_text(parent, encoding="utf8")
    source = """from .parent import Middle


class Sub(Middle):
    s: str


def duplicate(value: Sub) -> Sub:
    return clone(value)
"""
    refused(tmp_path, source, "`action` cannot be copied")


def test_statement_loans(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    """Dropped guards release locks and capacity before the next line, not at function exit."""
    manifest = f"""[package]
name = "statement-loans"
version = "0.0.0"
edition = "2021"

[workspace]
[dependencies]
carnelian-std = {{ path = "{LIBRARY}", features = ["own"] }}
itertools = "=0.14.0"
tokio = {{ version = "=1.55.1", features = ["rt", "sync"] }}
reqwest = {{ version = "=0.12.28", default-features = false }}
"""
    (tmp_path / "Cargo.toml").write_text(manifest, encoding="utf8")
    source = tmp_path / "src/main.crn"
    source.parent.mkdir()
    main = source.with_suffix(".rs")
    main.write_text("fn main() {}")
    subprocess.run(["cargo", "fetch", "--quiet"], cwd=tmp_path, check=True)
    monkeypatch.setenv("CARGO_NET_OFFLINE", "true")
    source.write_text(SOURCE)
    made = to_rust(source)
    main.write_text(made + DRIVER, encoding="utf8")
    target = cargo_build(tmp_path, "--offline")
    name = "statement-loans.exe" if os.name == "nt" else "statement-loans"
    result = subprocess.run([target / name], timeout=10, capture_output=True, check=True)
    assert result.stdout.splitlines() == [
        b"2",
        b"released",
        b"2",
        b"2",
        b"returned 2",
        b"caught 2",
        b"again 2",
        b"closed 0",
        b"aborted",
        b"acquired 2",
        b"closed 2",
        b"aborted",
    ]
    assert not result.stderr

    for line, replacement, reason in [
        ("attempt.previous()", "saved = attempt.previous()", "borrowed slice"),
        ("_ = await m.lock()", "held = await m.lock()", "during cleanup"),
        ("_ = await m.lock()", "_ = await m.lock()\n    print(_)", "during cleanup"),
        ("_ = await m.lock()", "await m.lock()", "must be used"),
        ("_ = await sem.acquire()", "held = await sem.acquire()", "during cleanup"),
        ("for _ in await", "for permit in await", "during cleanup"),
    ]:
        source.write_text(SOURCE.replace(line, replacement))
        failure = check(tmp_path, "src/main.crn")
        assert failure.returncode == 1 and reason in failure.stderr, failure.stderr
