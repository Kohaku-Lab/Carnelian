"""Track mutable objects and the sources used by text classification."""

import ast
from dataclasses import dataclass

from ..values import TEXT, Unsupported
from .bounds import call


def mutable(ty):
    """A tuple may expose a mutable object any number of levels down."""
    return ty.name in ("list", "dict") or any(mutable(item) for item in ty.items)


@dataclass(frozen=True)
class Ascii:
    """Rust and Python can use different Unicode categories and table versions."""

    parameter: int

    def accepts(self, args):
        return args[self.parameter].isascii()


def origin(body, node):
    if isinstance(node, ast.Name):
        value = body.locals.get(node.id)
        if value and value.ty == TEXT:
            return value.parameter
    return None


class Identity:
    """Only independently created containers may escape, once per iteration."""

    def __init__(self, body):
        self.body = body
        self.chars = {}
        self.loops = []
        self.created = {}
        self.retained = set()

    def iterate(self, node):
        self.loops.append(node)
        if isinstance(node, ast.For):
            target, source = node.target, node.iter
            if call(source, "enumerate") and isinstance(target, ast.Tuple):
                target, source = target.elts[1], source.args[0]
            if isinstance(target, ast.Name) and target.id in self.body.bounds.fixed:
                self.chars[target.id] = origin(self.body, source)

    def classify(self, node):
        parameter = origin(self.body, node)
        if parameter is None and isinstance(node, ast.Name):
            parameter = self.chars.get(node.id)
        if parameter is None:
            raise Unsupported("classify only characters of a text parameter", node.lineno)
        self.body.group.checks.add(Ascii(parameter))

    def retain(self, node):
        if (
            not isinstance(node, ast.Name)
            or node.id in self.retained
            or self.created.get(node.id) != tuple(self.loops)
        ):
            raise Unsupported("create an independent container in each iteration", node.lineno)
        self.retained.add(node.id)
