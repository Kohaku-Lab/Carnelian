"""Make names.bin with Python 3.14 and a local copy of the Unicode 16.0.0 alias list.

python generate.py NameAliases.txt
https://www.unicode.org/Public/16.0.0/ucd/NameAliases.txt

The index holds the byte offset of every 32nd name and a final end offset.
Each entry has a shared prefix length, suffix length, code point and ASCII suffix.
The first name of each block is complete. CJK unified ideographs have numeric names.
"""

import os
import sys
import unicodedata
from pathlib import Path


def names(aliases: Path) -> dict[str, int]:
    """The single-character names and aliases accepted by Python."""
    lines = aliases.read_text(encoding="utf-8").splitlines()
    assert unicodedata.unidata_version == "16.0.0" and lines[0] == "# NameAliases-16.0.0.txt"
    found = {}
    for i in range(0x110000):
        name = unicodedata.name(chr(i), "")
        if name and not name.startswith("CJK UNIFIED IDEOGRAPH-"):
            found[name] = i

    for line in lines:
        if line and not line.startswith("#"):
            code, alias, _ = line.split(";")
            assert unicodedata.lookup(alias) == chr(int(code, 16))
            found[alias] = int(code, 16)
    return found


def encode(table: dict[str, int]) -> bytes:
    """Sorted blocks, each decodable on its own."""
    starts = []
    data = bytearray()
    previous = ""
    for i, (name, code) in enumerate(sorted(table.items())):
        if i % 32 == 0:
            starts.append(len(data))
            previous = ""
        shared = len(os.path.commonprefix([previous, name]))
        data.extend([shared, len(name) - shared])
        data.extend(code.to_bytes(3, "little"))
        data.extend(name[shared:].encode("ascii"))
        previous = name

    starts.append(len(data))
    size = len(starts) * 4
    index = b"".join((size + n).to_bytes(4, "little") for n in starts)
    return index + data


if __name__ == "__main__":
    Path(__file__).with_name("names.bin").write_bytes(encode(names(Path(sys.argv[1]))))
