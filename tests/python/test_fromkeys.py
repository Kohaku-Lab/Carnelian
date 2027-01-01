"""A dictionary made from keys, with a single initial value."""

from pathlib import Path

from test_run import run


def test_duplicates_order_and_sharing(tmp_path: Path):
    """Overwriting a key does not move it. Every key refers to the same mutable value."""
    program = """def main():
    keys = ["b", "a", "b"]
    d = dict.fromkeys(keys, [])
    d["a"].append(1)
    print(d)
    t: dict[str, list[int]] = dict.fromkeys(keys, [])
    t["b"].append(8)
    print(t["a"])
    defaults: dict[str, int | None] = dict.fromkeys(keys)
    defaults["a"] = 9
    print(defaults)
    blank = dict.fromkeys(keys)
    print(blank, blank["b"])
"""
    expected = "{'b': [1], 'a': [1]}\n[8]\n{'b': None, 'a': 9}\n{'b': None, 'a': None} None\n"
    assert run(tmp_path, program) == (0, expected, "")


def test_a_stored_none_is_not_an_extra_optional_layer(tmp_path: Path):
    """Both missing and present keys return None. Reading a value still runs its effects."""
    program = """def note(key: str) -> str:
    print(key)
    return key


def main():
    d = dict.fromkeys(["b", "a", "b"])
    x = d.get("a")
    print(x is None, d.get("z") is None)
    print(d.get("a"), d.get("z"), d.get("b", None))
    print(d["b"] is None, d["b"] is not None)
    print(d.get(note("z")) is None)
    print(list(d.values()))
    print(d.pop("a"), d.pop("z", None))
    print(d.pop("b") is None, len(d))
    print(d.setdefault("t"), d)
"""
    expected = "True True\nNone None None\nTrue False\nz\nTrue\n[None, None]\n"
    expected += "None None\nTrue 0\nNone {'t': None}\n"
    assert run(tmp_path, program) == (0, expected, "")


def test_value_precedes_iteration(tmp_path: Path):
    """The second expression runs once even for an empty source."""
    program = """def note(n: int) -> int:
    print(n)
    return n


def main():
    print(dict.fromkeys((note(i) for i in range(note(2))), note(9)))
    empty: dict[str, int] = dict.fromkeys([], note(3))
    print(empty)
"""
    assert run(tmp_path, program) == (0, "2\n9\n0\n1\n{0: 9, 1: 9}\n3\n{}\n", "")


def test_fromkeys_needs_keys(tmp_path: Path):
    """The static call gives an example rather than failing in Rust."""
    code, out, err = run(tmp_path, "def main():\n    print(dict.fromkeys())\n")
    assert code == 1 and not out and "dict.fromkeys(keys, value)" in err
