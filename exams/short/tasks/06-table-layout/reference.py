import sys
from dataclasses import dataclass


@dataclass
class Column:
    title: str
    align: str
    max_width: int


def parse_pos_int(text: str) -> int | None:
    if not text or not text.isascii() or not text.isdigit():
        return None
    val = int(text)
    return val if val >= 1 else None


def wrap_text(text: str, max_width: int) -> list[str]:
    words = [w for w in text.split(" ") if w]
    if not words:
        return [""]
    lines: list[str] = []
    current = ""
    for word in words:
        if len(word) > max_width:
            if current:
                lines.append(current)
                current = ""
            chunks = [
                word[i : i + max_width] for i in range(0, len(word), max_width)
            ]
            lines.extend(chunks[:-1])
            current = chunks[-1]
        elif not current:
            current = word
        elif len(current) + 1 + len(word) <= max_width:
            current = f"{current} {word}"
        else:
            lines.append(current)
            current = word
    if current:
        lines.append(current)
    return lines


def align_text(text: str, width: int, align: str) -> str:
    pad = width - len(text)
    if align == "left":
        return text + " " * pad
    if align == "right":
        return " " * pad + text
    left_pad = pad // 2
    right_pad = pad - left_pad
    return " " * left_pad + text + " " * right_pad


def make_border(widths: list[int], ch: str) -> str:
    return "+" + "+".join(ch * (w + 2) for w in widths) + "+"


def render_row(
    wrapped_cells: list[list[str]], widths: list[int], aligns: list[str]
) -> list[str]:
    height = max(len(c) for c in wrapped_cells)
    out: list[str] = []
    for r in range(height):
        parts: list[str] = []
        for idx, cell in enumerate(wrapped_cells):
            text = cell[r] if r < len(cell) else ""
            parts.append(" " + align_text(text, widths[idx], aligns[idx]) + " ")
        out.append("|" + "|".join(parts) + "|")
    return out


def main() -> None:
    sys.stdin.reconfigure(encoding="utf-8")
    sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    raw_lines = sys.stdin.read().splitlines()
    if not raw_lines:
        print("ERROR: empty input")
        return

    cols: list[Column] = []
    for idx, spec in enumerate(raw_lines[0].split("\t"), start=1):
        parts = spec.split(":")
        if len(parts) != 3 or parts[0].strip() == "":
            print(f"ERROR: invalid header spec at column {idx}")
            return
        title, align, width_str = parts
        if align not in ("left", "right", "center"):
            print(f"ERROR: invalid alignment at column {idx}")
            return
        max_w = parse_pos_int(width_str)
        if max_w is None:
            print(f"ERROR: invalid width at column {idx}")
            return
        cols.append(Column(title, align, max_w))

    expected = len(cols)
    rows: list[list[str]] = []
    for line_no, raw in enumerate(raw_lines[1:], start=2):
        fields = raw.split("\t")
        if len(fields) != expected:
            print(f"ERROR line {line_no}: expected {expected} columns, got {len(fields)}")
            return
        rows.append(fields)

    wrapped_header = [wrap_text(c.title, c.max_width) for c in cols]
    wrapped_rows = [
        [wrap_text(row[i], cols[i].max_width) for i in range(expected)]
        for row in rows
    ]

    widths: list[int] = []
    for i in range(expected):
        w = max(len(line) for line in wrapped_header[i])
        for wr in wrapped_rows:
            w = max(w, max(len(line) for line in wr[i]))
        widths.append(max(1, w))

    aligns = [c.align for c in cols]
    thin = make_border(widths, "-")
    thick = make_border(widths, "=")

    print(thin)
    for line in render_row(wrapped_header, widths, aligns):
        print(line)
    print(thick)
    for wr in wrapped_rows:
        for line in render_row(wr, widths, aligns):
            print(line)
        print(thin)


if __name__ == "__main__":
    main()
