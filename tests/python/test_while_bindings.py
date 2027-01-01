"""Each evaluation of an assignment in a while condition has its own observable effects."""

from pathlib import Path

from test_run import run


def test_while_captures(tmp_path: Path):
    """Stored local functions, lambdas and generators remember their own turn."""
    source = """def main():
    fs: list[() -> int] = []
    gs: list[Iterator[int]] = []
    n = 3
    while (x := n):
        def read() -> int:
            return x
        fs.append(read)
        fs.append(lambda: x)
        gs.append((x + k for k in range(1)))
        n -= 1
    print([f() for f in fs])
    for g in gs:
        print(list(g))
"""
    assert run(tmp_path, source) == (0, "[3, 3, 2, 2, 1, 1]\n[3]\n[2]\n[1]\n", "")


def test_while_wait(tmp_path: Path):
    """Awaited tests can fail into an enclosing handler or propagate to the caller."""
    source = """class End(Exception):
    pass


async def read(n: int) -> int raise End:
    if n == 0:
        raise End()
    return n - 1


async def consume() raise End:
    n = 2
    while (value := await read(n) or raise):
        print(value)
        n -= 1
    print(value)


async def main():
    await consume() or stop
    try:
        while (item := await read(0)):
            print(item)
    except End:
        print("end")
    while (done := await read(1) or stop):
        print(done)
    print(done)
"""
    assert run(tmp_path, source) == (0, "1\n0\nend\n0\n", "")


def test_while_not_narrowed_after_break(tmp_path: Path):
    """The test may have failed on the first visit, so the full type remains."""
    source = """def read() -> int | None:
    return 0


def main():
    while (value := read()) is not None:
        break
    print(value + 1)
"""
    code, out, err = run(tmp_path, source)
    assert code and not out and "may be None" in err
