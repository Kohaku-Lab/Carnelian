"""Locally owned storage. No write may reach an argument, constant or unknown alias."""

import ast

from ..values import BOOL, FLOAT, INT, TEXT, Shape, Unsupported
from .identity import mutable


def list_of(item):
    return Shape("list", (item,))


def result_lists(function, expected):
    """Propagate a declared result type back through list builders, not from a sample value."""
    if not expected or expected.name != "list":
        return {}
    nodes = tuple(ast.walk(function))
    known = {
        n.value.id: expected
        for n in nodes
        if isinstance(n, ast.Return) and isinstance(n.value, ast.Name)
    }
    for _ in range(24):
        previous = len(known)
        for node in nodes:
            if not isinstance(node, ast.Call) or not isinstance(node.func, ast.Attribute):
                continue
            outer = node.func.value
            if (
                node.func.attr != "append"
                or not isinstance(outer, ast.Name)
                or outer.id not in known
                or len(node.args) != 1
                or not isinstance(node.args[0], ast.Name)
            ):
                continue
            ty = known[outer.id].items[0]
            if ty.name == "list":
                name = node.args[0].id
                if known.setdefault(name, ty) != ty:
                    raise Unsupported("keep one type per result list", node.lineno)
        if previous == len(known):
            break
    return known


class Collections:
    """Representations of temporary lists and assignments in source evaluation order."""

    def sequence(self, node):
        parts = [self.expr(item) for item in node.elts]
        if any(mutable(v.ty) for v in parts):
            raise Unsupported("construct a sequence of independent values", node.lineno)
        content = ", ".join(v.text for v in parts)
        if isinstance(node, ast.Tuple) and len(parts) <= 8:
            suffix = "," if len(parts) == 1 else ""
            return self.value(f"({content}{suffix})", Shape("tuple", tuple(v.ty for v in parts)))
        if isinstance(node, ast.List) and all(v.ty == parts[0].ty for v in parts):
            return self.value(f"[{content}]", list_of(parts[0].ty))
        raise Unsupported("use a homogeneous list or a tuple of up to eight values", node.lineno)

    def copy_rows(self, expr):
        first = expr.generators[0]
        item = expr.elt
        if not (
            len(expr.generators) == 1
            and not first.ifs
            and not first.is_async
            and isinstance(first.target, ast.Name)
            and isinstance(item, ast.Subscript)
            and isinstance(item.value, ast.Name)
            and item.value.id == first.target.id
            and isinstance(item.slice, ast.Slice)
            and item.slice.lower is item.slice.upper is item.slice.step is None
            and isinstance(first.iter, ast.Name)
        ):
            raise Unsupported("make a full copy of each row", expr.lineno)
        matrix = self.expr(first.iter)
        if matrix.ty != list_of(list_of(INT)) or matrix.parameter is None:
            raise Unsupported("copy rows of an integer matrix parameter", expr.lineno)
        row = self.fresh()
        return self.value(f"[{row}[:] for {row} in {matrix.text}]", matrix.ty)

    def assignment(self, target, expr):
        if (
            isinstance(target, ast.Tuple)
            and isinstance(expr, ast.Tuple)
            and len(target.elts) == len(expr.elts)
        ):
            # Evaluate every RHS before writing the first target.
            temps = []
            statements = []
            for item in expr.elts:
                value = self.expr(item)
                if value.ty not in (INT, FLOAT, BOOL, TEXT):
                    raise Unsupported("unpack only scalar expressions", item.lineno)
                name = self.fresh()
                statements.append(f"{name} = {value.text}")
                temps.append(self.value(name, value.ty, value.borrowed))
            for place, value in zip(target.elts, temps, strict=True):
                statements.extend(self.store(place, value))
            return statements
        if isinstance(expr, ast.ListComp):
            value = self.copy_rows(expr)
        elif isinstance(expr, ast.List) and not expr.elts and isinstance(target, ast.Name):
            ty = self.builders.get(target.id)
            if ty is None:
                raise Unsupported("annotate the result list and its items", expr.lineno)
            value = self.value("[]", ty)
        else:
            value = self.expr(expr)
        if mutable(value.ty) and isinstance(expr, (ast.Name, ast.Subscript)):
            raise Unsupported("keep one name for each local container", expr.lineno)
        self.bounds.assign(target, expr)
        self.rows.record(target, expr)
        return self.store(target, value)

    def store(self, target, value):
        if isinstance(target, ast.Name):
            return [self.assign(target, value)]
        if (
            isinstance(target, ast.Subscript)
            and isinstance(target.value, ast.Subscript)
            and isinstance(target.value.value, ast.Name)
            and value.ty == INT
            and self.bounds.proves(target.value)
            and self.bounds.proves(target)
        ):
            matrix = self.expr(target.value.value)
            i, j = self.expr(target.value.slice), self.expr(target.slice)
            if not matrix.borrowed and matrix.ty == list_of(list_of(INT)) and i.ty == j.ty == INT:
                tmp = self.fresh()
                return [f"{tmp} = {value.text}", f"{matrix.text}[{i.text}][{j.text}] = {tmp}"]
        if (
            not isinstance(target, ast.Subscript)
            or not isinstance(target.value, ast.Name)
            or isinstance(target.slice, ast.Slice)
        ):
            raise Unsupported("write a single item of a local list", target.lineno)
        source = self.expr(target.value)
        index = self.expr(target.slice)
        if (
            source.borrowed
            or source.ty != list_of(value.ty)
            or index.ty != INT
            or value.ty not in (INT, FLOAT, BOOL, TEXT)
        ):
            raise Unsupported("write only scalar items of a fresh local list", target.lineno)
        name = self.fresh()
        if self.bounds.proves(target):
            return [f"{name} = {value.text}", f"{source.text}[{index.text}] = {name}"]
        check = self.group.operations.position(self.name, target)
        self.fails = True
        return [
            f"{name} = {value.text}",
            f"{source.text}[({check}(len({source.text}), {index.text}) or raise)] = {name}",
        ]

    def repeated(self, node):
        if len(node.left.elts) != 1 or not isinstance(node.left.elts[0], ast.Constant):
            raise Unsupported("repeat a single scalar literal", node.lineno)
        item = self.expr(node.left.elts[0])
        count = self.expr(node.right)
        if item.ty not in (INT, BOOL) or count.ty != INT:
            raise Unsupported("repeat an integer or boolean by an integer count", node.lineno)
        self.fails = True
        self.bounds.allocation(node.right)
        times = self.group.operations.repetition(self.name, node)
        return self.value(f"([{item.text}] * ({times}({count.text}) or raise))", list_of(item.ty))

    def range_list(self, node):
        arg = node.args[0]
        if not (
            isinstance(arg, ast.Call)
            and isinstance(arg.func, ast.Name)
            and arg.func.id == "range"
            and len(arg.args) == 1
            and not arg.keywords
            and "range" not in self.local_names
        ):
            raise Unsupported("construct a list from a bounded range", node.lineno)
        stop = arg.args[0]
        if (
            isinstance(stop, ast.BinOp)
            and isinstance(stop.op, ast.Add)
            and isinstance(stop.right, ast.Constant)
            and stop.right.value == 1
        ):
            stop = stop.left
        if not (
            isinstance(stop, ast.Call) and isinstance(stop.func, ast.Name) and stop.func.id == "len"
        ):
            raise Unsupported("bound the range by the length of an input", node.lineno)
        self.bounds.allocation(arg.args[0])
        source, _ = self.source(arg)
        return self.value(f"list({source})", list_of(INT))
