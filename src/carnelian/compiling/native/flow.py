"""Control flow with fixed local types, lexical loop variables and no writes to caller data."""

import ast

from ..values import BOOL, FLOAT, INT, NONE, TEXT, Shape, Unsupported
from .bounds import ZERO
from .collections import Collections
from .identity import mutable


def lines(block):
    return ["    " + line for line in block]


class Flow(Collections):
    """A control-flow join retains only names bound before the split."""

    def block(self, nodes):
        result = []
        done = False
        for node in nodes:
            if done:
                raise Unsupported("remove unreachable statements", node.lineno)
            if isinstance(node, ast.Pass):
                result.append("pass")
            elif isinstance(node, ast.Expr) and isinstance(node.value, ast.Constant):
                continue
            elif isinstance(node, ast.Return):
                result.extend(self.return_value(node))
                done = True
            elif isinstance(node, ast.If):
                branch, done = self.branch(node)
                result.extend(branch)
            elif isinstance(node, ast.For | ast.While):
                result.extend(self.loop(node))
            elif isinstance(node, ast.Break | ast.Continue):
                result.append("break" if isinstance(node, ast.Break) else "continue")
            elif isinstance(node, ast.Assign) and len(node.targets) == 1:
                result.extend(self.assignment(node.targets[0], node.value))
            elif isinstance(node, ast.AugAssign) and isinstance(node.target, ast.Name):
                expression = ast.copy_location(ast.BinOp(node.target, node.op, node.value), node)
                result.append(self.assign(node.target, self.expr(expression)))
            elif isinstance(node, ast.Expr) and isinstance(node.value, ast.Call):
                result.append(self.append(node.value))
            else:
                raise Unsupported(
                    f"keep {type(node).__name__} outside this calculation", node.lineno
                )
        return result or ["pass"], done

    def return_value(self, node):
        if node.value is None or isinstance(node.value, ast.Constant) and node.value.value is None:
            self.returns.add(NONE)
            return ["return"]
        value = self.expr(node.value)
        if value.borrowed and mutable(value.ty):
            raise Unsupported("return a fresh container instead of a borrowed one", node.lineno)
        self.returns.add(value.ty)
        if value.ty == NONE:
            return [value.text, "return"]
        return ["return " + value.text]

    def branch(self, node):
        test = self.condition(node.test)
        start = self.locals.copy()
        yes, returns = self.block(node.body)
        left = self.locals
        self.locals = start.copy()
        result = [f"if {test}:", *lines(yes)]
        if node.orelse:
            no, other = self.block(node.orelse)
            result.extend(["else:", *lines(no)])
            returns &= other
        else:
            returns = False
        self.locals = self.merge(start, left, self.locals, node)
        return result, returns

    def merge(self, start, left, right, node):
        merged = {}
        for key, before in start.items():
            a, b = left[key], right[key]
            if a == b:
                merged[key] = a
            elif a.ty == b.ty:
                merged[key] = self.value(before.text, a.ty, a.borrowed or b.borrowed)
            else:
                raise Unsupported("keep the same type on both paths", node.lineno)
        return merged

    def condition(self, node):
        if isinstance(node, ast.BoolOp):
            sign = " and " if isinstance(node.op, ast.And) else " or "
            return "(" + sign.join(self.condition(v) for v in node.values) + ")"
        if isinstance(node, ast.UnaryOp) and isinstance(node.op, ast.Not):
            return f"(not {self.condition(node.operand)})"
        value = self.expr(node)
        if value.ty not in (INT, BOOL, FLOAT, TEXT) and value.ty.name not in ("list", "dict"):
            raise Unsupported("test a scalar or container explicitly", node.lineno)
        return value.text

    def loop(self, node):
        if node.orelse:
            raise Unsupported("move loop-else logic outside the loop", node.lineno)
        start = self.locals.copy()
        if isinstance(node, ast.While):
            head = "while " + self.condition(node.test)
        else:
            source, items = self.source(node.iter)
            target = self.bind(node.target, items)
            self.bounds.loop(node.target, node.iter, items)
            self.rows.loop(node)
            head = f"for {target} in {source}"
        self.identity.iterate(node)
        body, _ = self.block(node.body)
        self.identity.loops.pop()
        self.locals = self.merge(start, start, self.locals, node)
        return [head + ":", *lines(body)]

    def bind(self, target, items):
        if (
            isinstance(target, ast.Tuple)
            and items.name == "tuple"
            and len(target.elts) == len(items.items)
        ):
            parts = zip(target.elts, items.items, strict=True)
            return ", ".join(self.bind(part, ty) for part, ty in parts)
        if not isinstance(target, ast.Name) or target.id in self.locals:
            raise Unsupported("use a fresh name for each loop variable", target.lineno)
        name = self.fresh()
        if target.id != "_":
            self.locals[target.id] = self.value(name, items, mutable(items))
        else:
            name = "_"
        return name

    def source(self, node):
        if isinstance(node, ast.Call) and isinstance(node.func, ast.Name) and not node.keywords:
            name = node.func.id
            if name in self.local_names or name in self.group.definitions:
                raise Unsupported("use an unshadowed builtin iterator", node.lineno)
            if name == "range" and 1 <= len(node.args) <= 3:
                parts = [self.expr(arg) for arg in node.args]
                if len(parts) == 3 and self.bounds.number(node.args[2]) not in (
                    ZERO.plus(1),
                    ZERO.plus(-1),
                ):
                    raise Unsupported("use a unit range step", node.lineno)
                if all(v.ty == INT for v in parts):
                    return f'range({", ".join(v.text for v in parts)})', INT
            if name == "enumerate" and len(node.args) in (1, 2):
                source, item = self.source(node.args[0])
                start = ""
                if len(node.args) == 2:
                    value = self.expr(node.args[1])
                    if value.ty != INT:
                        raise Unsupported("start enumerate at an integer", node.lineno)
                    start = ", " + value.text
                return f"enumerate({source}{start})", Shape("tuple", (INT, item))
            if name == "zip" and 2 <= len(node.args) <= 8:
                parts = [self.source(v) for v in node.args]
                return f'zip({", ".join(src for src,_ in parts)})', Shape(
                    "tuple", tuple(t for _, t in parts)
                )
        value = self.expr(node)
        if value.ty == TEXT:
            return value.text, TEXT
        if value.ty.name == "list" and value.borrowed:
            return value.text, value.ty.items[0]
        raise Unsupported("iterate over a read-only input or range", node.lineno)

    def fresh(self):
        self.serial += 1
        return f"value{self.serial}"

    def assign(self, target, value):
        if not isinstance(target, ast.Name):
            raise Unsupported("assign a local name", target.lineno)
        old = self.locals.get(target.id)
        if old is not None and (old.ty != value.ty or old.ty.items or old.parameter is not None):
            raise Unsupported(
                "keep one scalar type for a local and leave parameters unchanged", target.lineno
            )
        if old is None and mutable(value.ty):
            self.identity.created[target.id] = tuple(self.identity.loops)
        name = old.text if old else self.fresh()
        self.locals[target.id] = self.value(name, value.ty, value.borrowed, value.parameter)
        return f"{name} = {value.text}"

    def append(self, node):
        if (
            not isinstance(node.func, ast.Attribute)
            or node.func.attr != "append"
            or len(node.args) != 1
            or node.keywords
            or not isinstance(node.func.value, ast.Name)
        ):
            raise Unsupported("only append to a list created in this function", node.lineno)
        receiver = self.expr(node.func.value)
        item = self.expr(node.args[0])
        if (
            receiver.borrowed
            or receiver.ty.name != "list"
            or receiver.ty.items != (item.ty,)
            or item.borrowed
        ):
            raise Unsupported("append independent values to a new local list", node.lineno)
        if mutable(item.ty):
            self.identity.retain(node.args[0])
        return f"{receiver.text}.append({item.text})"
