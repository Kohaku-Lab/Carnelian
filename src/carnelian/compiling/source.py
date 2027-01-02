"""Match live functions to unexecuted Python source and freeze their dependencies."""

import ast
import builtins
import dis
import inspect
import math
import struct
import tokenize
from collections import Counter
from dataclasses import dataclass
from types import BuiltinFunctionType, CodeType, FunctionType, ModuleType

from .values import Unsupported, annotation, scalar

BUILTINS = vars(builtins).copy()
UNICODE_METHODS = frozenset(
    [
        "capitalize",
        "casefold",
        "lower",
        "upper",
        "title",
        "swapcase",
        "isalnum",
        "isalpha",
        "isdecimal",
        "isdigit",
        "isnumeric",
        "islower",
        "isupper",
        "isspace",
        "istitle",
        "strip",
        "lstrip",
        "rstrip",
        "split",
        "rsplit",
        "splitlines",
    ]
)
MISSING = object()
MATH = {name: value for name, value in vars(math).items() if not name.startswith("_")}


@dataclass(frozen=True)
class Source:
    """The original source, with the entry and all dependencies in source coordinates."""

    filename: str
    text: str
    name: str
    functions: tuple[str, ...]
    constants: tuple[str, ...]
    standard: tuple[tuple[str, str], ...] = ()


def bindings(node):
    """Include conditional rebindings, but not assignments inside a nested scope."""
    if isinstance(node, ast.FunctionDef | ast.AsyncFunctionDef | ast.ClassDef):
        yield node.name
        return
    if isinstance(node, ast.Name) and not isinstance(node.ctx, ast.Load):
        yield node.id
    elif isinstance(node, ast.alias):
        yield node.asname or node.name.partition(".")[0]
    elif isinstance(node, ast.ExceptHandler | ast.MatchAs | ast.MatchStar) and node.name:
        yield node.name
    elif isinstance(node, ast.MatchMapping) and node.rest:
        yield node.rest
    for child in ast.iter_child_nodes(node):
        yield from bindings(child)


def globals_used(code):
    """Use Python's own scope decisions, including globals read in comprehensions."""
    for op in dis.get_instructions(code):
        if op.opname in ("STORE_GLOBAL", "DELETE_GLOBAL"):
            raise Unsupported(
                f"keep {op.argval} local instead of changing a global binding",
                op.positions.lineno or code.co_firstlineno,
            )
        if op.opname == "LOAD_GLOBAL":
            yield op.argval, op.positions.lineno or code.co_firstlineno
    for part in code.co_consts:
        if type(part) is CodeType:
            yield from globals_used(part)


def literal(node, value):
    """A constant has to agree with its source before its identity can be guarded."""
    try:
        expected = ast.literal_eval(node)
    except (ValueError, TypeError):
        return False
    if type(expected) is not type(value) or scalar(value) is None:
        return False
    if type(value) is float:
        return struct.pack("!d", value) == struct.pack("!d", expected)
    return value == expected


def snapshot(value, depth=0):
    """Compare only exact builtins. Never compare a live container or call user equality."""
    if depth >= 24:
        raise Unsupported("use shallow module constants")
    kind = type(value)
    if kind is list or kind is tuple:
        return kind, tuple(snapshot(v, depth + 1) for v in value)
    if kind is dict:
        return kind, tuple(
            (snapshot(k, depth + 1), snapshot(v, depth + 1)) for k, v in value.items()
        )
    if scalar(value) is None:
        raise Unsupported("keep module constants to builtin values")
    return kind, struct.pack("!d", value) if kind is float else value


def defaults(fn, node):
    """Keep only immutable defaults that are still the literals in the declaration."""
    args = node.args
    actual = () if fn.__defaults__ is None else fn.__defaults__
    named = {} if fn.__kwdefaults__ is None else fn.__kwdefaults__
    pairs = [(arg.arg, v) for arg, v in zip(args.kwonlyargs, args.kw_defaults, strict=True) if v]
    if (
        type(actual) is not tuple
        or type(named) is not dict
        or len(args.defaults) != len(actual)
        or len(named) != len(pairs)
        or any(not literal(n, v) for n, v in zip(args.defaults, actual, strict=True))
        or any(not literal(n, named.get(k, MISSING)) for k, n in pairs)
    ):
        raise Unsupported("use unchanged scalar literal defaults", node.lineno)
    return tuple(named.items())


def signature(node):
    """Read annotations only from syntax, not __annotations__ or a lazy annotator."""
    args = node.args
    if args.vararg or args.kwarg:
        raise Unsupported("use named parameters instead of *args and **kwargs", node.lineno)
    params = args.posonlyargs + args.args + args.kwonlyargs
    hints = tuple(annotation(p.annotation) for p in params)
    return hints, annotation(node.returns)


class ForwardReference(Exception):
    """A definition further down in the same module has not run yet."""


class Guard:
    """References retained in the caller, never sent to the build worker."""

    def __init__(self, fn, wrapper, *, loading=False):
        self.namespace = fn.__globals__
        if type(self.namespace) is not dict or type(fn.__builtins__) is not dict:
            raise Unsupported("use a plain module namespace")
        self.names = {}
        self.functions = []
        self.builtins = []
        self.wrapper = wrapper
        self.direct = None
        self.standard = {}
        self.attributes = {}
        self.containers = {}
        self.ascii_only = False
        self.source = self.read(fn, loading)

    def read(self, fn, loading):
        code = fn.__code__
        filename = code.co_filename
        with tokenize.open(filename) as stream:
            text = stream.read()
        tree = ast.parse(text, filename)
        module = compile(tree, filename, "exec", dont_inherit=True)
        codes = {c.co_name: c for c in module.co_consts if type(c) is CodeType}
        counts = Counter(bindings(tree))
        definitions = {n.name: n for n in tree.body if isinstance(n, ast.FunctionDef)}
        constants = {}
        for stmt in tree.body:
            if isinstance(stmt, ast.Assign) and len(stmt.targets) == 1:
                target = stmt.targets[0]
            elif isinstance(stmt, ast.AnnAssign):
                target = stmt.target
            else:
                continue
            if isinstance(target, ast.Name):
                constants[target.id] = stmt.value

        pending = [(code.co_name, fn)]
        found = {}
        values = {}
        while pending:
            name, current = pending.pop()
            if name in found:
                if found[name] is not current:
                    raise Unsupported(
                        f"restore the original definition of {name}", code.co_firstlineno
                    )
                continue
            node = definitions.get(name)
            original = codes.get(name)
            if (
                not node
                or counts[name] != 1
                or current.__globals__ is not self.namespace
                or type(current.__builtins__) is not dict
                or original is None
                or current.__code__.co_filename != filename
                or original != current.__code__
                or original.co_firstlineno != current.__code__.co_firstlineno
                or current.__closure__
                or inspect.isgeneratorfunction(current)
                or (current is not fn and node.decorator_list)
            ):
                raise Unsupported(
                    f"define {name} once as a synchronous top-level function in this file",
                    current.__code__.co_firstlineno,
                )
            found[name] = current
            self.ascii_only |= any(
                isinstance(op, ast.Attribute) and op.attr in UNICODE_METHODS
                for op in ast.walk(node)
            )
            self.functions.append(
                (current, current.__code__, current.__defaults__, defaults(current, node))
            )
            if current is fn:
                self.hints, self.result = signature(node)
            else:
                signature(node)

            for key, line in globals_used(current.__code__):
                value = self.namespace.get(key, MISSING)
                if key == code.co_name:
                    # With explicit select the caller can keep the original binding
                    # or install the wrapper before the first call.
                    if value is fn:
                        self.direct = key
                    elif value is not MISSING and value is not self.wrapper:
                        raise Unsupported(f"restore the original definition of {key}", line)
                    self.names[key] = self.wrapper if value is MISSING else value
                elif (
                    key in BUILTINS
                    and value is MISSING
                    and current.__builtins__.get(key) is BUILTINS[key]
                ):
                    self.builtins.append((current.__builtins__, key, BUILTINS[key]))
                elif value is math and type(math) is ModuleType:
                    self.names[key] = value
                    self.standard[key] = "math"
                    for attr in ast.walk(node):
                        if (
                            isinstance(attr, ast.Attribute)
                            and isinstance(attr.value, ast.Name)
                            and attr.value.id == key
                            and attr.attr in MATH
                        ):
                            self.attributes[attr.attr] = MATH[attr.attr]
                elif (
                    type(value) is BuiltinFunctionType
                    and value is MATH.get(value.__name__)
                    and value.__self__ is math
                ):
                    self.names[key] = value
                    self.standard[key] = value.__name__
                elif loading and value is MISSING and (key in definitions or key in constants):
                    raise ForwardReference
                elif key in definitions and type(value) is FunctionType and counts[key] == 1:
                    self.names[key] = value
                    pending.append((key, value))
                elif (
                    key in constants
                    and counts[key] == 1
                    and (type(value) is list or type(value) is dict or type(value) is tuple)
                ):
                    expected = snapshot(ast.literal_eval(constants[key]))
                    if snapshot(value) != expected:
                        raise Unsupported(f"restore the literal contents of {key}", line)
                    self.names[key] = value
                    self.containers[key] = expected
                    values[key] = None
                elif key in constants and counts[key] == 1 and literal(constants[key], value):
                    self.names[key] = value
                    values[key] = None
                else:
                    raise Unsupported(
                        f"make {key} an unchanged literal or a plain helper in the same file", line
                    )
        return Source(
            filename, text, code.co_name, tuple(found), tuple(values), tuple(self.standard.items())
        )

    def valid(self):
        """An in-place code or defaults change matters even when the name is unchanged."""
        for fn, code, positional, named in self.functions:
            if fn.__code__ is not code or fn.__defaults__ is not positional:
                return False
            actual = fn.__kwdefaults__
            if actual is not None and type(actual) is not dict:
                return False
            if len(actual or ()) != len(named):
                return False
            for key, expected in named:
                if actual.get(key, MISSING) is not expected:
                    return False
        if self.direct is not None:
            if self.namespace.get(self.direct) is self.wrapper:
                self.names[self.direct] = self.wrapper
            self.direct = None
        if self.attributes and (
            type(math) is not ModuleType
            or any(vars(math).get(k, MISSING) is not v for k, v in self.attributes.items())
        ):
            return False
        for name, value in self.names.items():
            if self.namespace.get(name, MISSING) is not value:
                return False
        try:
            if any(
                snapshot(self.names[name]) != expected for name, expected in self.containers.items()
            ):
                return False
        except (Unsupported, RuntimeError, RecursionError):
            return False
        for namespace, name, value in self.builtins:
            if name in self.namespace or namespace.get(name) is not value:
                return False
        return True
