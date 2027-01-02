"""Reference interpreter for the Pebble programming language."""

from __future__ import annotations

import re
import sys
from dataclasses import dataclass
from pathlib import Path
from typing import Any

I64_MIN = -(1 << 63)
I64_MAX = (1 << 63) - 1
INT_STR_RE = re.compile(r"^-?[0-9]+$")


class PebbleError(Exception):
    def __init__(self, line: int, message: str) -> None:
        super().__init__(f"line {line}: {message}")
        self.line = line
        self.message = message


class ReturnSignal(Exception):
    def __init__(self, value: Any) -> None:
        self.value = value


# ---------------------------------------------------------------------------
# Lexer
# ---------------------------------------------------------------------------

KEYWORDS = {
    "let", "fn", "if", "else", "while", "return",
    "true", "false", "null", "and", "or", "not",
}

TWO_CHAR_OPS = {"==": "EQ", "!=": "NE", "<=": "LE", ">=": "GE"}
ONE_CHAR_TOKS = {
    "+": "PLUS", "-": "MINUS", "*": "STAR", "/": "SLASH", "%": "PERCENT",
    "=": "ASSIGN", "<": "LT", ">": "GT",
    "(": "LPAREN", ")": "RPAREN", "{": "LBRACE", "}": "RBRACE",
    "[": "LBRACK", "]": "RBRACK", ",": "COMMA", ";": "SEMI",
}


@dataclass(frozen=True)
class Token:
    kind: str
    value: Any
    line: int


def tokenize(source: str) -> list[Token]:
    tokens: list[Token] = []
    i = 0
    n = len(source)
    line = 1
    nesting = 0  # inside () or []

    while i < n:
        ch = source[i]
        if ch == " " or ch == "\t" or ch == "\r":
            i += 1
            continue
        if ch == "#":
            while i < n and source[i] != "\n":
                i += 1
            continue
        if ch == "\n":
            if nesting == 0:
                tokens.append(Token("NEWLINE", "\n", line))
            line += 1
            i += 1
            continue
        if ch == '"':
            start_line = line
            i += 1
            chars: list[str] = []
            closed = False
            while i < n:
                c = source[i]
                if c == "\n" or c == "\r":
                    raise PebbleError(start_line, "unterminated string literal")
                if c == '"':
                    i += 1
                    closed = True
                    break
                if c == "\\":
                    i += 1
                    if i >= n:
                        raise PebbleError(start_line, "unterminated escape in string")
                    esc = source[i]
                    if esc == "n":
                        chars.append("\n")
                    elif esc == "t":
                        chars.append("\t")
                    elif esc == "r":
                        chars.append("\r")
                    elif esc == '"':
                        chars.append('"')
                    elif esc == "\\":
                        chars.append("\\")
                    else:
                        raise PebbleError(start_line, f"invalid escape sequence '\\{esc}'")
                    i += 1
                else:
                    chars.append(c)
                    i += 1
            if not closed:
                raise PebbleError(start_line, "unterminated string literal")
            tokens.append(Token("STR", "".join(chars), start_line))
            continue
        if ch.isdigit():
            start = i
            while i < n and source[i].isdigit():
                i += 1
            val = int(source[start:i])
            tokens.append(Token("INT", val, line))
            continue
        if ch.isalpha() or ch == "_":
            start = i
            while i < n and (source[i].isalnum() or source[i] == "_"):
                i += 1
            word = source[start:i]
            if word in KEYWORDS:
                tokens.append(Token(word.upper(), word, line))
            else:
                tokens.append(Token("IDENT", word, line))
            continue
        if i + 1 < n and source[i : i + 2] in TWO_CHAR_OPS:
            two = source[i : i + 2]
            tokens.append(Token(TWO_CHAR_OPS[two], two, line))
            i += 2
            continue
        if ch in ONE_CHAR_TOKS:
            kind = ONE_CHAR_TOKS[ch]
            if kind in ("LPAREN", "LBRACK"):
                nesting += 1
            elif kind in ("RPAREN", "RBRACK"):
                nesting = max(0, nesting - 1)
            tokens.append(Token(kind, ch, line))
            i += 1
            continue
        raise PebbleError(line, f"unexpected character {ch!r}")

    tokens.append(Token("EOF", None, line))
    return tokens


# ---------------------------------------------------------------------------
# AST Nodes
# ---------------------------------------------------------------------------

@dataclass(frozen=True)
class Literal:
    value: Any
    line: int


@dataclass(frozen=True)
class Var:
    name: str
    line: int


@dataclass(frozen=True)
class ListLit:
    items: list[Any]
    line: int


@dataclass(frozen=True)
class UnaryOp:
    op: str
    expr: Any
    line: int


@dataclass(frozen=True)
class BinaryOp:
    op: str
    left: Any
    right: Any
    line: int


@dataclass(frozen=True)
class Call:
    callee: Any
    args: list[Any]
    line: int


@dataclass(frozen=True)
class Index:
    target: Any
    index: Any
    line: int


@dataclass(frozen=True)
class FnExpr:
    params: list[str]
    body: list[Any]
    line: int


@dataclass(frozen=True)
class LetStmt:
    name: str
    expr: Any
    line: int


@dataclass(frozen=True)
class AssignStmt:
    name: str
    expr: Any
    line: int


@dataclass(frozen=True)
class IndexAssignStmt:
    target: Any
    index: Any
    expr: Any
    line: int


@dataclass(frozen=True)
class ExprStmt:
    expr: Any
    line: int


@dataclass(frozen=True)
class FnDecl:
    name: str
    params: list[str]
    body: list[Any]
    line: int


@dataclass(frozen=True)
class IfStmt:
    cond: Any
    then_body: list[Any]
    else_body: list[Any] | None
    line: int


@dataclass(frozen=True)
class WhileStmt:
    cond: Any
    body: list[Any]
    line: int


@dataclass(frozen=True)
class ReturnStmt:
    expr: Any | None
    line: int


# ---------------------------------------------------------------------------
# Parser
# ---------------------------------------------------------------------------

class Parser:
    def __init__(self, tokens: list[Token]) -> None:
        self.tokens = tokens
        self.pos = 0

    def cur(self) -> Token:
        return self.tokens[self.pos]

    def peek(self, offset: int = 1) -> Token:
        idx = min(self.pos + offset, len(self.tokens) - 1)
        return self.tokens[idx]

    def advance(self) -> Token:
        tok = self.tokens[self.pos]
        self.pos += 1
        return tok

    def expect(self, kind: str) -> Token:
        tok = self.cur()
        if tok.kind != kind:
            raise PebbleError(tok.line, f"expected {kind}, got {tok.kind} ({tok.value!r})")
        return self.advance()

    def skip_seps(self) -> None:
        while self.cur().kind in ("NEWLINE", "SEMI"):
            self.advance()

    def skip_newlines(self) -> None:
        while self.cur().kind == "NEWLINE":
            self.advance()

    def parse_program(self) -> list[Any]:
        stmts: list[Any] = []
        self.skip_seps()
        while self.cur().kind != "EOF":
            stmts.append(self.parse_stmt())
            self.expect_stmt_end()
            self.skip_seps()
        return stmts

    def expect_stmt_end(self) -> None:
        k = self.cur().kind
        if k in ("NEWLINE", "SEMI", "RBRACE", "EOF"):
            if k in ("NEWLINE", "SEMI"):
                self.advance()
        else:
            tok = self.cur()
            raise PebbleError(tok.line, f"unexpected token {tok.value!r} at end of statement")

    def parse_block(self) -> list[Any]:
        self.skip_newlines()
        self.expect("LBRACE")
        stmts: list[Any] = []
        self.skip_seps()
        while self.cur().kind != "RBRACE":
            if self.cur().kind == "EOF":
                raise PebbleError(self.cur().line, "unterminated block (missing '}')")
            stmts.append(self.parse_stmt())
            self.expect_stmt_end()
            self.skip_seps()
        self.expect("RBRACE")
        return stmts

    def parse_params(self) -> list[str]:
        self.expect("LPAREN")
        params: list[str] = []
        seen: set[str] = set()
        if self.cur().kind != "RPAREN":
            while True:
                tok = self.expect("IDENT")
                if tok.value in seen:
                    raise PebbleError(tok.line, f"duplicate parameter name {tok.value!r}")
                seen.add(tok.value)
                params.append(tok.value)
                if self.cur().kind == "COMMA":
                    self.advance()
                else:
                    break
        self.expect("RPAREN")
        return params

    def parse_stmt(self) -> Any:
        tok = self.cur()
        if tok.kind == "LET":
            self.advance()
            name_tok = self.expect("IDENT")
            self.expect("ASSIGN")
            expr = self.parse_expr()
            return LetStmt(name_tok.value, expr, tok.line)
        if tok.kind == "FN" and self.peek().kind == "IDENT":
            self.advance()
            name_tok = self.expect("IDENT")
            params = self.parse_params()
            body = self.parse_block()
            return FnDecl(name_tok.value, params, body, tok.line)
        if tok.kind == "IF":
            return self.parse_if()
        if tok.kind == "WHILE":
            self.advance()
            cond = self.parse_expr()
            body = self.parse_block()
            return WhileStmt(cond, body, tok.line)
        if tok.kind == "RETURN":
            self.advance()
            if self.cur().kind in ("NEWLINE", "SEMI", "RBRACE", "EOF"):
                return ReturnStmt(None, tok.line)
            return ReturnStmt(self.parse_expr(), tok.line)

        expr = self.parse_expr()
        if self.cur().kind == "ASSIGN":
            assign_tok = self.advance()
            rhs = self.parse_expr()
            if isinstance(expr, Var):
                return AssignStmt(expr.name, rhs, assign_tok.line)
            if isinstance(expr, Index):
                return IndexAssignStmt(expr.target, expr.index, rhs, assign_tok.line)
            raise PebbleError(assign_tok.line, "invalid assignment target")
        return ExprStmt(expr, tok.line)

    def parse_if(self) -> IfStmt:
        tok = self.expect("IF")
        cond = self.parse_expr()
        then_body = self.parse_block()
        else_body: list[Any] | None = None
        saved = self.pos
        self.skip_newlines()
        if self.cur().kind == "ELSE":
            self.advance()
            self.skip_newlines()
            if self.cur().kind == "IF":
                else_body = [self.parse_if()]
            else:
                else_body = self.parse_block()
        else:
            self.pos = saved
        return IfStmt(cond, then_body, else_body, tok.line)

    def parse_expr(self) -> Any:
        return self.parse_or()

    def parse_or(self) -> Any:
        node = self.parse_and()
        while self.cur().kind == "OR":
            tok = self.advance()
            node = BinaryOp("or", node, self.parse_and(), tok.line)
        return node

    def parse_and(self) -> Any:
        node = self.parse_not()
        while self.cur().kind == "AND":
            tok = self.advance()
            node = BinaryOp("and", node, self.parse_not(), tok.line)
        return node

    def parse_not(self) -> Any:
        if self.cur().kind == "NOT":
            tok = self.advance()
            return UnaryOp("not", self.parse_not(), tok.line)
        return self.parse_cmp()

    def parse_cmp(self) -> Any:
        node = self.parse_add()
        while self.cur().kind in ("EQ", "NE", "LT", "LE", "GT", "GE"):
            tok = self.advance()
            node = BinaryOp(tok.value, node, self.parse_add(), tok.line)
        return node

    def parse_add(self) -> Any:
        node = self.parse_mul()
        while self.cur().kind in ("PLUS", "MINUS"):
            tok = self.advance()
            node = BinaryOp(tok.value, node, self.parse_mul(), tok.line)
        return node

    def parse_mul(self) -> Any:
        node = self.parse_unary()
        while self.cur().kind in ("STAR", "SLASH", "PERCENT"):
            tok = self.advance()
            node = BinaryOp(tok.value, node, self.parse_unary(), tok.line)
        return node

    def parse_unary(self) -> Any:
        if self.cur().kind == "MINUS":
            tok = self.advance()
            return UnaryOp("-", self.parse_unary(), tok.line)
        return self.parse_postfix()

    def parse_postfix(self) -> Any:
        node = self.parse_primary()
        while True:
            if self.cur().kind == "LPAREN":
                tok = self.advance()
                args: list[Any] = []
                if self.cur().kind != "RPAREN":
                    while True:
                        args.append(self.parse_expr())
                        if self.cur().kind == "COMMA":
                            self.advance()
                        else:
                            break
                self.expect("RPAREN")
                node = Call(node, args, tok.line)
            elif self.cur().kind == "LBRACK":
                tok = self.advance()
                idx = self.parse_expr()
                self.expect("RBRACK")
                node = Index(node, idx, tok.line)
            else:
                break
        return node

    def parse_primary(self) -> Any:
        tok = self.cur()
        if tok.kind == "INT":
            self.advance()
            if tok.value > I64_MAX:
                raise PebbleError(tok.line, "integer literal exceeds 64-bit signed range")
            return Literal(tok.value, tok.line)
        if tok.kind == "STR":
            self.advance()
            return Literal(tok.value, tok.line)
        if tok.kind == "TRUE":
            self.advance()
            return Literal(True, tok.line)
        if tok.kind == "FALSE":
            self.advance()
            return Literal(False, tok.line)
        if tok.kind == "NULL":
            self.advance()
            return Literal(None, tok.line)
        if tok.kind == "IDENT":
            self.advance()
            return Var(tok.value, tok.line)
        if tok.kind == "LPAREN":
            self.advance()
            expr = self.parse_expr()
            self.expect("RPAREN")
            return expr
        if tok.kind == "LBRACK":
            self.advance()
            items: list[Any] = []
            if self.cur().kind != "RBRACK":
                while True:
                    items.append(self.parse_expr())
                    if self.cur().kind == "COMMA":
                        self.advance()
                        if self.cur().kind == "RBRACK":
                            break
                    else:
                        break
            self.expect("RBRACK")
            return ListLit(items, tok.line)
        if tok.kind == "FN":
            self.advance()
            params = self.parse_params()
            body = self.parse_block()
            return FnExpr(params, body, tok.line)
        raise PebbleError(tok.line, f"unexpected token {tok.kind} ({tok.value!r})")


# ---------------------------------------------------------------------------
# Runtime & Evaluator
# ---------------------------------------------------------------------------

class Env:
    __slots__ = ("values", "parent")

    def __init__(self, parent: Env | None = None) -> None:
        self.values: dict[str, Any] = {}
        self.parent = parent

    def define(self, name: str, value: Any, line: int) -> None:
        if name in self.values:
            raise PebbleError(line, f"variable {name!r} already declared in this scope")
        self.values[name] = value

    def get(self, name: str, line: int) -> Any:
        env: Env | None = self
        while env is not None:
            if name in env.values:
                return env.values[name]
            env = env.parent
        raise PebbleError(line, f"undefined variable {name!r}")

    def assign(self, name: str, value: Any, line: int) -> None:
        env: Env | None = self
        while env is not None:
            if name in env.values:
                env.values[name] = value
                return
            env = env.parent
        raise PebbleError(line, f"cannot assign to undeclared variable {name!r}")


class Closure:
    __slots__ = ("params", "body", "env")

    def __init__(self, params: list[str], body: list[Any], env: Env) -> None:
        self.params = params
        self.body = body
        self.env = env


class Builtin:
    __slots__ = ("name", "fn")

    def __init__(self, name: str, fn: Any) -> None:
        self.name = name
        self.fn = fn


def is_int(v: Any) -> bool:
    return type(v) is int


def is_bool(v: Any) -> bool:
    return type(v) is bool


def format_str_quoted(s: str) -> str:
    escaped = (
        s.replace("\\", "\\\\")
        .replace('"', '\\"')
        .replace("\n", "\\n")
        .replace("\t", "\\t")
        .replace("\r", "\\r")
    )
    return f'"{escaped}"'


def format_value(v: Any, nested: bool = False) -> str:
    if v is None:
        return "null"
    if type(v) is bool:
        return "true" if v else "false"
    if type(v) is int:
        return str(v)
    if type(v) is str:
        return format_str_quoted(v) if nested else v
    if type(v) is list:
        return "[" + ", ".join(format_value(item, nested=True) for item in v) + "]"
    return "<fn>"


def values_equal(a: Any, b: Any) -> bool:
    if type(a) is not type(b):
        return False
    if type(a) is list:
        return len(a) == len(b) and all(values_equal(x, y) for x, y in zip(a, b))
    if isinstance(a, (Closure, Builtin)):
        return a is b
    return a == b


def trunc_div_mod(a: int, b: int, line: int) -> tuple[int, int]:
    if b == 0:
        raise PebbleError(line, "division by zero")
    q = abs(a) // abs(b)
    if (a < 0) ^ (b < 0):
        q = -q
    r = a - q * b
    return q, r


class Interpreter:
    def __init__(self) -> None:
        self.globals = Env()
        self._install_builtins()

    def _install_builtins(self) -> None:
        def b_print(args: list[Any], line: int) -> None:
            print(" ".join(format_value(a, nested=False) for a in args))
            return None

        def b_len(args: list[Any], line: int) -> int:
            if len(args) != 1:
                raise PebbleError(line, f"len() expects 1 argument, got {len(args)}")
            v = args[0]
            if type(v) is str or type(v) is list:
                return len(v)
            raise PebbleError(line, f"len() unsupported for type {type(v).__name__}")

        def b_push(args: list[Any], line: int) -> None:
            if len(args) != 2:
                raise PebbleError(line, f"push() expects 2 arguments, got {len(args)}")
            if type(args[0]) is not list:
                raise PebbleError(line, "push() first argument must be a list")
            args[0].append(args[1])
            return None

        def b_pop(args: list[Any], line: int) -> Any:
            if len(args) != 1:
                raise PebbleError(line, f"pop() expects 1 argument, got {len(args)}")
            if type(args[0]) is not list:
                raise PebbleError(line, "pop() argument must be a list")
            if not args[0]:
                raise PebbleError(line, "pop() from empty list")
            return args[0].pop()

        def b_str(args: list[Any], line: int) -> str:
            if len(args) != 1:
                raise PebbleError(line, f"str() expects 1 argument, got {len(args)}")
            return format_value(args[0], nested=False)

        def b_int(args: list[Any], line: int) -> int:
            if len(args) != 1:
                raise PebbleError(line, f"int() expects 1 argument, got {len(args)}")
            v = args[0]
            if is_int(v):
                return v
            if type(v) is str:
                if not INT_STR_RE.match(v):
                    raise PebbleError(line, f"int() invalid integer string {v!r}")
                parsed = int(v)
                if parsed < I64_MIN or parsed > I64_MAX:
                    raise PebbleError(line, f"int() value out of 64-bit signed range: {v!r}")
                return parsed
            raise PebbleError(line, f"int() unsupported for type {type(v).__name__}")

        def b_slice(args: list[Any], line: int) -> Any:
            if len(args) != 3:
                raise PebbleError(line, f"slice() expects 3 arguments, got {len(args)}")
            seq, start, end = args
            if type(seq) is not list and type(seq) is not str:
                raise PebbleError(line, "slice() first argument must be a list or str")
            if not is_int(start) or not is_int(end):
                raise PebbleError(line, "slice() bounds must be integers")
            if start < 0 or end < start or end > len(seq):
                raise PebbleError(line, f"slice() bounds [{start}:{end}] out of range for length {len(seq)}")
            return seq[start:end]

        for name, fn in [
            ("print", b_print),
            ("len", b_len),
            ("push", b_push),
            ("pop", b_pop),
            ("str", b_str),
            ("int", b_int),
            ("slice", b_slice),
        ]:
            self.globals.values[name] = Builtin(name, fn)

    def run(self, stmts: list[Any]) -> None:
        self.exec_stmts(stmts, self.globals, in_function=False)

    def exec_stmts(self, stmts: list[Any], env: Env, in_function: bool) -> None:
        for stmt in stmts:
            t = type(stmt)
            if t is LetStmt:
                env.define(stmt.name, self.eval_expr(stmt.expr, env), stmt.line)
            elif t is AssignStmt:
                env.assign(stmt.name, self.eval_expr(stmt.expr, env), stmt.line)
            elif t is IndexAssignStmt:
                target = self.eval_expr(stmt.target, env)
                idx = self.eval_expr(stmt.index, env)
                val = self.eval_expr(stmt.expr, env)
                if type(target) is not list:
                    raise PebbleError(stmt.line, "index assignment requires a list")
                if not is_int(idx):
                    raise PebbleError(stmt.line, "list index must be an integer")
                if idx < 0 or idx >= len(target):
                    raise PebbleError(stmt.line, f"list index {idx} out of range (len={len(target)})")
                target[idx] = val
            elif t is ExprStmt:
                self.eval_expr(stmt.expr, env)
            elif t is FnDecl:
                env.define(stmt.name, Closure(stmt.params, stmt.body, env), stmt.line)
            elif t is IfStmt:
                cond = self.eval_expr(stmt.cond, env)
                if not is_bool(cond):
                    raise PebbleError(stmt.line, "if condition must be a boolean")
                if cond:
                    self.exec_stmts(stmt.then_body, Env(env), in_function)
                elif stmt.else_body is not None:
                    self.exec_stmts(stmt.else_body, Env(env), in_function)
            elif t is WhileStmt:
                while True:
                    cond = self.eval_expr(stmt.cond, env)
                    if not is_bool(cond):
                        raise PebbleError(stmt.line, "while condition must be a boolean")
                    if not cond:
                        break
                    self.exec_stmts(stmt.body, Env(env), in_function)
            elif t is ReturnStmt:
                if not in_function:
                    raise PebbleError(stmt.line, "return statement outside of function")
                val = None if stmt.expr is None else self.eval_expr(stmt.expr, env)
                raise ReturnSignal(val)
            else:
                raise PebbleError(getattr(stmt, "line", 1), f"unknown statement {t.__name__}")

    def eval_expr(self, expr: Any, env: Env) -> Any:
        t = type(expr)
        if t is Literal:
            return expr.value
        if t is Var:
            return env.get(expr.name, expr.line)
        if t is ListLit:
            return [self.eval_expr(item, env) for item in expr.items]
        if t is FnExpr:
            return Closure(expr.params, expr.body, env)
        if t is UnaryOp:
            val = self.eval_expr(expr.expr, env)
            if expr.op == "-":
                if not is_int(val):
                    raise PebbleError(expr.line, "unary '-' requires an integer")
                return -val
            if expr.op == "not":
                if not is_bool(val):
                    raise PebbleError(expr.line, "'not' requires a boolean")
                return not val
        if t is BinaryOp:
            op = expr.op
            if op == "and":
                lv = self.eval_expr(expr.left, env)
                if not is_bool(lv):
                    raise PebbleError(expr.line, "'and' left operand must be a boolean")
                if not lv:
                    return False
                rv = self.eval_expr(expr.right, env)
                if not is_bool(rv):
                    raise PebbleError(expr.line, "'and' right operand must be a boolean")
                return rv
            if op == "or":
                lv = self.eval_expr(expr.left, env)
                if not is_bool(lv):
                    raise PebbleError(expr.line, "'or' left operand must be a boolean")
                if lv:
                    return True
                rv = self.eval_expr(expr.right, env)
                if not is_bool(rv):
                    raise PebbleError(expr.line, "'or' right operand must be a boolean")
                return rv
            lv = self.eval_expr(expr.left, env)
            rv = self.eval_expr(expr.right, env)
            if op == "==":
                return values_equal(lv, rv)
            if op == "!=":
                return not values_equal(lv, rv)
            if op == "+":
                if is_int(lv) and is_int(rv):
                    return lv + rv
                if type(lv) is str and type(rv) is str:
                    return lv + rv
                if type(lv) is list and type(rv) is list:
                    return lv + rv
                raise PebbleError(expr.line, f"unsupported '+' for {type(lv).__name__} and {type(rv).__name__}")
            if op == "-":
                if is_int(lv) and is_int(rv):
                    return lv - rv
                raise PebbleError(expr.line, "'-' requires integer operands")
            if op == "*":
                if is_int(lv) and is_int(rv):
                    return lv * rv
                raise PebbleError(expr.line, "'*' requires integer operands")
            if op == "/":
                if is_int(lv) and is_int(rv):
                    return trunc_div_mod(lv, rv, expr.line)[0]
                raise PebbleError(expr.line, "'/' requires integer operands")
            if op == "%":
                if is_int(lv) and is_int(rv):
                    return trunc_div_mod(lv, rv, expr.line)[1]
                raise PebbleError(expr.line, "'%' requires integer operands")
            if op in ("<", "<=", ">", ">="):
                if (is_int(lv) and is_int(rv)) or (type(lv) is str and type(rv) is str):
                    if op == "<":
                        return lv < rv
                    if op == "<=":
                        return lv <= rv
                    if op == ">":
                        return lv > rv
                    return lv >= rv
                raise PebbleError(expr.line, f"'{op}' requires two ints or two strings")
        if t is Index:
            target = self.eval_expr(expr.target, env)
            idx = self.eval_expr(expr.index, env)
            if not is_int(idx):
                raise PebbleError(expr.line, "index must be an integer")
            if type(target) is list or type(target) is str:
                if idx < 0 or idx >= len(target):
                    raise PebbleError(expr.line, f"index {idx} out of range (len={len(target)})")
                return target[idx]
            raise PebbleError(expr.line, "indexing requires a list or string")
        if t is Call:
            callee = self.eval_expr(expr.callee, env)
            args = [self.eval_expr(a, env) for a in expr.args]
            if type(callee) is Builtin:
                return callee.fn(args, expr.line)
            if type(callee) is Closure:
                if len(args) != len(callee.params):
                    raise PebbleError(
                        expr.line,
                        f"function expected {len(callee.params)} argument(s), got {len(args)}",
                    )
                call_env = Env(callee.env)
                for p, a in zip(callee.params, args):
                    call_env.values[p] = a
                try:
                    self.exec_stmts(callee.body, call_env, in_function=True)
                except ReturnSignal as ret:
                    return ret.value
                return None
            raise PebbleError(expr.line, "attempted to call a non-function value")
        raise PebbleError(getattr(expr, "line", 1), f"unknown expression {t.__name__}")


def main(argv: list[str]) -> int:
    if len(argv) != 1:
        print("usage: pebble <source-file>", file=sys.stderr)
        return 2
    path = Path(argv[0])
    try:
        source = path.read_text(encoding="utf-8")
    except OSError as exc:
        print(f"error: cannot read {path}: {exc}", file=sys.stderr)
        return 1
    sys.setrecursionlimit(max(sys.getrecursionlimit(), 5000))
    try:
        tokens = tokenize(source)
        stmts = Parser(tokens).parse_program()
        Interpreter().run(stmts)
    except PebbleError as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
