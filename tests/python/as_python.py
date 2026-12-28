"""Python runs a `.crn` file. It lacks a few words, and what the language gives every class."""

import copy
import re
from dataclasses import dataclass, field
from types import SimpleNamespace

WORDS = re.compile(r"\b(?:mutable|take) (?=\w+:|self\b)")


def clone(value: object) -> object:
    """A copy with nothing in it that is anywhere else, not even in the copy itself."""
    if isinstance(value, list):
        return [clone(one) for one in value]
    if isinstance(value, dict):
        return {key: clone(one) for key, one in value.items()}
    if hasattr(value, "__dataclass_fields__"):
        return type(value)(*(clone(getattr(value, name)) for name in value.__dataclass_fields__))
    return value


def as_class(one: type) -> type:
    """A class that is made from its fields. Each object gets defaults of its own."""
    for name, default in list(vars(one).items()):
        if not name.startswith("__") and isinstance(default, list | dict):
            setattr(one, name, field(default_factory=lambda value=default: copy.deepcopy(value)))
    return dataclass(one)


def as_python(source: str) -> SimpleNamespace:
    """The names of a program."""
    names: dict[str, object] = {"clone": clone}
    exec("from __future__ import annotations\n" + WORDS.sub("", source), names)

    for name, one in list(names.items()):
        if isinstance(one, type):
            names[name] = as_class(one)
    return SimpleNamespace(**names)
