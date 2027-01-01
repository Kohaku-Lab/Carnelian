"""Python runs a `.crn` file. It lacks a few words, and what the language gives every class."""

import builtins
import copy
import re
import sys
from collections.abc import Callable
from dataclasses import dataclass, field
from pathlib import Path
from types import SimpleNamespace

WORDS = re.compile(r"\b(?:mutable|take) (?=\w+:|self\b)")
RAISES = re.compile(r"^(\s*(?:async )?def .*?) raise [\w, ]+(:?)$", re.MULTILINE)
ON = re.compile(r" or (?:raise(?! [A-Z])|stop)\b")
TOGETHER = re.compile(r"^( *)together:(?= *(?:#.*)?$)", re.MULTILINE)
NEAR = re.compile(r"^from (\.+)([\w.]+) import (.*)$", re.MULTILINE)
GIVEN = re.compile(r"^( *)(return|\w+ =) (match .*:\n(?:\1    case .*\n)+)", re.MULTILINE)
TYPE = re.compile(r"^type (\w+) = ", re.MULTILINE)
ENUM = re.compile(r"^enum (\w+):\n((?:(?:    .*)?\n)+)", re.MULTILINE)
VARIANT = re.compile(r"^    (\w+)(?:\((.*)\))?$", re.MULTILINE)
ANY = re.compile(r"\bany (?=[A-Z_])")
VIEW = re.compile(r"(?:(?<=: )|(?<=-> )|(?<=\[)|(?<=, ))(?:view|own) (?=\w)")
YIELDS = re.compile(r"(?<=-> )yield (?=\w)")
FUNCTION = re.compile(
    r"(?<![\w\]])\([\w\[\], |]*\) -> \w+(?:\[[\w, ]+\])?"
    r"(?: raise \w+(?:, \w+(?!\w|:))*)?(?=[,)\]:\n]|$)"
)
OPEN = re.compile(r"^ *(?:def|class) (\w+)\[", re.MULTILINE)
OPENED = re.compile(r"^( *(?:async )?(?:def|class) \w+)\[.*?\](?=[(:])", re.MULTILINE)
HEAD = re.compile(r"^(    def .*[^:\n])$", re.MULTILINE)
KIND = re.compile(r"^(?:struct|trait) ", re.MULTILINE)
DERIVE = re.compile(r"^@derive\(.*\)\n", re.MULTILINE)
EXPORT = re.compile(r"^export .* to python.*\n", re.MULTILINE)
ADDED = re.compile(r"^implement (?:(\w+) for )?(\w+):\n((?:(?:    .*)?\n)+)", re.MULTILINE)

# The least and the most that a number with only so much room can be.
SIZES = {f"i{bits}": (-(1 << bits - 1), (1 << bits - 1) - 1) for bits in (8, 16, 32)}
SIZES |= {f"u{bits}": (0, (1 << bits) - 1) for bits in (8, 16, 32, 64)}


def sized(name: str, least: int, most: int) -> Callable[[int], int]:
    """The function that makes a number of a size."""

    def make(value: int) -> int:
        if not least <= value <= most:
            raise OverflowError(f"{value} does not fit into {name}")
        return value

    return make


def as_class(one: type) -> type:
    """A class that is made from its fields. Each object gets defaults of its own."""
    fields = vars(one).get("__annotations__", {})
    for name, default in list(vars(one).items()):
        if name in fields and isinstance(default, list | dict | set):
            setattr(one, name, field(default_factory=lambda value=default: copy.deepcopy(value)))

    # The language takes a list from `__iter__`.
    items = vars(one).get("__iter__")
    if items:
        one.__iter__ = lambda self: iter(items(self))
    end = vars(one).get("__exit__")
    if end:
        if end.__code__.co_argcount == 1:
            one.__exit__ = lambda self, kind, error, trace: end(self)
        else:
            one.__exit__ = lambda self, kind, error, trace: end(self, kind is not None, error)
    return dataclass(one)


def as_exception(one: type) -> type:
    """An error with its fields, or with only a message."""
    above = [of for of in reversed(one.__mro__) if issubclass(of, Exception)]
    line = [of for of in above if getattr(builtins, of.__name__, None) is not of]
    names = [name for of in line for name in vars(of).get("__annotations__", {})]
    if names and not vars(line[0]).get("__annotations__"):
        names.insert(0, "message")

    def make(self: Exception, *values: object) -> None:
        Exception.__init__(self, *values)
        self.__dict__.update(zip(names, values, strict=False))

    def shown(self: Exception) -> str:
        """The error name and its fields in declaration order."""
        details = ", ".join(f"{name}={getattr(self, name)!r}" for name in names)
        return f"{one.__name__}({details})"

    says = any("__str__" in vars(of) and not hasattr(of.__str__, "is_made") for of in line)
    shown.is_made = True
    if names and names != ["message"] and not says:
        one.__str__ = shown
    own = any("__repr__" in vars(of) and not hasattr(of.__repr__, "is_made") for of in line)
    if names and names != ["message"] and not own:
        one.__repr__ = shown
    one.__init__ = make
    return one


def variant(of: type, name: str, parts: list[str]) -> object:
    """The class for a variant of an enum, or its only value when it holds nothing."""

    def shown(self: object) -> str:
        said = ", ".join(f"{part}={getattr(self, part)!r}" for part in parts)
        return f"{of.__name__}.{name}" + (f"({said})" if parts else "")

    of.is_enum = True
    body = {"__annotations__": dict.fromkeys(parts, object), "__repr__": shown}
    made = dataclass(type(name, (of,), body), repr=False, unsafe_hash=True)
    return made if parts else made()


def as_enum(found: re.Match[str]) -> str:
    """An enum as a class with its methods, and its variants below that."""
    name, body = found.groups()
    first = re.search(r"^    (?:@(?:static|class)method|@property|def )", body, re.MULTILINE)
    head, rest = (body[: first.start()], body[first.start() :]) if first else (body, "")
    consts = [line for line in head.splitlines() if re.match(r"^    \w+ = ", line)]
    header = "\n".join(consts) if consts else "    pass"
    lines = [f"class {name}:", f"{header}\n\n{rest}"]
    for one, parts in VARIANT.findall(head):
        names = [part.split(":")[0].strip() for part in re.sub(r"\[.*?\]", "", parts).split(",")]
        names = [part for part in names if part]
        lines.append(f"{name}.{one} = _variant({name}, {one!r}, {names})")
    return "\n".join(lines) + "\n"


def as_lines(found: re.Match[str]) -> str:
    """A `match` that gives a value, as one that gives it in each case."""
    space, taker, body = found.groups()
    head, *cases = body.splitlines()
    lines = [space + head]
    for case in cases:
        pattern, _, value = case.partition(": ")
        lines += [f"{pattern}:", f"{space}        {taker} {value}"]
    return "\n".join(lines) + "\n"


def add(of: type, more: type, contract: type | None = None) -> None:
    """Gives a type what `implement` adds, and what the trait has that the type does not."""
    for source in (more, contract or more):
        for name, one in vars(source).items():
            is_new = source is more or not hasattr(of, name)
            if (callable(one) or isinstance(one, staticmethod | classmethod | property)) and is_new:
                setattr(of, name, one)


def as_added(source: str) -> str:
    """The same with each `implement` as a class at the end, whose methods the type gets."""
    lines = []
    for at, (contract, name, body) in enumerate(ADDED.findall(source)):
        more = f"_added{at}"
        rest = f", {contract}" if contract else ""
        lines.append(f"class {more}:\n{body}\n_add({name}, {more}{rest})\n")
    return ADDED.sub("", source) + "\n\n" + "\n".join(lines)


def abstract(source: str) -> str:
    """Traits as classes, and types that Python has no way to write as others."""
    for name in set(OPEN.findall(source)):
        source = re.sub(rf"\b{name}\[[\w\[\], |]+\]\((?!self)", f"{name}(", source)
    source = HEAD.sub(r"\1: ...", KIND.sub("class ", DERIVE.sub("", source)))
    source = FUNCTION.sub("object", ANY.sub("", VIEW.sub("", YIELDS.sub("", source))))
    # Independent calls execute in source order in Python.
    source = TOGETHER.sub(r"\1if True:", source).replace(" together for ", " for ")
    return as_added(source)


def near(source: str, folder: Path, files: dict[Path, SimpleNamespace]) -> dict[str, object]:
    """What a file takes from others, under its own names."""
    names = {}
    for points, path, taken in NEAR.findall(source):
        above = folder.parents[len(points) - 2] if len(points) > 1 else folder
        file = above.joinpath(*path.split(".")).with_suffix(".crn")
        if file not in files:
            files[file] = as_python(file.read_text(encoding="utf-8"), file.parent, files)
        for one in taken.split(","):
            name, _, alias = one.strip().partition(" as ")
            names[alias or name] = getattr(files[file], name)
    return names


def as_python(
    source: str, folder: Path = Path(), files: dict[Path, SimpleNamespace] | None = None
) -> SimpleNamespace:
    """The names of a program. `folder` holds the files that it takes names from."""
    names: dict[str, object] = {"clone": copy.deepcopy, "f32": float}
    names |= {"_variant": variant, "_add": add}
    names |= {"ParseError": ValueError, "IoError": OSError}
    names |= {name: sized(name, *room) for name, room in SIZES.items()}
    names |= near(source, folder, {} if files is None else files)
    known = set(names).union(TYPE.findall(source))

    source = ENUM.sub(
        as_enum, abstract(RAISES.sub(r"\1\2", ON.sub("", NEAR.sub("", EXPORT.sub("", source)))))
    )
    source = GIVEN.sub(as_lines, TYPE.sub(r"\1 = ", source))
    if sys.version_info < (3, 12):
        # No annotation is looked at, so nothing asks for the names of the type parameters.
        source = OPENED.sub(r"\1", source)
    exec("from __future__ import annotations\n" + WORDS.sub("", source), names)

    for name, one in list(names.items()):
        if not isinstance(one, type) or name in known or name[0] == "_" or hasattr(one, "is_enum"):
            continue
        names[name] = as_exception(one) if issubclass(one, Exception) else as_class(one)
    return SimpleNamespace(**names)
