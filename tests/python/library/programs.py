"""Programs that use the standard library, and what they print."""

import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
LIBRARY = ROOT / "src" / "carnelian-rust" / "stdlib"
TESTS = LIBRARY / "tests"


def run(program: Path, *args: str, given: bytes = b"", **variables: str) -> tuple[int, str, str]:
    """Runs a program with this input. Gives its code and texts."""
    command = [sys.executable, "-m", "carnelian", "run", str(program), *args]
    environment = {**os.environ, **variables}
    ran = subprocess.run(command, input=given, env=environment, capture_output=True, check=False)
    said, why = (text.decode().replace("\r\n", "\n") for text in (ran.stdout, ran.stderr))
    return ran.returncode, said, why


def literal(value: object) -> str:
    """A value as a program writes it."""
    match value:
        case str():
            special = {"\\": "\\\\", '"': '\\"'}
            letters = (
                f"\\u{ord(one):04x}" if ord(one) < 32 else special.get(one, one) for one in value
            )
            return f'"{"".join(letters)}"'
        case bytes():
            return 'b"' + "".join(f"\\x{byte:02x}" for byte in value) + '"'
        case list():
            return f"[{', '.join(literal(one) for one in value)}]"
        case tuple():
            return f"({', '.join(literal(one) for one in value)})"
        case _:
            return repr(value)


def lines(folder: Path, head: str, **values: object) -> list[str]:
    """What a program prints, where each `NAME` stands for one of the values."""
    for name, value in values.items():
        head = head.replace(name.upper(), literal(value))
    program = folder / "program.crn"
    program.write_text(head.lstrip(), encoding="utf-8")

    code, said, why = run(program)
    assert code == 0, why
    return said.split("\n")[:-1]
