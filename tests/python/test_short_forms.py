"""Alternate spellings of statements and calls with the same meaning in Python."""

import subprocess
import sys
from pathlib import Path

from test_run import run


def matches_python(folder: Path, program: str) -> None:
    """The two implementations print the same lines and finish normally."""
    python = subprocess.check_output([sys.executable, "-c", program + "\nmain()\n"], text=True)
    assert run(folder, program) == (0, python, "")


def test_inline_body(tmp_path: Path):
    """Functions, methods and inner functions accept one simple statement as a body."""
    program = """def step(x: int) -> int: return x + 1


class Counter:
    def next(self, x: int) -> int: return step(x)


def main():
    def twice(x: int) -> int: return step(step(x))
    print(Counter().next(3), twice(3))
"""
    matches_python(tmp_path, program)
    code, _, error = run(tmp_path, program.replace("return x + 1", "if x: return x + 1"))
    assert code == 1 and "main.crn:1:" in error and "syntax:" in error, error


def test_local_parameters(tmp_path: Path):
    """Local functions and lambdas collect arguments and fill omitted defaults alike."""
    program = """def main():
    def inner(y: int = 1) -> int: return y
    def count(*xs: int) -> int: return len(xs)
    f = lambda x, y=10: x + y
    g = lambda *xs: len(xs)
    print(inner(), inner(2), count(), count(3, 4), f(2), f(2, y=4), g(3, 4), g())
"""
    matches_python(tmp_path, program)
    for old, new in [
        ("y: int = 1", "y: int = 1, z: int"),
        ("*xs: int", "*xs: int = 1"),
        ("x, y=10", "x=10, y"),
        ("lambda *xs", "lambda *xs=10"),
    ]:
        code, _, error = run(tmp_path, program.replace(old, new))
        assert code == 1 and "default" in error, (new, error)


def test_local_rebinding(tmp_path: Path):
    """A replacement must not change the defaults of the function on another path."""
    for body in [
        "f = lambda x=1: x\nif flag:\n    f = lambda x=2: x",
        "if flag:\n    f = lambda x=1: x\nelse:\n    f = lambda x=2: x",
        "f = lambda x=1: x\nf = lambda x: x * 10",
        "f = lambda x=1: x\nprint(f())\nf = lambda x=2, y=3: x + y",
    ]:
        lines = body.replace("\n", "\n    ")
        source = f"def main():\n    flag = False\n    {lines}\n    print(f(), flag)\n"
        code, _, error = run(tmp_path, source)
        assert code == 1 and "local parameter list" in error and "panic" not in error, error


def test_bound_defaults(tmp_path: Path):
    """A default reading a local is evaluated at definition and keeps the object itself."""
    program = """def stamp(n: int) -> int:
    print(n)
    return n


def main():
    xs = [1]
    n = 4
    def read(x: int = stamp(n), items: list[int] = xs) -> int:
        return x + len(items)
    fn = lambda x=n, items=xs: x + len(items)
    n = 5
    xs.append(2)
    print(read(), read(), fn(), fn(3), n)
    for i in range(3):
        kept = lambda i=i: i
        print(kept())
"""
    matches_python(tmp_path, program)

    callbacks = """def main():
    fs: list[() -> int] = []
    for i in range(3):
        fs.append(lambda i=i: i)
    for f in fs:
        print(f())
"""
    expected = callbacks.replace("fs: list[() -> int]", "fs")
    python = subprocess.check_output([sys.executable, "-c", expected + "\nmain()\n"], text=True)
    assert run(tmp_path, callbacks) == (0, python, "")


def test_fixed_expansions(tmp_path: Path):
    """Tuple expansion evaluates each source once, among the other values in order."""
    program = """def pair() -> tuple[int, str]:
    print("pair")
    return 2, "three"


def mark(v: int) -> int:
    print(v)
    return v


def show(x: int, y: int, z: str, w: int):
    print(x, y, z, w)


def main():
    p = (2, "three")
    xs = [1, 2, 1]
    show(mark(1), *pair(), mark(4))
    show(1, *p, 4)
    t = (mark(5), *pair(), mark(6), *p)
    print(t[0], t[2], t[3], t[5])
    print(sorted({*xs, 4, *xs}))
"""
    matches_python(tmp_path, program)
    for old, new, why in [
        ("show(1, *p, 4)", "show(1, *p)", "1 too few"),
        ("show(1, *p, 4)", "show(1, *p, 4, 5)", "1 too many"),
        ("*p, 4)", "*xs, 4)", "cannot fill"),
        ("mark(6), *p", "mark(6), *[3, 4]", "known number"),
        ("4, *xs", '4, *["text"]', "type:"),
    ]:
        bad = program.replace(old, new)
        code, _, error = run(tmp_path, bad)
        assert code == 1 and why in error, (new, error)


def test_reads_before_spread(tmp_path: Path):
    """A later expansion can change data read by an earlier argument."""
    program = """class Box:
    v: int
    def __init__(self, v: int): self.v = v


def bump(mutable b: Box, mutable xs: list[int]) -> tuple[int, int]:
    b.v = 99
    xs.append(9)
    return 1, 2


def take(n: int, v: int, a: int, b: int):
    print(n, v, a, b)


def main():
    box = Box(10)
    xs = [1]
    take(len(xs), box.v, *bump(box, xs))
    print(len(xs), box.v)
"""
    python = program.replace("mutable ", "") + "\nmain()\n"
    expected = subprocess.check_output([sys.executable, "-c", python], text=True)
    assert run(tmp_path, program) == (0, expected, "")


def test_spread_across_parameters(tmp_path: Path):
    """A tuple can supply collected, fixed, local and callback parameters alike."""
    program = """def total(a: int, b: int) -> int:
    return a + b


def rest(*items: int):
    print(list(items))


def both(a: int, b: int, *items: int):
    print(a, b, list(items))


def pair() -> tuple[int, int]:
    print(9)
    return 4, 5


def main():
    def inner(a: int, b: int, c: int) -> int: return 100*a + 10*b + c
    p = (1, 2)
    g = total
    print(inner(*p, 3), g(*p))
    rest(*p)
    rest(*p, *pair(), 6)
    both(*p, *pair())
    both(0, *p, 3)
    print([*p], sorted({*p, 3}))
"""
    matches_python(tmp_path, program)
    for bad in ['rest(*(1, "b"))', 'rest(*("x", "y"))', 'rest(*(1, 2), "bad")']:
        code, _, error = run(tmp_path, program.replace("rest(*p)", bad))
        assert code == 1 and "type:" in error, (bad, error)


def test_local_annotation(tmp_path: Path):
    """A local must have a compatible value on every path before the first read."""
    program = """def choose(flag: bool) -> int:
    x: int
    if flag:
        x = 1
    else:
        x = 4
    return x


def main():
    print(choose(True), choose(False))
"""
    matches_python(tmp_path, program)
    for bad in ["pass", 'x = "four"']:
        code, _, error = run(tmp_path, program.replace("x = 4", bad))
        assert code == 1 and "x" in error, error


def test_contextual_names(tmp_path: Path):
    """The subject and the block may refer to names spelled like soft keywords."""
    program = """def pick(match: int, case: int) -> int:
    match match:
        case 1:
            return case
        case _:
            return match


def main():
    match: int = 1
    case = 2
    answer = match + case
    print(pick(match, case), pick(case, match), answer)
"""
    matches_python(tmp_path, program)
    for old, new in [("match match:", "match match"), ("case 1:", "value 1:")]:
        code, _, error = run(tmp_path, program.replace(old, new))
        assert code == 1 and "syntax:" in error, (new, error)


def test_delegation_and_cleanup(tmp_path: Path):
    """Breaking the outer loop closes the inner iterator before the outer finally."""
    code = """def rows() -> yield int:
    try:
        yield 1
        yield 2
    finally:
        print("inner")


def outer() -> yield int:
    try:
        yield from rows()
    finally:
        print("outer")


def main():
    for x in outer():
        print(x)
        break
    print(list(outer()))
"""
    python = code.replace(" -> yield int", "") + "\nmain()\n"
    expected = subprocess.check_output([sys.executable, "-c", python], text=True)
    assert run(tmp_path, code) == (0, expected, "")
    result, _, error = run(tmp_path, code.replace("yield from rows()", "yield from 1"))
    assert result == 1 and "int" in error, error


def test_delegated_failure(tmp_path: Path):
    """Delegation requires the same failure handler as a loop over the source."""
    program = """class Bad(Exception):
    pass


def source() -> yield int raise Bad:
    yield 1
    raise Bad()


def outer() -> yield int raise Bad:
    yield from source() or raise


def main():
    try:
        print(list(outer()))
    except Bad:
        print("caught")
"""
    assert run(tmp_path, program) == (0, "caught\n", "")
    code, _, error = run(tmp_path, program.replace("source() or raise", "source()"))
    assert code == 1 and "Bad" in error, error


def test_error_class_shorthand(tmp_path: Path):
    """Only a class name stands for a constructor; a local error remains a value."""
    program = """class Bad(Exception):
    pass


class Reason(Exception):
    pass


def send(Bad: Bad):
    try:
        raise Bad
    except Exception as e:
        print(str(e))


def main():
    try:
        raise Bad from Reason
    except Bad as e:
        print("caught", str(e))
    send(Bad("kept"))
"""
    matches_python(tmp_path, program)
    bad = program.replace(
        "class Reason(Exception):\n    pass", "class Reason(Exception):\n    n: int"
    )
    code, _, error = run(tmp_path, bad)
    assert code == 1 and "n" in error and "Reason" in error, error


def test_replacement_error_class(tmp_path: Path):
    """The shorthand has the same failure edge as an explicit constructor."""
    program = """class Bad(Exception):
    pass


def parse(text: str) -> int raise Bad:
    return int(text) or raise Bad


def main():
    try:
        print(parse("7"))
        print(parse("no"))
    except Bad:
        print("caught")
"""
    for how in ["Bad", "Bad()"]:
        assert run(tmp_path, program.replace("or raise Bad", f"or raise {how}")) == (
            0,
            "7\ncaught\n",
            "",
        )
    code, _, error = run(tmp_path, program.replace("    pass", "    n: int"))
    assert code == 1 and "Bad" in error and "n" in error, error


def test_ellipsis_statement(tmp_path: Path):
    """An ellipsis stands for an empty statement, not a value."""
    program = "def main():\n    ...\n    print(1)\n"
    classes = "class Empty:\n    ...\n\nclass Bad(Exception):\n    ...\n\n"
    matches_python(tmp_path, classes + program)
    matches_python(tmp_path, program)
    code, _, error = run(tmp_path, program.replace("...", "x = ..."))
    assert code == 1 and "main.crn:2:" in error, error


def test_fresh_defaults(tmp_path: Path):
    """Independent defaults run after supplied arguments on each omission."""
    program = """def stamp(n: int) -> int:
    print(n)
    return n


def main():
    def read(x: int = stamp(2), y: int = stamp(3)) -> int: return x + y
    fn = lambda x=stamp(4): x
    print(read(y=stamp(1)))
    print(read())
    print(fn(), fn())
"""
    assert run(tmp_path, program) == (0, "1\n2\n3\n2\n3\n5\n4\n4\n4 4\n", "")
