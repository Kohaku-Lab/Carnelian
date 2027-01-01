"""Behavior and cost of one-pass consumers with fixed or live inputs."""

from pathlib import Path

import pytest
from test_tuple_sources import run


def test_text_choices(tmp_path: Path):
    """Cross all five kinds of string lookup without extending a container loan."""
    lefts = ["local", "xs[0]", 'd["k"]', "b.name", "arg"]
    rights = ['"open"', *lefts[:-1]]
    checks = [f'    print({left} in ({right}, "done"))' for left in lefts for right in rights]
    code = (
        """class Box:
    name: str


def test(arg: str, xs: list[str], d: dict[str, str], b: Box):
    local = "open"
"""
        + "\n".join(checks)
        + """


def main():
    test("open", ["open"], {"k": "open"}, Box("open"))
"""
    )
    run(tmp_path, code, "True\n" * 25)


def test_destination_type(tmp_path: Path):
    """Expected item types cross literals, names and computed tuples alike."""
    run(
        tmp_path,
        """class Base:
    x: int


class Sub(Base):
    y: int


def main():
    ns = (2, 3)
    fs: list[float] = [1.0]
    fs.extend(ns)
    fs += (4, 5)
    fs[1:2] = (9,)
    print(fs, [1.0, *(2, 3)])
    narrow: list[i32] = [1]
    narrow.extend((2, 3))
    optional: list[int | None] = [None]
    optional.extend(ns)
    print(narrow, optional)
    bs: list[Base] = [Base(1)]
    subs = (Sub(2, 3), Sub(4, 5))
    bs.extend(subs)
    us: list[int | str] = [1]
    us.extend((2, "a"))
    nested: list[list[int]] = [[1]]
    nested.extend(([], []))
    print(bs[2].x, us, nested)
""",
        "[1.0, 9.0, 3.0, 4.0, 5.0] [1.0, 2.0, 3.0]\n[1, 2, 3] [None, 2, 3]\n"
        "4 [1, 2, 'a'] [[1], [], []]\n",
    )


def test_sources(tmp_path: Path):
    """Mutating consumers can read all source shapes and the initial contents of themselves."""
    run(
        tmp_path,
        """from std.collections import Counter, Deque


def values() -> yield int:
    yield 8


def main():
    xs = [0]
    xs.extend(xs)
    xs.extend({1: 9})
    xs.extend({2})
    xs.extend(range(3, 5))
    xs.extend(b"a")
    xs.extend(values())
    xs.extend([x + 1 for x in (1, 2)])
    s = {0}
    s.update(s)
    s.update({1: 9})
    s.update(range(2, 5))
    s.update(b"a")
    s.update(values())
    print(xs, sorted(s))
    letters = ["q"]
    letters.extend("ab")
    chars = {"q"}
    chars.update("ab")
    print(letters, sorted(chars), "-".join("ab"))
    c = Counter((1, 2, 1))
    q = Deque(range(3))
    print(c[1], q.pop())
""",
        "[0, 0, 1, 2, 3, 4, 97, 8, 2, 3] [0, 1, 2, 3, 4, 8, 97]\n"
        "['q', 'a', 'b'] ['a', 'b', 'q'] a-b\n2 2\n",
    )


def test_reverse_and_pairs(tmp_path: Path):
    """Read reverse insertion order, including deletion, and update from computed pairs."""
    run(
        tmp_path,
        """def main():
    d = {1: 10, 2: 20}
    p = ((3, 30), (4, 40))
    d.update(p[1:])
    d.update(((5, 50),) + ((6, 60),))
    ok = True
    d.update(((7, 70),) if ok else ((8, 80),))
    del d[2]
    print(list(reversed(d)), list(reversed(d.values())))
    print(list(reversed("a海")), list(reversed(b"ab")))
""",
        "[7, 6, 5, 4, 1] [70, 60, 50, 40, 10]\n['海', 'a'] [98, 97]\n",
    )


@pytest.mark.parametrize("width,bits", [("i32", 31), ("i64", 63), ("bigint", 160)])
def test_range_widths(tmp_path: Path, width: str, bits: int):
    """Neither the distance nor the reversed step has to fit in the working width."""
    low = -(2**bits)
    high = 2**bits - 1
    run(
        tmp_path,
        f"""def main():
    print(2 in range(5), 3 not in range(8, -3, -2), 4 in range(8, -3, -2))
    print({high - 1} in range({low}, {high}, 2), -1 in range({high}, {low}, {low}))
    print(list(reversed(range(2, 11, 4))), list(reversed(range(9, 1, -3))))
    print(list(reversed(range({high}, {low}, {low}))))
    for x in reversed(range({low}, {high}, 2)):
        print(x)
        break
""",
        "True True True\nTrue True\n[10, 6, 2] [3, 6, 9]\n" f"[-1, {high}]\n{high - 1}\n",
        "--int",
        width,
    )


@pytest.mark.parametrize("width", ["i32", "i64", "bigint"])
def test_range_matrix(tmp_path: Path, width: str):
    """Compare seven needle types in three test positions against Python integers."""
    needles = ("int", "i32", "i64", "u8", "u64", "usize", "bigint")
    lines = ["def main():"]
    expected = []
    for i, name in enumerate(needles):
        x = f"x{i}"
        lines.append(f"    {x}: {name} = 2")
        lines.append(f"    print({x} in range(5), {x} not in range(7, 0, -2), 1 < {x} in range(5))")
        lines.append(
            f"    print({x} not in range(5), {x} in range(7, 0, -2), 0 < {x} not in range(5))"
        )
        n = 2
        expected.extend(
            [
                (n in range(5), n not in range(7, 0, -2), 1 < n in range(5)),
                (n not in range(5), n in range(7, 0, -2), 0 < n not in range(5)),
            ]
        )
    answer = "".join(" ".join(map(str, row)) + "\n" for row in expected)
    run(tmp_path, "\n".join(lines) + "\n", answer, "--int", width)


def test_counter_mapping_and_set_source(tmp_path: Path):
    """Preserve counts, including zero and negative, and widen items after reading the set."""
    run(
        tmp_path,
        """from std.collections import Counter


def main():
    counts = {"a": 3, "b": 2}
    c = Counter(counts)
    c.update({})
    print(c["a"], c["b"], c.total())
    c.update({"a": -3, "b": -4})
    print(c["a"], c["b"], c.total(), counts["a"])
    fs: list[float] = [0.5]
    fs.extend({3})
    print(fs)
""",
        "3 2 5\n0 -2 -2 3\n[0.5, 3.0]\n",
    )


def test_chain_order(tmp_path: Path):
    """Range operands are not read when an earlier comparison fails."""
    run(
        tmp_path,
        """def mark(n: int) -> int:
    print(n)
    return n


def main():
    print(mark(1) < mark(2) in range(mark(5)))
    print(mark(7) < mark(4) not in range(mark(6)))
""",
        "1\n2\n5\nTrue\n7\n4\nFalse\n",
    )


def test_mutable_result(tmp_path: Path):
    """Only the outer function raises. The callback changes its argument and returns None."""
    run(
        tmp_path,
        """class Outer(Exception):
    pass


class Box:
    n: int


def bump(mutable b: Box) -> None:
    b.n += 1


def make(ok: bool) -> ((mutable Box) -> None) raise Outer:
    if ok:
        return bump
    raise Outer("bad")


def main():
    f = make(True) or stop
    b = Box(3)
    f(b)
    print(b.n)
""",
        "4\n",
    )


def test_iterator_result(tmp_path: Path):
    """The error belongs to the caller of make, not to the iterator it returns."""
    run(
        tmp_path,
        """class Outer(Exception):
    pass


def values() -> yield int:
    yield 1


def make(ok: bool) -> (Iterator[int]) raise Outer:
    if ok:
        return values()
    raise Outer("bad")


def main():
    items = make(True) or stop
    print(list(items))
""",
        "[1]\n",
    )
