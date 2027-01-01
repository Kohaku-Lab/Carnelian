"""Names of exceptions and functions that Python sees exactly as written."""

import string
import subprocess
import sys
from pathlib import Path

from test_family_files import write

USE = """import pickle
import string

import carnelian

carnelian.allow_imports()
import kinds
import more

for name in string.ascii_uppercase:
    kind = getattr(kinds, name)
    assert kind.__name__ == name and kind.__module__ == "kinds"
    assert type(pickle.loads(pickle.dumps(kind("message")))) is kind

for fn in (kinds.raised, kinds.add_to, more.raise_child):
    try:
        fn()
    except kinds.A as error:
        print(type(error).__name__, error.message, isinstance(error, ValueError))
"""


def test_single_letter_exceptions(tmp_path: Path):
    """Even a name that PyO3 uses for a type parameter is an exception here and in another file."""
    letters = string.ascii_uppercase
    names = ", ".join(letters)
    kinds = f"export {names}, raised, add_to to python\n\n\n"
    kinds += "class A(ValueError):\n    pass\n\n\n"
    kinds += "".join(f"class {name}(A):\n    pass\n\n\n" for name in letters[1:])
    kinds += 'def raised() raise A:\n    raise A("one")\n\n\n'
    kinds += 'def add_to() raise A:\n    raise B("two")\n'
    more = """from .kinds import A

export Child, raise_child to python


class Child(A):
    pass


def raise_child() raise Child:
    raise Child("three")
"""
    write(tmp_path, {"kinds": kinds, "more": more})
    ran = subprocess.run([sys.executable, "-c", USE], cwd=tmp_path, capture_output=True, text=True)
    assert ran.returncode == 0, ran.stderr
    assert ran.stdout.splitlines() == ["A one True", "B two True", "Child three True"]
