"""Bounded replacement of characters and bytes, including empty patterns."""

import subprocess
import sys
from pathlib import Path

from test_run import run


def test_counts_and_empty_patterns(tmp_path: Path):
    """Empty text matches between characters, while empty bytes match between bytes."""
    program = """def main():
    for n in [-2, 0, 1, 2, 3, 9223372036854775807]:
        print("aé".replace("", "*", count=n), "aaaaa".replace("aa", "x", n))
        print(b"abc".replace(b"", b"!", n), b"ababa".replace(b"ab", b"c", n))
"""
    expected = subprocess.check_output(
        [sys.executable, "-X", "utf8", "-c", program + "\nmain()"], encoding="utf-8"
    )
    assert run(tmp_path, program) == (0, expected, "")
