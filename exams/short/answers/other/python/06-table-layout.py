import re
import sys
from dataclasses import dataclass
from enum import StrEnum
from itertools import zip_longest


type Row = list[list[str]]


class LayoutError(Exception):
    pass


class Alignment(StrEnum):
    LEFT = "left"
    RIGHT = "right"
    CENTER = "center"


def wrap(text: str, limit: int) -> list[str]:
    lines: list[str] = []
    current = ""
    for word in text.split(" "):
        if not word:
            continue
        if current and len(current) + 1 + len(word) <= limit:
            current += " " + word
            continue
        if current:
            lines.append(current)
        start = 0
        while len(word) - start > limit:
            lines.append(word[start : start + limit])
            start += limit
        current = word[start:]
    lines.append(current)
    return lines


@dataclass(slots=True)
class Column:
    title: str
    align: Alignment
    limit: int
    width: int = 1

    def measure(self, text: str) -> list[str]:
        lines = wrap(text, self.limit)
        self.width = max(self.width, max(map(len, lines)))
        return lines

    def pad(self, text: str) -> str:
        if self.align == Alignment.LEFT:
            return text.ljust(self.width)
        if self.align == Alignment.RIGHT:
            return text.rjust(self.width)
        left = (self.width - len(text)) // 2
        return (" " * left + text).ljust(self.width)


def parse_column(spec: str, number: int) -> Column:
    parts = spec.split(":")
    if len(parts) != 3 or not parts[0].strip():
        raise LayoutError(f"ERROR: invalid header spec at column {number}")
    title, align, width = parts
    if align not in Alignment:
        raise LayoutError(f"ERROR: invalid alignment at column {number}")
    if not re.fullmatch(r"[+-]?[0-9]+", width) or int(width) < 1:
        raise LayoutError(f"ERROR: invalid width at column {number}")
    return Column(title, Alignment(align), int(width))


def read_table() -> tuple[list[Column], list[Row]]:
    header = sys.stdin.readline()
    if not header:
        raise LayoutError("ERROR: empty input")
    specs = header.removesuffix("\n").split("\t")
    columns = [parse_column(spec, i) for i, spec in enumerate(specs, 1)]
    rows = [[column.measure(column.title) for column in columns]]
    for number, line in enumerate(sys.stdin, 2):
        cells = line.removesuffix("\n").split("\t")
        if len(cells) != len(columns):
            raise LayoutError(
                f"ERROR line {number}: expected {len(columns)} columns, got {len(cells)}"
            )
        rows.append([column.measure(cell) for column, cell in zip(columns, cells)])
    return columns, rows


def render(columns: list[Column], rows: list[Row]) -> None:
    border = "+" + "".join("-" * (column.width + 2) + "+" for column in columns)
    print(border)
    for index, row in enumerate(rows):
        for line in zip_longest(*row, fillvalue=""):
            padded = (col.pad(cell) for col, cell in zip(columns, line))
            print("| " + " | ".join(padded) + " |")
        print(border if index else border.replace("-", "="))


def main() -> None:
    sys.stdin.reconfigure(encoding="utf-8")
    sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    try:
        render(*read_table())
    except LayoutError as error:
        print(error)


if __name__ == "__main__":
    main()
