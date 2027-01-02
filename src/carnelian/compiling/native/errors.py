"""Fallible operations for translated functions, with no change to ordinary .crn stops."""

import operator
import sys
from dataclasses import dataclass
from types import FunctionType

from ..values import FLOAT, INT, TEXT, Unsupported

# Halfway from the largest finite double to the first overflowing exponent.
OVERFLOW = (1 << 1024) - (1 << 970)
FAULT = """class CallFault(Exception):
    site: int"""


@dataclass(frozen=True)
class Failure:
    """Location and Python constructor argument, or the original object of a missing key."""

    function: str
    line: int
    error: type[Exception]
    message: str = ""
    key: int | None = None


def _raise(error):
    raise error


def location(filename, failure):
    """Raise in a frame naming the original operation without executing the source again."""
    code = _raise.__code__
    # The only statement is the raise. Derive its offset from the interpreter's line table.
    offset = max(line for _, _, line in code.co_lines() if line is not None) - code.co_firstlineno
    line = failure.line - offset
    frame = code.replace(
        co_filename=filename,
        co_firstlineno=line,
        co_name=failure.function,
        co_qualname=failure.function,
    )
    return FunctionType(frame, {})


def boundary(module, filename, failures, entry_name="run_entry"):
    """Map only the closed module's own tagged error, not arbitrary exceptions from PyO3."""
    target = getattr(module, entry_name)
    if not failures:
        return target
    fault = module.CallFault
    places = [(f, location(filename, f)) for f in failures]

    def checked(*args):
        try:
            return target(*args)
        except fault as error:
            failure, throw = places[error.site]
        value = failure.message if failure.key is None else args[failure.key]
        throw(failure.error(value))

    return checked


def message(operation, left, right):
    """Ask this interpreter for its exact diagnostic on fixed, independent operands."""
    try:
        operation(left, right)
    except (ZeroDivisionError, OverflowError, IndexError) as error:
        return error.args[0]
    raise Unsupported("use an interpreter with standard numeric and index errors")


class Operations:
    """Each checked operation evaluates its arguments once in their original order."""

    def __init__(self):
        self.failures = []
        self.helpers = []

    def fault(self, function, line, error, message="", key=None):
        self.failures.append(Failure(function, line, error, message, key))
        return f"raise CallFault({len(self.failures) - 1})"

    def binary(self, left, right, result, body):
        name = f"checked_{len(self.helpers)}"
        header = f"def {name}(x: {left}, y: {right}) -> {result} raise CallFault:"
        self.helpers.append("\n    ".join([header, *body]))
        return name

    def division(self, function, node, op, ty):
        """The runtime's bigint division rounds once. Test overflow before it can stop."""
        if ty not in (INT, FLOAT):
            raise Unsupported("divide operands of the same numeric type", node.lineno)
        zero = 0 if ty == INT else 0.0
        operation = {"/": operator.truediv, "//": operator.floordiv, "%": operator.mod}[op]
        stop = self.fault(function, node.lineno, ZeroDivisionError, message(operation, zero, zero))
        body = [f"if y == {zero}:", f"    {stop}"]
        if ty == INT and op == "/":
            huge = self.fault(
                function,
                node.lineno,
                OverflowError,
                message(operator.truediv, OVERFLOW, 1),
            )
            body.extend([f"if abs(x) >= {OVERFLOW} * abs(y):", f"    {huge}"])
        body.append(f"return x {op} y")
        return self.binary(ty, ty, FLOAT if op == "/" else ty, body)

    def mixed(self, function, node, op, left, right):
        # Both operands must have been evaluated before converting the integer.
        integer = "x" if left == INT else "y"
        fail = self.fault(
            function, node.lineno, OverflowError, message(operator.add, OVERFLOW, 0.0)
        )
        lines = [f"if abs({integer}) >= {OVERFLOW}:", f"    {fail}"]
        a, b = ("float(x)", "y") if left == INT else ("x", "float(y)")
        if op == "/":
            zero = self.fault(
                function, node.lineno, ZeroDivisionError, message(operator.truediv, 1.0, 0.0)
            )
            lines.extend([f"if {b} == 0.0:", f"    {zero}"])
        lines.append(f"return {a} {op} {b}")
        return self.binary(left, right, FLOAT, lines)

    def position(self, function, node):
        """A target index is checked after its right hand side, never before it."""
        too_big = self.fault(
            function, node.lineno, IndexError, message(operator.getitem, [], sys.maxsize + 1)
        )
        missing = self.fault(
            function, node.lineno, IndexError, "list assignment index out of range"
        )
        return self.binary(
            INT,
            INT,
            INT,
            [
                f"if y < {-sys.maxsize-1} or y > {sys.maxsize}:",
                f"    {too_big}",
                "if y < -x or y >= x:",
                f"    {missing}",
                "return y",
            ],
        )

    def repetition(self, function, node):
        error = self.fault(
            function, node.lineno, OverflowError, message(operator.mul, [], sys.maxsize + 1)
        )
        name = f"checked_{len(self.helpers)}"
        self.helpers.append(f"""def {name}(x: int) -> int raise CallFault:
    if x < {-sys.maxsize - 1} or x > {sys.maxsize}:
        {error}
    return max(0, x)""")
        return name

    def lookup(self, function, node, source, index, key):
        if source.name == "dict" and key is not None and source.items[0] == index:
            result = source.items[1]
            fail = self.fault(function, node.lineno, KeyError, key=key)
            body = ["if y not in x:", f"    {fail}"]
        elif (source.name == "list" or source == TEXT) and index == INT:
            empty = "" if source == TEXT else []
            result = TEXT if source == TEXT else source.items[0]
            too_big = self.fault(
                function, node.lineno, IndexError, message(operator.getitem, empty, sys.maxsize + 1)
            )
            missing = self.fault(
                function, node.lineno, IndexError, message(operator.getitem, empty, 0)
            )
            body = [
                f"if y < {-sys.maxsize - 1} or y > {sys.maxsize}:",
                f"    {too_big}",
                "if y < -len(x) or y >= len(x):",
                f"    {missing}",
            ]
        else:
            raise Unsupported(
                "index a list or text by int, or a dict by a key parameter", node.lineno
            )
        body.append("return x[y]")
        return self.binary(source, index, result, body), result
