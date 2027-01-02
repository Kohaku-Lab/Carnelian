"""Whether a callback passed to another function can still see a later assignment."""

from pathlib import Path

import pytest
from test_run import run

SYNC = """def as_text(f: () -> str) -> str:
    return f()


def as_list(f: () -> int) -> list[int]:
    return [f()]


def record(f: () -> int, mutable out: list[int]):
    out.append(f())


def forward(f: () -> int, mutable out: list[int]):
    record(f, out)


class Runner:
    def run(self, f: () -> int) -> int:
        return f()


def main():
    n = 1
    text = as_text(lambda: str(n))
    items = as_list(lambda: n)
    out: list[int] = []
    record(lambda: n, out)
    forward(lambda: n, out)
    runner = Runner()
    value = runner.run(lambda: n)
    ordered = sorted([2, 1], key=lambda x: x * n)
    mapped = list(map(lambda x: x + n, ordered))
    n = 2
    print(text, items, out, value, ordered, mapped, n)
"""


def test_called_but_not_saved(tmp_path: Path):
    """The callback itself does not escape through the result of invoking it."""
    assert run(tmp_path, SYNC) == (0, "1 [1] [1, 1] 1 [1, 2] [2, 3] 2\n", "")


STORE = """def keep(mutable fs: list[() -> int], f: () -> int):
    fs.append(f)


def forward(mutable fs: list[() -> int], f: () -> int):
    keep(fs, f)


def give(f: () -> int) -> () -> int:
    return f


class Bucket:
    saved: list[() -> int] = []

    def add(mutable self, f: () -> int):
        self.saved.append(f)


def main():
    fs: list[() -> int] = []
    bucket = Bucket()
    if True:
        n = 1
"""


@pytest.mark.parametrize(
    "save,read",
    [
        ("keep(fs, lambda: n)", "fs[0]()"),
        ("def read() -> int:\n            return n\n        keep(fs, read)", "fs[0]()"),
        ("forward(fs, lambda: n)", "fs[0]()"),
        ("bucket.add(lambda: n)", "bucket.saved[0]()"),
        ("fs.append(give(lambda: n))", "fs[0]()"),
    ],
)
def test_saved_across_a_branch(tmp_path: Path, save: str, read: str):
    """A new slot for the same spelling outside the branch still changes the captured name."""
    text = STORE + f"        {save}\n"
    assert run(tmp_path, text + f"    print({read})\n") == (0, "1\n", "")
    line = text.count("\n") + 1
    status, _, error = run(tmp_path, text + f"    n = 2\n    print({read}, n)\n")
    assert status == 1 and f"`n`, assigned again on line {line}" in error, error


TRAIT = """trait Runner:
    def apply(self, mutable fs: list[() -> int], f: () -> int) -> int


class First(Runner):
    def apply(self, mutable fs: list[() -> int], f: () -> int) -> int:
        return f()


class Second(Runner):
    def apply(self, mutable fs: list[() -> int], f: () -> int) -> int:
        return f()


def use(r: any Runner):
    fs: list[() -> int] = []
    n = 1
    k = r.apply(fs, lambda: n)
    n = 2
    print(k, n)


def main():
    use(First())
"""


@pytest.mark.parametrize(
    "signature,body,read,expected",
    [
        ("yield int", "yield f()", "list(s)", "[1]"),
        (
            "() -> int",
            "def inner() -> () -> int:\n        return f\n    return inner()",
            "s()",
            "1",
        ),
        (
            "list[() -> int]",
            "a: list[() -> int] = []\n    b = a\n    a.append(f)\n    return b",
            "s[0]()",
            "1",
        ),
    ],
)
def test_indirect_return(tmp_path: Path, signature: str, body: str, read: str, expected: str):
    """An iterator, nested call or earlier alias can carry the callback out of its recipient."""
    text = f"""def use(f: () -> int) -> {signature}:
    {body}


def main():
    n = 1
    s = use(lambda: n)
"""
    assert run(tmp_path, text + f"    print({read})\n") == (0, expected + "\n", "")
    status, _, error = run(tmp_path, text + f"    n = 2\n    print({read})\n")
    assert status == 1 and "`n`, assigned again" in error, error


@pytest.mark.parametrize(
    "forward",
    [
        "return send(f)",
        "g = f\n    return send(g)",
        "def inner() -> int:\n        return send(f)\n    return inner()",
        "go: () -> int = lambda: send(f)\n    return go()",
    ],
)
def test_external_call_through_wrappers(tmp_path: Path, forward: str):
    """A callback passed to opaque Rust escapes even when no wrapper returns a callback."""
    text = f"""def send(f: () -> int) -> int:
    return f()


def forward(f: () -> int) -> int:
    {forward}


def outer(f: () -> int) -> int:
    return forward(f)


def main():
    n = 1
    result = outer(lambda: n)
    n = 2
    print(result, n)
"""
    assert run(tmp_path, text) == (0, "1 2\n", "")
    opaque = text.replace("    return f()", "    rust:\n        f()")
    status, _, error = run(tmp_path, opaque)
    assert status == 1 and "`n`, assigned again" in error, error


def test_every_possible_method(tmp_path: Path):
    """A method on a trait can retain the callback if any implementation does."""
    assert run(tmp_path, TRAIT) == (0, "1 2\n", "")
    text = TRAIT.replace(
        "        return f()\n\n\ndef use", "        fs.append(f)\n        return f()\n\n\ndef use"
    )
    status, _, error = run(tmp_path, text)
    assert status == 1 and "`n`, assigned again" in error, error
