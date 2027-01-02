"""Type evidence that never invokes a user protocol or consumes an iterator."""

import ast
from dataclasses import dataclass


@dataclass(frozen=True)
class Reason:
    """A source location and an actionable reason to keep calling Python."""

    line: int
    message: str


class Unsupported(Exception):
    """The call cannot be proved safe for a native implementation."""

    def __init__(self, message: str, line: int = 0):
        self.reason = Reason(line, message)
        super().__init__(message)


@dataclass(frozen=True)
class Shape:
    """An exact builtin type and its item types in declaration order."""

    name: str
    items: tuple["Shape", ...] = ()

    def __str__(self):
        if self.name == "optional":
            return f"{self.items[0]} | None"
        return self.name + (f"[{', '.join(map(str, self.items))}]" if self.items else "")


INT, FLOAT, BOOL, TEXT, BYTES, NONE = map(Shape, ("int", "float", "bool", "str", "bytes", "None"))
SCALARS = {s.name: s for s in (INT, FLOAT, BOOL, TEXT, BYTES, NONE)}


def annotation(node: ast.expr | None, depth: int = 0) -> Shape | None:
    """Read only builtin spellings, including quoted ones, without resolving names."""
    if node is None:
        return None
    if depth < 24:
        if isinstance(node, ast.Constant):
            if node.value is None:
                return NONE
            if isinstance(node.value, str):
                try:
                    parsed = ast.parse(node.value, mode="eval").body
                    return annotation(parsed, depth + 1)
                except (SyntaxError, ValueError, RecursionError, Unsupported):
                    raise Unsupported(
                        "use a concrete builtin type annotation", node.lineno
                    ) from None
        if isinstance(node, ast.Name) and node.id in SCALARS:
            return SCALARS[node.id]

        if isinstance(node, ast.BinOp) and isinstance(node.op, ast.BitOr):
            left, right = annotation(node.left, depth + 1), annotation(node.right, depth + 1)
            if (left == NONE) != (right == NONE):
                inner = right if left == NONE else left
                return inner if inner.name == "optional" else Shape("optional", (inner,))
        if isinstance(node, ast.Subscript) and isinstance(node.value, ast.Name):
            name = node.value.id
            args = node.slice.elts if isinstance(node.slice, ast.Tuple) else [node.slice]
            if len(args) in {"list": (1,), "dict": (2,), "tuple": range(1, 9), "set": (1,)}.get(
                name, ()
            ):
                return Shape(name, tuple(annotation(part, depth + 1) for part in args))
    raise Unsupported("use a concrete builtin type annotation", node.lineno)


def scalar(value) -> Shape | None:
    """Identity tests avoid a subclass's metaclass equality and hashing hooks."""
    kind = type(value)
    if kind is int:
        return INT
    if kind is float:
        return FLOAT
    if kind is bool:
        return BOOL
    if kind is bytes:
        return BYTES
    if kind is str:
        if not value.isascii():
            try:
                value.encode("utf8")
            except UnicodeEncodeError:
                raise Unsupported("use text without unpaired surrogates") from None
        return TEXT
    if value is None:
        return NONE
    return None


def shape(value, hint: Shape | None, seen: set[int], depth: int = 0) -> Shape:
    """Verify every element, including elements on later calls with the same outer type."""
    if hint is not None and hint.name == "optional":
        if value is not None:
            shape(value, hint.items[0], seen, depth + 1)
        return hint
    result = scalar(value)
    if result is None:
        if depth >= 24:
            raise Unsupported("use less deeply nested arguments")
        result = container(value, hint, seen, depth + 1)
    if hint is not None and result != hint:
        raise Unsupported(f"expected {hint}; use matching builtin types throughout")
    return result


def container(value, hint: Shape | None, seen: set[int], depth: int) -> Shape:
    """Use an explicit declaration for empty lists and dictionaries; never guess."""
    kind = type(value)
    if kind is not tuple and kind is not list and kind is not dict and kind is not set:
        raise Unsupported("pass exact builtin values, not subclasses or iterators")
    if hint and hint.name != kind.__name__:
        raise Unsupported(f"expected {hint}; use the declared container type")
    if kind is tuple:
        if not 1 <= len(value) <= 8 or (hint and len(value) != len(hint.items)):
            raise Unsupported("use a fixed tuple of one to eight items matching its annotation")
        items = tuple(shape(x, hint and hint.items[i], seen, depth) for i, x in enumerate(value))
        return Shape("tuple", items)

    if id(value) in seen:
        raise Unsupported("pass independent containers without cycles or shared mutable objects")
    seen.add(id(value))
    if not value and not hint:
        raise Unsupported("annotate the item types of empty containers")
    if kind is list or kind is set:
        item = hint and hint.items[0]
        if item in (INT, FLOAT, BOOL):
            exact = {INT: int, FLOAT: float, BOOL: bool}[item]
            if all(type(part) is exact for part in value):
                return hint
        for part in value:
            item = shape(part, item, seen, depth)
        return hint or Shape(kind.__name__, (item,))

    key, item = hint.items if hint else (None, None)
    for k, v in value.items():
        key = shape(k, key, seen, depth)
        item = shape(v, item, seen, depth)
    return hint or Shape("dict", (key, item))
