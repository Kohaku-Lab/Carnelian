import sys


class EvalError(Exception):
    def __init__(self, col: int, message: str) -> None:
        self.col = col
        self.message = message


def tokenize(line: str, start: int) -> list[tuple[str, str, int]]:
    tokens: list[tuple[str, str, int]] = []
    i, n = start, len(line)
    while i < n:
        ch = line[i]
        if ch in " \t":
            i += 1
            continue
        col = i + 1
        if ch.isascii() and ch.isdigit():
            j = i
            while j < n and line[j].isascii() and line[j].isdigit():
                j += 1
            tokens.append(("INT", line[i:j], col))
            i = j
        elif ch.isascii() and (ch.isalpha() or ch == "_"):
            j = i
            while j < n and line[j].isascii() and (line[j].isalnum() or line[j] == "_"):
                j += 1
            tokens.append(("IDENT", line[i:j], col))
            i = j
        elif ch in "+-*/%()":
            tokens.append((ch, ch, col))
            i += 1
        else:
            raise EvalError(col, f"unexpected character '{ch}'")
    tokens.append(("EOF", "", n + 1))
    return tokens


class Parser:
    def __init__(self, tokens: list[tuple[str, str, int]]) -> None:
        self.tokens = tokens
        self.pos = 0

    def peek(self) -> tuple[str, str, int]:
        return self.tokens[self.pos]

    def next_tok(self) -> tuple[str, str, int]:
        tok = self.tokens[self.pos]
        self.pos += 1
        return tok

    def parse(self) -> tuple:
        node = self.parse_expr()
        kind, text, col = self.peek()
        if kind != "EOF":
            raise EvalError(col, f"unexpected token '{text}'")
        return node

    def parse_expr(self) -> tuple:
        node = self.parse_term()
        while self.peek()[0] in ("+", "-"):
            op, _, col = self.next_tok()
            node = ("bin", op, node, self.parse_term(), col)
        return node

    def parse_term(self) -> tuple:
        node = self.parse_unary()
        while self.peek()[0] in ("*", "/", "%"):
            op, _, col = self.next_tok()
            node = ("bin", op, node, self.parse_unary(), col)
        return node

    def parse_unary(self) -> tuple:
        if self.peek()[0] in ("+", "-"):
            op, _, col = self.next_tok()
            return ("un", op, self.parse_unary(), col)
        return self.parse_primary()

    def parse_primary(self) -> tuple:
        kind, text, col = self.peek()
        if kind == "INT":
            self.next_tok()
            return ("num", int(text), col)
        if kind == "IDENT":
            self.next_tok()
            return ("var", text, col)
        if kind == "(":
            self.next_tok()
            node = self.parse_expr()
            if self.peek()[0] != ")":
                raise EvalError(self.peek()[2], "expected ')'")
            self.next_tok()
            return node
        raise EvalError(col, "expected expression")


def evaluate(node: tuple, env: dict[str, int]) -> int:
    tag = node[0]
    if tag == "num":
        return node[1]
    if tag == "var":
        if node[1] not in env:
            raise EvalError(node[2], f"undefined variable '{node[1]}'")
        return env[node[1]]
    if tag == "un":
        v = evaluate(node[2], env)
        return v if node[1] == "+" else -v
    op, left, right, col = node[1], evaluate(node[2], env), evaluate(node[3], env), node[4]
    if op == "+":
        return left + right
    if op == "-":
        return left - right
    if op == "*":
        return left * right
    if right == 0:
        raise EvalError(col, "division by zero")
    q = abs(left) // abs(right)
    if (left < 0) ^ (right < 0):
        q = -q
    return q if op == "/" else left - q * right


def process_line(line: str, env: dict[str, int]) -> str | None:
    i, n = 0, len(line)
    while i < n and line[i] in " \t":
        i += 1
    if i == n or line[i] == "#":
        return None
    start_col = i + 1
    j = i
    while j < n and line[j] not in " \t":
        j += 1
    kw = line[i:j]
    if kw == "EVAL":
        return str(evaluate(Parser(tokenize(line, j)).parse(), env))
    if kw != "SET":
        raise EvalError(start_col, "unknown statement")
    k = j
    while k < n and line[k] in " \t":
        k += 1
    if k == n or not (line[k].isascii() and (line[k].isalpha() or line[k] == "_")):
        raise EvalError(k + 1, "expected identifier")
    m = k
    while m < n and line[m].isascii() and (line[m].isalnum() or line[m] == "_"):
        m += 1
    name = line[k:m]
    while m < n and line[m] in " \t":
        m += 1
    if m == n or line[m] != "=":
        raise EvalError(m + 1, "expected '='")
    val = evaluate(Parser(tokenize(line, m + 1)).parse(), env)
    env[name] = val
    return f"{name} = {val}"


def main() -> None:
    sys.stdin.reconfigure(encoding="utf-8")
    sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    env: dict[str, int] = {}
    for line_no, line in enumerate(sys.stdin.read().splitlines(), start=1):
        try:
            out = process_line(line, env)
            if out is not None:
                print(out)
        except EvalError as err:
            print(f"ERROR line {line_no} col {err.col}: {err.message}")


if __name__ == "__main__":
    main()
