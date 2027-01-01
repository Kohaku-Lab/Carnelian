"""Text and byte prefixes and suffixes chosen from a tuple."""

from pathlib import Path

from test_run import run


def test_tuple_candidates(tmp_path: Path):
    """Each expression runs once, even after a matching candidate."""
    program = """def note(text: str) -> str:
    print(text)
    return text


def main():
    print(note("café").startswith((note("ca"), note("end"))))
    suffixes = ("z", "é")
    print("café".endswith(suffixes), "".startswith(suffixes))
    print(b"abc".startswith((b"x", b"ab")), b"abc".endswith((b"x", b"")))
"""
    assert run(tmp_path, program) == (0, "café\nca\nend\nTrue\nTrue False\nTrue True\n", "")


def test_all_parts_must_match_the_receiver_type(tmp_path: Path):
    """A wrong later choice is still a type error."""
    code, out, why = run(tmp_path, 'def main():\n    print("ok".endswith(("k", 2)))\n')
    assert code == 1 and not out and "tuple of str" in why
