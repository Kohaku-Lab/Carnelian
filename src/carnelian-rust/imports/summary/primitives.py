"""Regenerate primitive signatures from Rust 1.97.0 rustdoc (MIT OR Apache-2.0)."""

import re
from html import unescape
from pathlib import Path
from urllib.request import urlopen

VERSION = "1.97.0"
WIDTHS = ["i8", "i16", "i32", "i64", "u8", "u16", "u32", "u64", "usize", "f32", "f64"]


def value(ty: str, owner: str) -> str:
    """The concrete scalar, byte array, optional value or pair in a signature."""
    if ty in WIDTHS or ty == "bool":
        return ty
    if ty == "Self":
        return owner
    array = re.fullmatch(r"\[u8; (\d+)\]", ty)
    if array:
        return "bytes:" + ("usize" if owner == "usize" else array[1])
    if ty.startswith("Option<") and ty.endswith(">"):
        return "?" + value(ty[7:-1], owner)
    if ty.startswith("(") and ty.endswith(")"):
        return ",".join(value(part, owner) for part in ty[1:-1].split(", "))
    raise ValueError(ty)


def methods(owner: str, html: str):
    """Stable, non-deprecated inherent functions whose entire signature is supported."""
    inherent = html.split('id="trait-implementations"')[0]
    sections = re.split(r'<section id="method\.\w+" class="method">', inherent)
    for entry in sections[1:]:
        section, _, info = entry.partition("</section>")
        summary = info.split("</summary>")[0]
        if "Stable since Rust version" not in section or "deprecated" in summary:
            continue
        header = section.split('<h4 class="code-header">')[-1]
        signature = " ".join(unescape(re.sub("<[^>]*>", "", header)).split())
        match = re.fullmatch(r"pub (?:const )?fn (\w+)\((.*?)\) -> (.+)", signature)
        if not match:
            continue

        name, params, result = match.groups()
        args = params.split(", ") if params else []
        receiver = args[:1] == ["self"]
        if receiver:
            args.pop(0)
        try:
            takes = [value(arg.split(": ")[-1], owner) for arg in args]
            gives = value(result, owner)
        except ValueError:
            continue
        yield " ".join([owner, name, "method" if receiver else "static", gives, *takes])


def generate():
    """Write signatures, not rustdoc descriptions or example code."""
    rows = []
    for width in WIDTHS:
        with urlopen(f"https://doc.rust-lang.org/{VERSION}/std/primitive.{width}.html") as page:
            found = list(methods(width, page.read().decode()))
        if not found:
            raise ValueError(f"no signatures found for {width}")
        rows.extend(found)
    text = "\n".join(sorted(rows)) + "\n"
    Path(__file__).with_suffix(".txt").write_text(text, encoding="utf-8", newline="\n")


if __name__ == "__main__":
    generate()
