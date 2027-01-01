"""Handwritten and generated Rust agree on thread handoffs and HTTP request handlers."""

import json
import os
import shutil
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from http.client import HTTPConnection
from pathlib import Path

import pytest
from crates import LIBRARY, cargo_build, to_rust
from test_run import run

PROJECTS = Path(__file__).resolve().parents[1] / "projects"


def project(tmp_path: Path, name: str, monkeypatch: pytest.MonkeyPatch) -> Path:
    """A local copy, built without the network once cargo has its crates."""
    folder = shutil.copytree(PROJECTS / name, tmp_path / name)
    subprocess.run(["cargo", "fetch", "--quiet"], cwd=folder, check=True)
    monkeypatch.setenv("CARGO_NET_OFFLINE", "true")
    return folder


def binaries(folder: Path, name: str) -> tuple[Path, Path]:
    """Build both binaries with the same dependencies and warnings as errors."""
    source = folder / "main.crn"
    (folder / "made.rs").write_text(to_rust(source), encoding="utf-8")
    with (folder / "Cargo.toml").open("a", encoding="utf-8") as manifest:
        manifest.write(f'\n[dependencies.carnelian-std]\npath = "{LIBRARY}"\n')
        manifest.write(f'\n[[bin]]\nname = "made-{name}"\npath = "made.rs"\n')
    target = cargo_build(folder, "--offline", "--bins")
    suffix = ".exe" if os.name == "nt" else ""
    return target / f"{name}{suffix}", target / f"made-{name}{suffix}"


def test_two_receivers(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    """The explicit clone makes two receivers; moving them never retains another sender."""
    folder = project(tmp_path, "document_queue", monkeypatch)
    hand, made = binaries(folder, "document-queue")
    for args, expected in [
        ([], b"documents 0 words 0"),
        (["a\x1cb", "", "three   four"], b"documents 3 words 4"),
        (["red blue", "gold", "a b c", ""] * 10, b"documents 40 words 60"),
    ]:
        for program in (hand, made):
            output = subprocess.check_output([program, *args], timeout=10)
            assert output.strip() == expected


def tickets(program: Path) -> list[object]:
    """Send independent loopback requests to the server's ephemeral port."""
    with subprocess.Popen([program], stdout=subprocess.PIPE, text=True) as server:
        try:
            assert server.stdout is not None
            with ThreadPoolExecutor(max_workers=1) as pool:
                line = pool.submit(server.stdout.readline)
                try:
                    address = line.result(timeout=10).strip()
                except TimeoutError:
                    server.terminate()
                    raise
            assert address.startswith("127.0.0.1:")
            results = []
            for name in (None, "Ann", "A&B", "π", None):
                conn = HTTPConnection(address, timeout=5)
                try:
                    if name is None:
                        conn.request("GET", "/issued")
                    else:
                        payload = json.dumps({"name": name})
                        conn.request(
                            "POST", "/tickets", payload, {"Content-Type": "application/json"}
                        )
                    response = conn.getresponse()
                    assert response.status == 200
                    results.append(json.loads(response.read()))
                finally:
                    conn.close()
            return results
        finally:
            server.terminate()


def test_routes_share_state(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    """Every request gets a new body while both handlers share the same counter."""
    folder = project(tmp_path, "tickets", monkeypatch)
    hand, made = binaries(folder, "ticket-counter")
    expected = [
        0,
        {"name": "Ann", "number": 1},
        {"name": "A&B", "number": 2},
        {"name": "π", "number": 3},
        3,
    ]
    assert tickets(hand) == expected
    assert tickets(made) == expected


@pytest.mark.parametrize(
    "payload, message",
    [
        ('panic!("bad task")', "thread panicked: bad task"),
        ('std::panic::panic_any(String::from("oops"))', "thread panicked: oops"),
        ("std::panic::panic_any(17)", "thread panicked"),
    ],
)
def test_failed_join(tmp_path: Path, payload: str, message: str):
    """A thread failure points at the join and does not require a printable payload."""
    code = f"""from rust.std.thread import spawn


def worker() -> int:
    rust:
        {payload}


def main():
    handle = spawn(lambda: worker())
    print(handle.join() or stop)
"""
    status, out, err = run(tmp_path, code)
    assert status != 0 and not out
    assert f"main.crn:11: {message}" in err


def refused(folder: Path, program: str, why: str):
    """The compiler diagnoses the program before Rust sees it."""
    (folder / "main.crn").write_text(program, encoding="utf-8")
    checked = subprocess.run(
        [sys.executable, "-m", "carnelian", "check", "main.crn"],
        cwd=folder,
        capture_output=True,
        encoding="utf-8",
        check=False,
    )
    assert checked.returncode == 1 and why in checked.stderr, checked.stderr


ATOMIC = """from rust.std.sync import Arc
from rust.std.sync.atomic import AtomicI64, Ordering


"""


def test_atomic_effects(tmp_path: Path):
    """A cloned Arc shares the atomic; reading needs no mutable parameter."""
    program = ATOMIC + """def write(mutable x: AtomicI64):
    x.store(3, Ordering.Relaxed)


def bump(mutable counter: Arc[AtomicI64]) -> int:
    other = clone(counter)
    return other.fetch_add(1, Ordering.Relaxed)


def update(mutable counters: list[Arc[AtomicI64]]):
    _ = counters[0].swap(7, Ordering.Relaxed)


def main():
    x = AtomicI64(0)
    write(x)
    c = Arc(AtomicI64(6))
    print(x.load(Ordering.Relaxed), bump(c))
    counters = [c]
    update(counters)
    print(c.load(Ordering.Relaxed))
"""
    assert run(tmp_path, program) == (0, "3 6\n7\n", "")
    for name in ("x", "counter", "counters"):
        field = f"mutable {name}:"
        refused(tmp_path, program.replace(field, f"{name}:"), field)


def test_atomic_entries(tmp_path: Path):
    """Indexing yields a pointer to the counter, including when a dictionary supplies it."""
    code = ATOMIC + """def bump(mutable d: dict[str, Arc[AtomicI64]]) -> int:
    _ = d["k"].fetch_add(2, Ordering.Relaxed)
    return d["k"].load(Ordering.Relaxed)


def use(mutable d: dict[str, Arc[AtomicI64]]) -> int:
    return bump(d)


def main():
    d = {"k": Arc(AtomicI64(2))}
    print(use(d))
"""
    assert run(tmp_path, code) == (0, "4\n", "")
    plain = code.replace("use(mutable d:", "use(d:")
    refused(tmp_path, plain, "mutable d:")
    assert "clone(d)" not in run(tmp_path, plain)[2]
    for sample in (
        plain,
        plain.replace("dict[str, ", "list[")
        .replace('{"k": Arc(AtomicI64(2))}', "[Arc(AtomicI64(2))]")
        .replace('["k"]', "[0]"),
    ):
        copied = sample.replace("return bump(d)", "return bump(clone(d))")
        refused(tmp_path, copied, "cannot make independent atomic values")


def test_shared_counter_is_not_independent(tmp_path: Path):
    """A read is independent of another read, but not of a write through an alias."""
    program = ATOMIC + """def main():
    x = Arc(AtomicI64(4))
    y = clone(x)
    together:
        a = x.load(Ordering.Relaxed)
        b = y.load(Ordering.Relaxed)
    print(a, b)
"""
    assert run(tmp_path, program) == (0, "4 4\n", "")
    for op in ("fetch_add(1, ", "swap(3, "):
        refused(tmp_path, program.replace("x.load(", f"x.{op}"), "one changes it")


def test_thread_collection(tmp_path: Path):
    """A one-shot thread can take a unique list but not a list held elsewhere."""
    program = """from rust.std.thread import spawn


def main():
    words = ["tea", "milk"]
    job = spawn(lambda: len(words))
    print(job.join() or stop)
"""
    status, out, err = run(tmp_path, program)
    assert status == 0 and out.strip() == "2", err
    alias = program.replace("    job =", "    keep = [words]\n    job =")
    refused(tmp_path, alias + "    print(keep)\n", "`keep` still holds it")
    reading = program.replace("    print(job", "    print(words)\n    print(job")
    assert run(tmp_path, reading) == (0, "['tea', 'milk']\n2\n", "")


def test_handler_requirements(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    """The request body comes last and a suspended handler cannot retain local handles."""
    folder = project(tmp_path, "tickets", monkeypatch)
    source = (folder / "main.crn").read_text(encoding="utf-8")
    fields = "mutable counter: State[Arc[AtomicI64]], body: Json[Customer]"
    swapped = "body: Json[Customer], mutable counter: State[Arc[AtomicI64]]"
    refused(folder, source.replace("mutable counter:", "counter:"), "mutable counter:")
    refused(folder, source.replace(fields, swapped), "put it last")
    refused(folder, source.replace("async def issue(", "def issue("), "async function")
    wait = """async def pause() -> int:
    return 0


async def issue("""
    suspended = source.replace("async def issue(", wait)
    suspended = suspended.replace("    number =", "    await pause()\n    number =")
    refused(folder, suspended, "across `await`")


def test_handed_over(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    """All remaining ways to reach a moved receiver are invalidated on every path."""
    folder = project(tmp_path, "document_queue", monkeypatch)
    source = (folder / "main.crn").read_text(encoding="utf-8")
    prefix = source.split("    right =")[0]
    give = "first = spawn(lambda: count(left))"
    for body in (
        f"a = left\n    {give}\n    print(count(a))",
        "a = left\n    first = spawn(lambda: count(a))\n    print(count(left))",
        f"if sender.is_empty():\n        {give}\n    print(left.is_empty())",
        f"for i in range(2):\n        {give}",
        f"try:\n        {give}\n    finally:\n        print(left.is_empty())",
        f"other = lambda: left.is_empty()\n    {give}\n    print(other())",
    ):
        refused(folder, prefix + "    " + body + "\n", "may already have been given away")
    for body in (
        'other = sender\n    drop(sender)\n    other.send("x") or stop',
        'box = Box(sender)\n    drop(sender)\n    box.tx.send("x") or stop',
    ):
        setup = prefix.replace("import Receiver, bounded", "import Receiver, Sender, bounded")
        setup = setup.replace("def main():", "class Box:\n    tx: Sender[str]\n\n\ndef main():")
        refused(folder, setup + "    " + body + "\n", "may already have been given away")
    refused(folder, source.replace("first.join() or stop", "first.join() or raise"), "or stop")
    refused(folder, source.replace("second.join()", "first.join()"), "uses up the `JoinHandle`")
