"""A guard introduced in a branch stays in that branch, including on an early exit."""

from pathlib import Path
from textwrap import indent

import pytest
from test_run import run

MODEL = """class Guard:
    n: int = 0

    def __enter__(self) -> Guard:
        return self

    def __exit__(mutable self):
        self.n += 1


class Box:
    items: list[Value] = []


enum Value:
    Size(n: int)
    Text(s: str)
    Many(box: Box)


def visit(read: bool, mutable rows: list[Value]) -> int:
"""

READ = """match rows[0]:
    case Value.Text(text):
        return len(text)
    case Value.Many(box):
        return len(box.items)
    case _:
        return 0"""

WRITE = """match rows[0]:
    case Value.Many(box):
        box.items.append(rows[1])
        return 1
    case _:
        return 0"""

MAIN = """


def main():
    rows = [Value.Many(Box()), Value.Size(4)]
    print(visit(False, rows))
    print(visit(True, rows))
    text = [Value.Text("read")]
    print(visit(True, text))
"""


@pytest.mark.parametrize(
    "arms",
    [
        "match read:\n    case True:\n{read}\n    case _:\n{write}",
        "if read:\n{read}\nelse:\n{write}",
        "if read:\n{read}\nelif not read:\n{write}\nreturn 0",
        "if read:\n{read}\n" + WRITE,
        "while read:\n{read}\n" + WRITE,
        "for i in range(1 if read else 0):\n{read}\n" + WRITE,
        'try:\n    if not read:\n        raise ValueError("write")\n'
        "{read}\nexcept ValueError:\n{write}",
        "try:\n    if read:\n{nested}\nfinally:\n    pass\n" + WRITE,
        "guard = Guard()\nwith guard as held:\n    if read:\n{nested}\n" + WRITE,
    ],
    ids=["match", "if", "elif", "after", "while", "for", "except", "finally", "with"],
)
def test_read_name_is_local_to_its_block(tmp_path: Path, arms: str):
    """Use both sides: the other branch needs a new borrow of the very same list."""
    prefix = "        " if arms.startswith("match") else "    "
    body = arms.format(
        read=indent(READ, prefix), write=indent(WRITE, prefix), nested=indent(READ, "        ")
    )
    source = MODEL + indent(body, "    ") + MAIN
    assert run(tmp_path, source) == (0, "1\n1\n4\n", "")
