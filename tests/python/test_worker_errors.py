"""A caller receives the concrete error of the earliest failing job."""

from pathlib import Path

import pytest
from crates import build_extension, to_rust
from test_run import run

BLOCK = """        a = make(-2)
        b = make(-1)
        c = make(0)
    print(a, b, c)"""
BATCH = """    values = [make(x) together for x in [-2, -1, 0]]
    print(values)"""


def protected(job: str, handler: str) -> str:
    """An ordinary handler around one group of work."""
    group = "    together:\n" + BLOCK if job == "block" else BATCH
    lines = "\n".join("    " + line for line in group.splitlines())
    return f"\n\ndef main() raise:\n    try:\n{lines}\n    except {handler}\n"


@pytest.mark.parametrize("job", ["block", "batch"])
@pytest.mark.parametrize("family", ["ValueError", "IndexError", "TypeError", "RuntimeError"])
def test_earliest_error(tmp_path: Path, family: str, job: str):
    """A later failure cannot displace the first one in input order."""
    program = f"""def make(n: int) -> int raise {family}:
    if n <= 0:
        raise {family}(f"bad {{n}}")
    return n
"""
    handler = f"{family} as e:\n        print(str(e))"
    assert run(tmp_path, program + protected(job, handler)) == (0, "bad -2\n", "")


@pytest.mark.parametrize("job", ["block", "batch"])
def test_concrete_worker_error(tmp_path: Path, job: str):
    """A root declaration preserves the actual class and all of its fields."""
    program = """class Bad(Exception):
    n: int
    word: str
    values: list[int]


def make(n: int) -> int raise:
    if n < 0:
        values = [n]
        values.append(5)
        raise Bad(n, "tea", values)
    return n
"""
    handler = """Bad as e:
        print(e.n, e.word, e.values, str(e))
    except Exception:
        print("wrong class")"""
    parallel = program + protected(job, handler)
    serial = program + protected("batch", handler).replace(" together for", " for")
    reference = run(tmp_path, serial)
    assert reference[0] == 0 and reference[1].startswith("-2 tea [-2, 5] Bad("), reference
    assert run(tmp_path, parallel) == reference


@pytest.mark.parametrize(
    "expression", ["make(make(n + row))", "make(n + row - 1) if n == 0 else 0"]
)
def test_more_than_one_error_site(tmp_path: Path, expression: str):
    """A second fallible call in one row still has its own failure path."""
    code = """def make(n: int) -> int raise ValueError:
    if n <= 0:
        raise ValueError(f"bad {n}")
    return n - 1


def main() raise:
    row = 1
    try:
        result = [make(make(n + row)) together for n in [0, -2]]
        print(result)
    except ValueError as e:
        print(str(e))
"""
    code = code.replace("make(make(n + row))", expression)
    assert run(tmp_path, code) == (0, "bad 0\n", "")


def test_error_with_worker_result(tmp_path: Path):
    """The success and failure paths of a worker can both have local handles."""
    code = """class Row:
    cells: list[int]


def rows(n: int) -> list[Row] raise ValueError:
    if n == 0:
        return []
    if n > 5:
        raise ValueError("too many")
    made = [Row([i, n]) for i in range(n)]
    made[0].cells.append(9)
    return made


def main() raise ValueError:
    together:
        a = rows(2) or raise
        b = rows(0) or raise
    a[0].cells.append(1)
    print(a[0].cells, a[1].cells, len(b))
"""
    assert run(tmp_path, code) == (0, "[0, 2, 9, 1] [1, 2] 0\n", "")
    failure = code.replace("a = rows(2)", "a = rows(6)")
    assert run(tmp_path, failure) == (1, "", "too many\n")


@pytest.mark.parametrize("job", ["block", "batch"])
def test_retained_field(tmp_path: Path, job: str):
    """The diagnostic points to the raise rather than just to the caller."""
    program = """class Bad(Exception):
    detail: list[int]


HELD = [1, 2]


def make(n: int) -> int raise:
    if n < 0:
        raise Bad(HELD)
    return n
"""
    code = program + protected(job, "Exception as e:\n        print(str(e))")
    status, _, why = run(tmp_path, code)
    assert status == 1 and "Bad.detail" in why and "raise Bad(HELD)" in why, why
    assert "catch the error" in why and "__worker_" not in why, why


@pytest.mark.parametrize("imported", [False, True])
def test_helper_retained_field(tmp_path: Path, imported: bool):
    """An unsafe helper is named at its own raise, including across imports."""
    helper = """class Bad(Exception):
    detail: list[int]


HELD = [1, 2]


def parse(n: int) -> int raise:
    raise Bad(HELD)
"""
    if imported:
        (tmp_path / "errors0.crn").write_text(helper, encoding="utf-8")
        helper = "from .errors0 import parse\n"
    code = helper + "\n\ndef make(n: int) -> int raise:\n    return parse(n) or raise\n"
    status, _, why = run(tmp_path, code + protected("batch", "Exception:\n        print(0)"))
    where = "errors0.crn:9" if imported else "main.crn:9:"
    assert status == 1 and where in why and "`parse`" in why, why
    assert "Bad.detail" in why and "catch the error" in why, why


@pytest.mark.parametrize("imported", [False, True])
def test_private_worker_error(tmp_path: Path, imported: bool):
    """A local private payload need not be named in a different file."""
    code = """class _Hidden(Exception):
    n: int


def make(n: int) -> int raise:
    raise _Hidden(n)
"""
    if imported:
        (tmp_path / "hidden.crn").write_text(code, encoding="utf-8")
        code = "from .hidden import make\n"
    result = run(tmp_path, code + protected("batch", "Exception as e:\n        print(str(e))"))
    if imported:
        assert result[0] == 1 and "_Hidden" in result[2] and "private" in result[2], result
    else:
        assert result == (0, "_Hidden(n=-2)\n", "")


@pytest.mark.parametrize("job", ["block", "batch"])
def test_method_failure(tmp_path: Path, job: str):
    """A worker can call a method which reads a field and may fail."""
    code = """class Reader:
    text: str

    def number(self, n: int) -> int raise ValueError:
        if n < 0:
            raise ValueError(f"{self.text}: {n}")
        return int(self.text) or raise


def make(n: int) -> int raise ValueError:
    one = Reader("123")
    return one.number(n) or raise
"""
    assert run(tmp_path, code + protected(job, "ValueError as e:\n        print(str(e))")) == (
        0,
        "123: -2\n",
        "",
    )


@pytest.mark.parametrize("held", [False, True])
def test_method_override(tmp_path: Path, held: bool):
    """An imported helper may call a method supplied in the importing file."""
    helper = """class Reader:
    text: str

    def number(self, n: int) -> int raise:
        raise ValueError(self.text)


def read(one: any Reader, n: int) -> int raise:
    return one.number(n) or raise
"""
    (tmp_path / "readers.crn").write_text(helper, encoding="utf-8")
    code = """from .readers import Reader, read


class Bad(Exception):
    values: list[int]


HELD = [9]


class Child(Reader):
    def number(self, n: int) -> int raise:
        raise Bad([n])


def make(n: int) -> int raise:
    return read(Child("123"), n) or raise
"""
    if held:
        code = code.replace("Bad([n])", "Bad(HELD)")
    result = run(tmp_path, code + protected("batch", "Exception as e:\n        print(str(e))"))
    if held:
        assert result[0] == 1 and "Child.number" in result[2] and "Bad.values" in result[2], result
    else:
        assert result == (0, "Bad(values=[-2])\n", "")


def test_multiple_worker_families(tmp_path: Path):
    """The suggested root declaration accepts every family raised by the job."""
    code = """def make(n: int) -> int raise ValueError, IndexError:
    if n < 0:
        raise ValueError("bad")
    raise IndexError("none")
""" + protected("batch", "Exception as e:\n        print(str(e))")
    status, _, why = run(tmp_path, code)
    assert status == 1 and "only one kind of error" in why and "write just `raise`" in why, why
    assert run(tmp_path, code.replace("raise ValueError, IndexError:", "raise:")) == (
        0,
        "bad\n",
        "",
    )


def test_self_cause(tmp_path: Path):
    """A rethrow cannot hand over the same payload twice through different names."""
    code = """def make(n: int) -> int raise ValueError:
    try:
        raise ValueError(str(n))
    except ValueError as error:
        other = error
        raise other from error
"""
    status, _, why = run(tmp_path, code + protected("batch", "ValueError:\n        print(1)"))
    assert status == 1 and "ValueError.cause" in why and "same error" in why, why


def test_changed_payload(tmp_path: Path):
    """A handler can replace a fresh field before passing the error on."""
    code = """class Bad(Exception):
    values: list[int]


HELD = [1, 2]


def load(n: int) -> int raise:
    raise Bad([n])


def make(n: int) -> int raise:
    try:
        return load(n) or raise
    except Exception as error:
        if isinstance(error, Bad):
            error.values = HELD
        raise
"""
    status, _, why = run(tmp_path, code + protected("block", "Exception:\n        print(0)"))
    assert status == 1 and "Bad.values" in why and "`make`" in why, why


def test_unknown_worker_cause(tmp_path: Path):
    """The untracked package error is reported where it becomes a cause."""
    code = """from rust.regex import Regex


def make(n: int) -> int raise ValueError:
    pattern = Regex("[") or raise ValueError("bad regex")
    return len(pattern.as_str())


def main() raise:
    rows = [make(x) if x < 0 else 0 together for x in [-1, 0]] or raise
    print(rows)
"""
    status, _, why = run(tmp_path, code)
    assert status == 1 and "main.crn:5:" in why and "ValueError.cause" in why, why
    assert "regex::Error" in why and "catch the error" in why, why


def test_python_worker_cause(tmp_path: Path):
    """A Python caller sees the original OS error, not a string with its message."""
    source = tmp_path / "failed_jobs.crn"
    code = """from rust.std.fs import read_to_string

export make, block, batch to python


def make(path: str) -> int raise ValueError:
    try:
        text = read_to_string(path)
        return len(text)
    except IoError as error:
        raise ValueError("unreadable") from error


def block(path: str) -> int raise ValueError:
    together:
        a = make(path) or raise
        b = make(path) or raise
    return a + b


def batch(path: str) -> int raise ValueError:
    values = [make(p) together for p in [path, path]] or raise
    return sum(values)
"""
    source.write_text(code, encoding="utf-8")
    module = build_extension("failed_jobs", to_rust(source))
    missing = str(tmp_path / "missing.txt")
    results = []
    for function in (module.make, module.block, module.batch):
        with pytest.raises(ValueError, match="unreadable") as caught:
            function(missing)
        cause = caught.value.__cause__
        assert isinstance(cause, OSError)
        results.append((type(cause), cause.args, str(cause)))
    assert results[0] == results[1] == results[2]


def test_python_typed_failure(tmp_path: Path):
    """The first worker's own error and its fields survive a root declaration."""
    source = tmp_path / "exported_jobs.crn"
    source.write_text(
        """export Bad, make, block, batch to python


class Bad(Exception):
    label: str
    values: list[int]


def make(n: int) -> int raise:
    if n < 0:
        raise Bad(f"bad {n}", [n, 1])
    return n


def block(n: int) -> int raise:
    together:
        a = make(n) or raise
        b = make(-1) or raise
    return a + b


def batch(n: int) -> int raise:
    rows = [make(x) together for x in [n, -1]] or raise
    return sum(rows)
""",
        encoding="utf-8",
    )
    module = build_extension("exported_jobs", to_rust(source))
    for function in (module.make, module.block, module.batch):
        with pytest.raises(module.Bad) as caught:
            function(-2)
        assert caught.value.label == "bad -2"
        assert caught.value.values == [-2, 1]
        assert caught.value.__cause__ is None


def test_worker_parse_family(tmp_path: Path):
    """The parser's more specific failure is caught before its family."""
    code = """def convert(text: str) -> int raise ValueError:
    return int(text) or raise


def main() raise:
    try:
        values = [convert(text) together for text in ["bad", "also bad"]]
        print(values)
    except ParseError as error:
        print("parse", str(error))
    except ValueError:
        print("family")
"""
    reference = run(tmp_path, code.replace(" together for", " for"))
    assert reference[0] == 0 and reference[1].startswith('parse "bad"'), reference
    assert run(tmp_path, code) == reference


def test_drains_before_handler(tmp_path: Path):
    """The other worker completes before the caller handles the first error."""
    code = """from std.time import sleep


def work(n: int) -> int raise ValueError:
    if n == 2:
        sleep(0.02)
        print("completed")
    raise ValueError(f"bad {n}")


def main() raise:
    try:
        together:
            a = work(1)
            b = work(2)
            c = work(3)
        print(a, b, c)
    except ValueError as e:
        print(str(e))
"""
    assert run(tmp_path, code) == (0, "completed\nbad 1\n", "")


@pytest.mark.parametrize("imported", [False, True])
@pytest.mark.parametrize("job", ["batch", "block"])
def test_recursive_helper(tmp_path: Path, imported: bool, job: str):
    """An error keeps its class across recursive calls and file boundaries."""
    helper = """def parse(n: int) -> int raise ValueError:
    if n < 0:
        return next_one(n + 1) or raise
    raise ValueError(f"no {n}")


def next_one(n: int) -> int raise ValueError:
    return parse(n) or raise


"""
    if imported:
        (tmp_path / "helpers.crn").write_text(helper, encoding="utf-8")
        helper = "from .helpers import parse as load\n\n\n"
    target = "load" if imported else "parse"
    code = helper + f"def make(n: int) -> int raise ValueError:\n    return {target}(n) or raise\n"
    assert run(tmp_path, code + protected(job, "ValueError as e:\n        print(str(e))")) == (
        0,
        "no 0\n",
        "",
    )


def test_python_family_chain(tmp_path: Path):
    """Each Python cause has the same type and message as in an ordinary call."""
    source = tmp_path / "family_jobs.crn"
    source.write_text(
        """export load, block, batch to python


def parse(text: str) -> int raise ValueError:
    try:
        return int(text) or raise
    except ValueError as error:
        raise ValueError("invalid number") from error


def load(text: str) -> int raise RuntimeError:
    try:
        return parse(text) or raise
    except ValueError as error:
        raise RuntimeError("invalid line") from error


def block(text: str) -> int raise RuntimeError:
    together:
        a = load(text) or raise
        b = load("7") or raise
    return a + b


def batch(text: str) -> int raise RuntimeError:
    values = [load(t) together for t in [text, "7"]] or raise
    return sum(values)
""",
        encoding="utf-8",
    )
    module = build_extension("family_jobs", to_rust(source))
    results = []
    for function in (module.load, module.block, module.batch):
        with pytest.raises(RuntimeError, match="invalid line") as caught:
            function("x7")
        error = caught.value
        chain = []
        while error is not None:
            chain.append((type(error), error.args, str(error)))
            error = error.__cause__
        results.append(chain)
    assert len(results[0]) == 3
    assert results[0][1][0] is ValueError and results[0][1][2] == "invalid number"
    assert "x7" in results[0][2][2]
    assert results[0] == results[1] == results[2]
