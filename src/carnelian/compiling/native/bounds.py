"""Prove an index from a loop domain, with any input constraints checked before dispatch."""

import ast
from collections import Counter
from dataclasses import dataclass, replace

from ..values import INT, TEXT, Unsupported


@dataclass(frozen=True)
class Size:
    """A value, length, or row width of an immutable argument plus a constant."""

    parameter: int | None = None
    kind: str = "constant"
    offset: int = 0

    def plus(self, delta):
        return replace(self, offset=self.offset + delta)

    def evaluate(self, args):
        if self.parameter is None:
            return self.offset
        x = args[self.parameter]
        if self.kind == "length":
            return len(x) + self.offset
        if self.kind == "width":
            if not x:
                return None
            first = len(x[0])
            if any(len(row) != first for row in x):
                return None
            return first + self.offset
        if self.kind == "minimum":
            return min(x, default=0) + self.offset
        return x + self.offset


ZERO = Size()


@dataclass(frozen=True)
class Limit:
    """One inequality required to omit a checked access."""

    low: Size
    high: Size

    def accepts(self, args):
        lo = self.low.evaluate(args)
        hi = self.high.evaluate(args)
        return lo is not None and hi is not None and lo <= hi


class Bounds:
    """Facts belong to a single function; no facts flow out of an unknown call."""

    def __init__(self, fn, locals_, checks):
        writes = Counter(
            n.id for n in ast.walk(fn) if isinstance(n, ast.Name) and isinstance(n.ctx, ast.Store)
        )
        self.fixed = {key for key, count in writes.items() if count == 1}
        self.checks = checks
        self.sizes = {}
        self.numbers = {}
        self.ranges = {}
        self.minimum = {}
        self.matrices = set()
        for key, arg in locals_.items():
            if arg.parameter is None or key in writes:
                continue
            if arg.ty == INT:
                self.numbers[key] = Size(arg.parameter, "value")
            elif arg.ty == TEXT or arg.ty.name == "list":
                self.sizes[key] = Size(arg.parameter, "length")
                if arg.ty.name == "list" and arg.ty.items[0].name == "list":
                    self.matrices.add(arg.parameter)

    def size(self, node):
        if isinstance(node, ast.Name):
            return self.sizes.get(node.id)
        if isinstance(node, ast.Subscript) and not isinstance(node.slice, ast.Slice):
            source = self.size(node.value)
            if source and source.kind == "length" and source.parameter in self.matrices:
                return Size(source.parameter, "width")
        return None

    def number(self, node):
        if isinstance(node, ast.Name):
            return self.numbers.get(node.id)
        if isinstance(node, ast.Constant) and type(node.value) is int:
            return ZERO.plus(node.value)
        if isinstance(node, ast.UnaryOp) and isinstance(node.op, ast.USub):
            item = self.number(node.operand)
            if item and item.kind == "constant":
                return ZERO.plus(-item.offset)
        if isinstance(node, ast.BinOp) and isinstance(node.op, (ast.Add, ast.Sub)):
            base, delta = self.number(node.left), self.number(node.right)
            if base and delta and delta.kind == "constant":
                return base.plus(delta.offset if isinstance(node.op, ast.Add) else -delta.offset)
        if call(node, "len") and len(node.args) == 1:
            return self.size(node.args[0])
        return None

    def assign(self, target, expr):
        if not isinstance(target, ast.Name) or target.id not in self.fixed:
            return
        key = target.id
        if number := self.number(expr):
            self.numbers[key] = number
        if (
            call(expr, "list")
            and len(expr.args) == 1
            and call(expr.args[0], "range")
            and len(expr.args[0].args) == 1
            and (extent := self.number(expr.args[0].args[0]))
        ):
            self.sizes[key] = extent
        if (
            isinstance(expr, ast.BinOp)
            and isinstance(expr.op, ast.Mult)
            and isinstance(expr.left, ast.List)
            and (extent := self.number(expr.right))
        ):
            self.sizes[key] = extent
        if isinstance(expr, ast.ListComp) and (size := self.size(expr.generators[0].iter)):
            self.sizes[key] = size

    def exact_float(self, node):
        # Conversion from integers in this interval needs neither rounding nor an exception.
        if isinstance(node, ast.Name) and node.id in self.ranges:
            low, high, _ = self.ranges[node.id]
        elif number := self.number(node):
            low = high = number
        else:
            return False
        return self.require(ZERO.plus(-(1 << 53)), low) and self.require(high, ZERO.plus(1 << 53))

    def allocation(self, node):
        # A Python count is unbounded. Large allocations or an unknown count must stay in
        # Python, where an impossible request raises rather than aborting the process.
        count = self.number(node)
        if not count or not self.require(count, ZERO.plus(1 << 20)):
            raise Unsupported("bound temporary list storage by a short argument", node.lineno)

    def loop(self, target, source, item):
        if isinstance(target, ast.Tuple) and call(source, "enumerate") and len(target.elts) == 2:
            start = ZERO if len(source.args) == 1 else self.number(source.args[1])
            extent = self.size(source.args[0])
            if start and start.kind == "constant" and extent:
                self.record(target.elts[0], start, extent.plus(start.offset - 1))
        if (
            isinstance(target, ast.Tuple)
            and call(source, "zip")
            and len(target.elts) == len(source.args)
        ):
            for var, seq, ty in zip(target.elts, source.args, item.items, strict=True):
                self.loop(var, seq, ty)
        if not isinstance(target, ast.Name) or target.id not in self.fixed:
            return
        if call(source, "range"):
            parts = [self.number(n) for n in source.args]
            if len(parts) == 1:
                self.record(target, ZERO, parts[0] and parts[0].plus(-1))
            elif len(parts) == 3 and parts[2] == ZERO.plus(-1):
                self.descending(target, source.args[1], parts[0])
        elif (
            isinstance(source, ast.Name)
            and source.id not in self.fixed
            and (size := self.size(source))
            and size.kind == "length"
            and size.parameter is not None
        ):
            if item.name == "list" and size.parameter in self.matrices:
                self.sizes[target.id] = Size(size.parameter, "width")
            if item == INT:
                self.minimum[target.id] = Size(size.parameter, "minimum")

    def descending(self, target, stop, high):
        if not (
            isinstance(stop, ast.BinOp)
            and isinstance(stop.op, ast.Sub)
            and isinstance(stop.left, ast.Name)
            and self.number(stop.right) == ZERO.plus(1)
        ):
            return
        # range(high, item-1, -1) implies 0 <= i-item <= high if every item is nonnegative.
        low = self.minimum.get(stop.left.id)
        if low and high:
            self.record(target, low, high, stop.left.id)

    def record(self, target, low, high, offset=None):
        if isinstance(target, ast.Name) and target.id in self.fixed and low and high:
            self.ranges[target.id] = (low, high, offset)

    def proves(self, node):
        size = self.size(node.value)
        if size is None:
            return False
        index = node.slice
        delta = 0
        if (
            isinstance(index, ast.BinOp)
            and isinstance(index.op, ast.Sub)
            and isinstance(index.left, ast.Name)
        ):
            var = index.left.id
            if var not in self.ranges:
                return False
            lo, hi, offset = self.ranges[var]
            if isinstance(index.right, ast.Name) and offset and index.right.id == offset:
                return self.require(ZERO, lo) and self.require(hi.plus(1), size)
            amount = self.number(index.right)
            if not amount or amount.kind != "constant":
                return False
            delta = -amount.offset
            index = index.left
        if isinstance(index, ast.Constant) and type(index.value) is int and index.value >= 0:
            return self.require(ZERO.plus(index.value + 1), size)
        if isinstance(index, ast.Name) and index.id in self.ranges:
            lo, hi, _ = self.ranges[index.id]
            return self.require(ZERO, lo.plus(delta)) and self.require(hi.plus(delta + 1), size)
        return False

    def require(self, lo, hi):
        if lo.kind == hi.kind and lo.parameter == hi.parameter and hi.kind != "width":
            return lo.offset <= hi.offset
        self.checks.add(Limit(lo, hi))
        return True


def call(node, name):
    return isinstance(node, ast.Call) and isinstance(node.func, ast.Name) and node.func.id == name
