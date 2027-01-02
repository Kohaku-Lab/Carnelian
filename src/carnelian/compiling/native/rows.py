"""Provenance for mapping a sequence of tuples, including fields carried through unchanged."""

import ast
from dataclasses import dataclass

from ..values import FLOAT, Unsupported


@dataclass(frozen=True)
class Bounded:
    """A conservative finite range for powers of sums of squares."""

    parameter: int

    def accepts(self, args):
        return all(abs(x) <= 2.0**100 for row in args[self.parameter] for x in row)


class Rows:
    """A tuple field belongs to the exact source loop and column, not just a variable name."""

    def __init__(self, body):
        self.body = body
        self.columns = {}
        self.sums = {}

    def loop(self, node):
        if not isinstance(node.iter, ast.Name) or not isinstance(node.target, ast.Tuple):
            return
        source = self.body.locals.get(node.iter.id)
        if not source or source.parameter is None or source.ty.name != "list":
            return
        item = source.ty.items[0]
        if item.name != "tuple" or not all(ty == FLOAT for ty in item.items):
            return
        for i, var in enumerate(node.target.elts):
            if isinstance(var, ast.Name) and var.id in self.body.bounds.fixed:
                self.columns[var.id] = (node, source.parameter, i)

    def record(self, target, expr):
        if isinstance(target, ast.Name) and target.id in self.body.bounds.fixed:
            self.sums[target.id] = expr

    def magnitude(self, expr):
        """A conservative upper bound for |expr|, plus a proof that it is nonnegative."""
        if isinstance(expr, ast.Name):
            if expr.id in self.columns:
                _, parameter, _ = self.columns[expr.id]
                self.body.group.checks.add(Bounded(parameter))
                return 2.0**100, False
            if expr.id in self.sums:
                return self.magnitude(self.sums[expr.id])
            if expr.id not in self.body.local_names and expr.id in self.body.group.constants:
                constant = self.body.group.constants[expr.id]
                if constant.ty == FLOAT:
                    x = constant.number
                    return abs(x), x >= 0
        if isinstance(expr, ast.Constant) and type(expr.value) is float:
            return abs(expr.value), expr.value >= 0
        if isinstance(expr, ast.BinOp):
            a, positive = self.magnitude(expr.left)
            if (
                isinstance(expr.op, ast.Mult)
                and isinstance(expr.left, ast.Name)
                and isinstance(expr.right, ast.Name)
                and expr.left.id == expr.right.id
            ):
                return a * a, True
            b, other = self.magnitude(expr.right)
            if isinstance(expr.op, (ast.Add, ast.Sub)):
                return a + b, positive and other and isinstance(expr.op, ast.Add)
        raise Unsupported("power needs a provably bounded nonnegative base", expr.lineno)

    def power(self, node):
        base = self.body.expr(node.left)
        if (
            base.ty == FLOAT
            and isinstance(node.right, ast.Constant)
            and type(node.right.value) is float
            and 0.0 < node.right.value <= 2.0
        ):
            size, positive = self.magnitude(node.left)
            if positive and size <= 2.0**500:
                return self.body.value(f"({base.text} ** {node.right.value!r})", FLOAT)
        raise Unsupported("keep unbounded or complex powers in Python", node.lineno)
