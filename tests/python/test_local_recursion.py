"""A function inside another can call itself without storing a reference to itself."""

import subprocess
import sys
from pathlib import Path

import pytest
from test_run import run


def test_lifted_names_are_private_and_survive_collisions(tmp_path: Path):
    """Lifted functions keep their own names unless a module binding already uses them."""
    program = """def walk(n: int) -> int:
    return n + 20


def longest(limit: int) -> int:
    def walk(n: int) -> int:
        return limit if n == 0 else 1 + walk(n - 1)

    return walk(3)


def main():
    def fact(n: int) -> int:
        return 1 if n < 2 else n * fact(n - 1)

    print(walk(1), longest(2), fact(4))
"""
    assert run(tmp_path, program) == (0, "21 5 24\n", "")
    (tmp_path / "names.crn").write_text(program, encoding="utf-8")
    subprocess.run(
        [sys.executable, "-m", "carnelian", "build", "names.crn", "-o", "names.rs"],
        cwd=tmp_path,
        check=True,
    )
    rust = (tmp_path / "names.rs").read_text(encoding="utf-8")
    assert "\nfn longest_walk(n: i64, limit: i64) -> i64" in rust
    assert "\nfn fact(n: i64) -> i64" in rust


def test_nested_definition_shadows_without_replacing(tmp_path: Path):
    """A second local definition can use its enclosing function's name."""
    program = """def main():
    def f(n: int) -> int:
        def f(n: int) -> int:
            return n + 1

        return f(n) * 2

    print(f(3))
"""
    assert run(tmp_path, program) == (0, "8\n", "")


def test_calls_use_the_current_environment(tmp_path: Path):
    """The inner definition shadows the outer one and sees the binding at each call."""
    program = """def count(items: list[int]) -> int:
    def count(n):
        if n > 0:
            return count(n - 1) + 1
        return len(items)

    print(count(3))
    items = []
    return count(2)


def main():
    print(count([1, 2]))
"""
    assert run(tmp_path, program) == (0, "5\n2\n", "")


def test_visiting_changes_the_list_being_visited(tmp_path: Path):
    """A recursive call can extend its caller's source between two reads."""
    program = """def visit(mutable items: list[int]):
    def walk(n: int):
        if n == 0:
            items.append(2)
            return
        for item in items:
            print(item)
            if item == 1:
                walk(n - 1)

    walk(1)


def main():
    items = [1]
    visit(items)
    print(items)
"""
    assert run(tmp_path, program) == (0, "1\n2\n[1, 2]\n", "")


def test_returned_function_uses_the_original_object(tmp_path: Path):
    """Aliases of the callback can call it repeatedly after its defining function returns."""
    program = """def paths(children: dict[str, list[str]]) -> (str) -> int:
    def count(name: str) -> int:
        if name not in children:
            return 1
        return 1 + sum(count(child) for child in children[name])

    return count


def main():
    children = {"home": ["docs", "src"]}
    count = paths(children)
    again = count
    print(count("home"))
    children["docs"] = ["index"]
    print(again("home"), count("docs"))
"""
    assert run(tmp_path, program) == (0, "3\n4 2\n", "")


def test_error_leaves_each_call_separately(tmp_path: Path):
    """Every recursive call runs its cleanup before the surrounding handler gets the error."""
    program = """class Done(Exception):
    value: int


def main():
    def walk(n: int) -> int raise Done:
        try:
            if n == 0:
                raise Done(9)
            return walk(n - 1) or raise
        finally:
            print(n)

    try:
        print(walk(2))
    except Done as error:
        print(error.value)
"""
    assert run(tmp_path, program) == (0, "0\n1\n2\n9\n", "")


def test_recursive_producers_close_from_the_inside(tmp_path: Path):
    """Each call has a different position and early closure unwinds just the live ones."""
    program = """def main():
    def visit(n: int) -> yield int:
        try:
            yield n
            if n > 0:
                for child in visit(n - 1):
                    yield child
        finally:
            print("end", n)

    g = visit(3)
    print(next(g), next(g))
    g.close()
"""
    assert run(tmp_path, program) == (0, "3 2\nend 2\nend 3\n", "")


def test_base_cases_and_narrowed_names(tmp_path: Path):
    """Recursive arms alone do not supply a result type, and None makes it optional."""
    program = """def show(start: int | None):
    if start is not None:
        def first(n: int):
            return None if n == 0 else (start if n == 1 else first(n - 1))

        print(first(0), first(2))


def main():
    show(7)
"""
    assert run(tmp_path, program) == (0, "None 7\n", "")


@pytest.mark.parametrize(
    ("source", "message"),
    [
        ("    def f(n: int):\n        return f(n - 1)", "depends on itself"),
        ("    def f(n: int):\n        answer = f(n)\n        return answer", "depends on itself"),
        (
            "    def f(n: int) -> int:\n        if n > 0:\n            return f(n - 1)\n"
            "        f = lambda x: 42\n        return 0",
            "bind the replacement to another name",
        ),
        ("    def f(n: int) -> int:\n        other = f\n        return other(n)", "directly"),
        (
            "    def f(n: int) -> int:\n        return 0 if n == 0 else f(n - 1)\n"
            "    f = lambda n: n",
            "bind the replacement to another name",
        ),
    ],
)
def test_a_recursive_name_needs_a_known_target(tmp_path: Path, source: str, message: str):
    """A cyclic result, a self-reference as data, or a replaced binding needs a repair."""
    code, output, error = run(tmp_path, f"def main():\n{source}\n")
    assert code != 0 and not output and message in error
