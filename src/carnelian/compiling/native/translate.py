"""Translate only expressions whose values and failure paths agree with the checked signature."""

import ast
import math
from dataclasses import dataclass

from ..source import signature
from ..values import BOOL, FLOAT, INT, NONE, TEXT, Shape, Unsupported, scalar
from .bounds import Bounds
from .collections import result_lists
from .errors import FAULT, Operations
from .flow import Flow
from .identity import Identity, mutable
from .rows import Rows


@dataclass(frozen=True)
class Value:
    """A typed expression. A borrowed result cannot be returned as an independent object."""

    text: str
    ty: Shape
    borrowed: bool = False
    parameter: int | None = None
    fails: bool = False
    number: int | float | None = None


SIGNS = {
    ast.Add: "+",
    ast.Sub: "-",
    ast.Mult: "*",
    ast.Div: "/",
    ast.FloorDiv: "//",
    ast.Mod: "%",
    ast.BitAnd: "&",
    ast.BitOr: "|",
    ast.BitXor: "^",
}
TESTS = {ast.Eq: "==", ast.NotEq: "!=", ast.Lt: "<", ast.LtE: "<=", ast.Gt: ">", ast.GtE: ">="}


def literal(value, line):
    ty = scalar(value)
    if not ty or (ty == FLOAT and not math.isfinite(value)):
        raise Unsupported("use finite builtin scalar literals", line)
    if ty == TEXT and not value.isprintable():
        raise Unsupported("pass non-printing text as a parameter", line)
    # A leading minus is an operator, not part of the literal. Keep it inside the operand.
    text = repr(value)
    number = value if ty in (INT, FLOAT) else None
    return Value(f"({text})" if text.startswith("-") else text, ty, number=number)


def translate(request, entry_name="run_entry"):
    source = request.source
    tree = ast.parse(source.text, source.filename)
    constants = {}
    definitions = {}
    for stmt in tree.body:
        if isinstance(stmt, ast.FunctionDef) and stmt.name in source.functions:
            definitions[stmt.name] = stmt
        if isinstance(stmt, ast.Assign | ast.AnnAssign):
            target = stmt.targets[0] if isinstance(stmt, ast.Assign) else stmt.target
            if isinstance(target, ast.Name) and target.id in source.constants:
                constants[target.id] = literal(ast.literal_eval(stmt.value), stmt.lineno)
    group = Group(definitions, constants)
    entry = group.function(source.name, request.arguments, entry_name)
    if entry.ty != request.result:
        raise Unsupported(
            "return a consistent type from every branch", definitions[source.name].lineno
        )
    pieces = [f"export {entry_name} to python"]
    if group.operations.failures:
        pieces = [f"export CallFault, {entry_name} to python", FAULT, *group.operations.helpers]
    pieces.extend(group.bodies)
    return (
        "\n\n\n".join(pieces) + "\n",
        tuple(group.operations.failures),
        tuple(group.checks),
    )


class Group:
    """One checked body per reachable function, with no dynamic calls."""

    def __init__(self, definitions, constants):
        self.definitions = definitions
        self.constants = constants
        self.operations = Operations()
        self.bodies = []
        self.entries = {}
        self.active = set()
        self.checks = set()

    def function(self, name, types, exported=None):
        node = self.definitions[name]
        if name in self.active:
            raise Unsupported("use a bounded loop instead of recursive calls", node.lineno)
        if name in self.entries:
            arguments, value = self.entries[name]
            if arguments != types:
                raise Unsupported("call each helper with consistent argument types", node.lineno)
            return value
        args = node.args
        params = args.posonlyargs + args.args + args.kwonlyargs
        hints, result = signature(node)
        if len(params) != len(types) or any(
            h and h != t for h, t in zip(hints, types, strict=True)
        ):
            raise Unsupported("pass each helper argument with its declared type", node.lineno)
        if not exported and args.kwonlyargs:
            raise Unsupported("call helpers with positional arguments", node.lineno)
        if any(ty == NONE for ty in types):
            raise Unsupported("pass concrete non-None argument types", node.lineno)
        rust = exported or f"local_{len(self.bodies) + len(self.active)}"
        self.active.add(name)
        body = Body(self, name, params, types, bool(exported))
        lines, returned = body.block(node.body)
        self.active.remove(name)
        if not returned:
            body.returns.add(NONE)
        if len(body.returns) != 1 or (result and result not in body.returns):
            raise Unsupported("return a single consistent type on all paths", node.lineno)
        ty = next(iter(body.returns))
        arguments = ", ".join(f"arg{i}: {t}" for i, t in enumerate(types))
        suffix = "" if ty == NONE else f" -> {ty}"
        if body.fails:
            suffix += " raise CallFault"
        head = f"def {rust}({arguments}){suffix}:"
        self.bodies.append("\n    ".join([head, *lines]))
        value = Value(rust, ty, fails=body.fails)
        self.entries[name] = types, value
        return value


class Body(Flow):
    """Local facts are specific to this function, not guesses based on an observed return."""

    def __init__(self, group, name, params, types, exported):
        self.group = group
        self.name = name
        self.fails = False
        self.returns = set()
        self.serial = 0
        self.value = Value
        self.builders = result_lists(group.definitions[name], signature(group.definitions[name])[1])
        self.local_names = {
            s.id
            for s in ast.walk(group.definitions[name])
            if isinstance(s, ast.Name) and isinstance(s.ctx, ast.Store)
        } | {p.arg for p in params}
        self.locals = {
            arg.arg: Value(f"arg{i}", ty, mutable(ty), i if exported else None)
            for i, (arg, ty) in enumerate(zip(params, types, strict=True))
        }

        self.bounds = Bounds(group.definitions[name], self.locals, group.checks)
        self.rows = Rows(self)
        self.identity = Identity(self)

    def expr(self, node):
        if isinstance(node, ast.Constant):
            return literal(node.value, node.lineno)
        if isinstance(node, ast.Name):
            values = self.locals if node.id in self.local_names else self.group.constants
            value = values.get(node.id)
            if value:
                return value
        if isinstance(node, (ast.List, ast.Tuple)) and node.elts:
            return self.sequence(node)
        if isinstance(node, ast.IfExp):
            test = self.condition(node.test)
            yes, no = self.expr(node.body), self.expr(node.orelse)
            if yes.ty == no.ty and yes.ty in (INT, BOOL, FLOAT, TEXT):
                return Value(
                    f"({yes.text} if {test} else {no.text})", yes.ty, yes.borrowed or no.borrowed
                )
        if (
            isinstance(node, ast.BinOp)
            and isinstance(node.op, ast.Mult)
            and isinstance(node.left, ast.List)
        ):
            return self.repeated(node)
        if isinstance(node, ast.Subscript) and isinstance(node.slice, ast.Slice):
            return self.slice(node)
        if (
            isinstance(node, ast.Call)
            and isinstance(node.func, ast.Attribute)
            and not node.args
            and not node.keywords
        ):
            owner = self.expr(node.func.value)
            if owner.ty == TEXT and node.func.attr in ("isalnum", "isascii"):
                if node.func.attr == "isalnum":
                    self.identity.classify(node.func.value)
                return Value(f"{owner.text}.{node.func.attr}()", BOOL)
        if isinstance(node, ast.BinOp) and isinstance(node.op, ast.Pow):
            return self.rows.power(node)
        if isinstance(node, ast.BinOp) and type(node.op) in SIGNS:
            return self.binary(node)
        if isinstance(node, ast.Subscript) and not isinstance(node.slice, ast.Slice):
            source, index = self.expr(node.value), self.expr(node.slice)
            if source.ty.name == "list" and index.ty == INT and self.bounds.proves(node):
                item = source.ty.items[0]
                return Value(f"{source.text}[{index.text}]", item, mutable(item))
            helper, result = self.group.operations.lookup(
                self.name, node, source.ty, index.ty, index.parameter
            )
            self.fails = True
            return Value(
                f"({helper}({source.text}, {index.text}) or raise)",
                result,
                mutable(result),
            )
        if isinstance(node, ast.Call) and isinstance(node.func, ast.Name) and not node.keywords:
            return self.call(node)
        if isinstance(node, ast.Compare) and len(node.ops) == 1 and type(node.ops[0]) in TESTS:
            left, right = self.expr(node.left), self.expr(node.comparators[0])
            if left.ty == right.ty and (
                left.ty in (INT, TEXT, BOOL)
                or (
                    left.ty == FLOAT and isinstance(node.ops[0], (ast.Gt, ast.GtE, ast.Lt, ast.LtE))
                )
            ):
                return Value(f"({left.text} {TESTS[type(node.ops[0])]} {right.text})", BOOL)
        if isinstance(node, ast.UnaryOp) and isinstance(node.op, ast.USub):
            arg = self.expr(node.operand)
            if arg.ty in (INT, FLOAT):
                if arg.number is not None:
                    return literal(-arg.number, node.lineno)
                return Value(f"(-{arg.text})", arg.ty)
        raise Unsupported("use a plain numeric expression or a same-file helper", node.lineno)

    def slice(self, node):
        value = self.expr(node.value)
        if value.ty != TEXT or node.slice.step is not None:
            raise Unsupported("use unit-step text slices", node.lineno)
        ends = []
        for part in (node.slice.lower, node.slice.upper):
            bound = None if part is None else self.expr(part)
            if bound and bound.ty != INT:
                raise Unsupported("slice with integer bounds", node.lineno)
            ends.append(bound.text if bound else "")
        return Value(f"{value.text}[{ends[0]}:{ends[1]}]", TEXT)

    def binary(self, node):
        left, right = self.expr(node.left), self.expr(node.right)
        sign = SIGNS[type(node.op)]
        ty = left.ty
        if {ty, right.ty} == {INT, FLOAT} and sign in ("+", "-", "*", "/"):
            if not self.bounds.exact_float(node.left if ty == INT else node.right):
                helper = self.group.operations.mixed(self.name, node, sign, ty, right.ty)
                self.fails = True
                return Value(f"({helper}({left.text}, {right.text}) or raise)", FLOAT)
            if ty == INT:
                left = Value(f"float({left.text})", FLOAT)
            else:
                right = Value(f"float({right.text})", FLOAT)
            ty = FLOAT
        if ty != right.ty or ty not in (INT, FLOAT) or (sign in ("&", "|", "^") and ty != INT):
            raise Unsupported("use operands with the same numeric type", node.lineno)
        if sign in ("/", "//", "%"):
            helper = self.group.operations.division(self.name, node, sign, ty)
            self.fails = True
            return Value(
                f"({helper}({left.text}, {right.text}) or raise)",
                FLOAT if sign == "/" else ty,
            )
        return Value(f"({left.text} {sign} {right.text})", ty)

    def call(self, node):
        name = node.func.id
        if name in self.local_names:
            raise Unsupported("call a plain same-file function", node.lineno)
        if name == "list" and len(node.args) == 1 and name not in self.group.definitions:
            return self.range_list(node)
        args = [self.expr(arg) for arg in node.args]
        if name in self.group.definitions:
            if name in ("len", "list", "range", "enumerate", "zip"):
                raise Unsupported(
                    "give helpers names distinct from builtin operations", node.lineno
                )
            fn = self.group.function(name, tuple(arg.ty for arg in args))
            call = f'{fn.text}({", ".join(arg.text for arg in args)})'
            if fn.fails:
                self.fails = True
                call = f"({call} or raise)"
            return Value(call, fn.ty)
        if name in ("min", "max") and len(args) >= 2 and all(x.ty == INT for x in args):
            return Value(f'{name}({", ".join(arg.text for arg in args)})', INT)
        if name == "len" and len(args) == 1 and args[0].ty.name in ("str", "list", "dict", "tuple"):
            return Value(f"len({args[0].text})", INT)
        raise Unsupported("use a direct call to a same-file helper", node.lineno)
