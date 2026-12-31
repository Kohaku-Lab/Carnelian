"""Build the string repr table with `python3.13 scripts/printable.py` (Unicode 15.1.0)."""

import sys
import unicodedata
from itertools import pairwise
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TEXT = ROOT / "src/carnelian-rust/backend/rust/helpers/sources/texts/writing/repr/text.rs"
MARK = "/// Python 3.13 printable runs (Unicode 15.1.0), from scripts/printable.py."


def length(n: int) -> str:
    """A length in hexadecimal, with A–P as final digits and a–p as continuing digits."""
    digits = chr(ord("A") + n % 16)
    while n >= 16:
        n //= 16
        digits = chr(ord("a") + n % 16) + digits
    return digits


def table() -> str:
    """Each row starts at a printable character and alternates printable and hidden runs."""
    edges = [n for n in range(1, 0x110000) if chr(n).isprintable() != chr(n - 1).isprintable()]
    rows = [MARK, "const PRINTABLE: &[(u32, &[u8])] = &["]
    for start in range(0, len(edges), 32):
        group = edges[start : start + 32]
        runs = "".join(length(b - a) for a, b in pairwise(group))
        rows.append(f'    ({group[0]}, b"{runs}"),')
    return "\n".join([*rows, "];", ""])


def main() -> None:
    """Replace just the generated table at the end of the Rust helper."""
    if sys.version_info[:2] != (3, 13) or unicodedata.unidata_version != "15.1.0":
        raise SystemExit("Use Python 3.13 with Unicode 15.1.0")
    before, mark, _ = TEXT.read_text(encoding="utf-8").partition(MARK)
    if not mark:
        raise SystemExit(f"Missing table marker in {TEXT}")
    TEXT.write_text(before + table(), encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
