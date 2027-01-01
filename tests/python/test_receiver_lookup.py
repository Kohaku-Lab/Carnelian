"""Only the type of the current receiver determines a method or an indexed assignment."""

from pathlib import Path

import pytest
from crates import to_rust
from test_crate_checks import check
from test_run import run

NEIGHBOR = """class Neighbor:
    def items(self) -> list[int]:
        return [15]

    def __getitem__(self, key: str) -> int:
        return 17

    def __setitem__(mutable self, key: str, value: int):
        pass
"""

LOOKUP = """from .nearby import marker


def read(mutable data: dict[str, int]) -> dict[str, int]:
    print("receiver")
    return data


def key() -> str:
    print("key")
    return "tea"


def amount() -> int:
    print("value")
    return 7


def show(near: dict[str, int] | None):
    if near is None:
        return
    for name, value in near.items():
        print(name, value)


def main():
    data = {"tea": marker()}
    show(data)
    show(None)
    read(data)[key()] = amount()
    print(read(data)[key()])
    for name, value in read(data).items():
        print(name, value)
"""


def test_receiver_evaluated_once(tmp_path: Path):
    """An unrelated class in an imported module cannot change the caller or its evaluation order."""
    main = tmp_path / "main.crn"
    main.write_text(LOOKUP, encoding="utf8")
    generated = []
    for neighbor in ("", NEIGHBOR):
        (tmp_path / "nearby.crn").write_text(
            "def marker() -> int:\n    return 3\n\n\n" + neighbor, encoding="utf8"
        )
        generated.append(to_rust(main))
        code, out, wrong = run(tmp_path, LOOKUP)
        assert code == 0 and not wrong, wrong
        assert out.splitlines() == [
            "tea 3",
            "value",
            "receiver",
            "key",
            "receiver",
            "key",
            "7",
            "receiver",
            "tea 7",
        ]
    assert generated[0] == generated[1]


def test_narrowed_and_custom_methods(tmp_path: Path):
    """Method lookup accepts guarded fields and still calls a class's real method."""
    source = "from std.collections import Heap\n\n\n" + NEIGHBOR + """

class Shelf:
    near: dict[str, int] | None


def main():
    shelf = Shelf({"tea": 4})
    if shelf.near is not None:
        print(list(shelf.near.keys()), list(shelf.near.values()))
        print(dict(shelf.near.items()))
    print(list(Neighbor().items()))
    print(list({"milk": 2}.items()))
"""
    code, out, wrong = run(tmp_path, source)
    assert code == 0 and not wrong, wrong
    assert out.splitlines() == ["['tea'] [4]", "{'tea': 4}", "[15]", "[('milk', 2)]"]


def test_dictionary_inputs(tmp_path: Path):
    """A dictionary is copied; an explicit view must supply pairs instead."""
    source = """from rust.std.collections import BTreeMap


def main():
    data = {"tea": 3}
    copy = dict(data)
    data["tea"] = 5
    print(copy, dict(data.items()))
    pairs = {("milk", 2): 9}
    print(dict(pairs.keys()))
    counts: BTreeMap[str, int] = BTreeMap()
    counts.insert("tea", 4)
    for value in counts.values():
        print(value)
"""
    code, out, wrong = run(tmp_path, source)
    assert code == 0 and not wrong, wrong
    assert out.splitlines() == ["{'tea': 3} {'tea': 5}", "{'milk': 2}", "4"]

    bad = source.replace("dict(data.items())", "dict(data.keys())")
    (tmp_path / "main.crn").write_text(bad, encoding="utf8")
    result = check(tmp_path, "main.crn")
    assert result.returncode == 1 and "`dict` needs a dict or key-value pairs" in result.stderr


@pytest.mark.parametrize(
    "line", ['missing()["a"] = 3', "for pair in missing().items():\n        pass"]
)
def test_bad_receiver_reported_once(tmp_path: Path, line: str):
    """A bad call on the left has the same single diagnostic with or without the class."""
    messages = []
    for neighbor in ("", NEIGHBOR):
        program = "def main():\n    " + line + "\n\n\n" + neighbor
        (tmp_path / "main.crn").write_text(program, encoding="utf8")
        result = check(tmp_path, "main.crn")
        assert result.returncode == 1 and result.stderr.count("main.crn:") == 1, result.stderr
        assert "missing" in result.stderr and "no list" not in result.stderr
        messages.append(result.stderr)
    assert messages[0] == messages[1]
