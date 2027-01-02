import re
import sys
from dataclasses import dataclass, field


IDENT: re.Pattern[str] = re.compile(r"[A-Za-z_][A-Za-z_0-9]*")
TOKEN: re.Pattern[str] = re.compile(rf"{IDENT.pattern}|[0-9]+|[+*/%()-]|[ \t]+")


class FormulaError(Exception):
    column: int

    def __init__(self, column: int, message: str) -> None:
        super().__init__(message)
        self.column = column


@dataclass(frozen=True, slots=True)
class Token:
    text: str
    column: int


def skip_spaces(line: str, pos: int) -> int:
    while pos < len(line) and line[pos] in " \t":
        pos += 1
    return pos


def tokenize(line: str, pos: int) -> list[Token]:
    tokens: list[Token] = []
    while pos < len(line):
        match = TOKEN.match(line, pos)
        if match is None:
            raise FormulaError(pos + 1, f"unexpected character '{line[pos]}'")
        if line[pos] not in " \t":
            tokens.append(Token(match[0], pos + 1))
        pos = match.end()
    tokens.append(Token("", len(line) + 1))
    return tokens


@dataclass(slots=True)
class Parser:
    tokens: list[Token]
    pos: int = 0
    postfix: list[Token] = field(default_factory=list)

    @property
    def current(self) -> Token:
        return self.tokens[self.pos]

    def take(self) -> Token:
        token = self.current
        self.pos += 1
        return token

    def parse(self) -> list[Token]:
        self.expression()
        if extra := self.current.text:
            raise FormulaError(self.current.column, f"unexpected token '{extra}'")
        return self.postfix

    def expression(self) -> None:
        self.term()
        while self.current.text in ("+", "-"):
            operator = self.take()
            self.term()
            self.postfix.append(operator)

    def term(self) -> None:
        self.unary()
        while self.current.text in ("*", "/", "%"):
            operator = self.take()
            self.unary()
            self.postfix.append(operator)

    def unary(self) -> None:
        negate = False
        start = self.current.column
        while self.current.text in ("+", "-"):
            if self.take().text == "-":
                negate = not negate
        self.primary()
        if negate:
            self.postfix.append(Token("u-", start))

    def primary(self) -> None:
        token = self.current
        if token.text == "(":
            self.take()
            self.expression()
            if self.current.text != ")":
                raise FormulaError(self.current.column, "expected ')'")
            self.take()
        elif token.text.isdecimal() or IDENT.fullmatch(token.text):
            self.postfix.append(self.take())
        else:
            raise FormulaError(token.column, "expected expression")


def binary(operator: Token, a: int, b: int) -> int:
    match operator.text:
        case "+":
            return a + b
        case "-":
            return a - b
        case "*":
            return a * b
        case "/" | "%":
            if not b:
                raise FormulaError(operator.column, "division by zero")
            quotient = abs(a) // abs(b)
            if (a < 0) != (b < 0):
                quotient = -quotient
            return quotient if operator.text == "/" else a - quotient * b
        case _:
            raise AssertionError(operator)


def evaluate(postfix: list[Token], variables: dict[str, int]) -> int:
    stack: list[int] = []
    for token in postfix:
        text = token.text
        if text == "u-":
            stack[-1] = -stack[-1]
        elif text in ("+", "-", "*", "/", "%"):
            right = stack.pop()
            stack[-1] = binary(token, stack[-1], right)
        elif text.isdecimal():
            stack.append(int(text.lstrip("0") or "0"))
        elif text in variables:
            stack.append(variables[text])
        else:
            raise FormulaError(token.column, f"undefined variable '{text}'")
    return stack[0]


def execute(line: str, variables: dict[str, int]) -> None:
    word = re.search(r"[^ \t]+", line)
    if not word or word[0].startswith("#"):
        return
    pos = word.end()
    target: str | None = None
    if word[0] == "SET":
        pos = skip_spaces(line, pos)
        name = IDENT.match(line, pos)
        if name is None:
            raise FormulaError(pos + 1, "expected identifier")
        target = name[0]
        pos = skip_spaces(line, name.end())
        if not line.startswith("=", pos):
            raise FormulaError(pos + 1, "expected '='")
        pos += 1
    elif word[0] != "EVAL":
        raise FormulaError(word.start() + 1, "unknown statement")

    tokens = tokenize(line, pos)
    depth_budget = 4 * line.count("(") + 100
    if depth_budget > sys.getrecursionlimit():
        sys.setrecursionlimit(depth_budget)
    result = evaluate(Parser(tokens).parse(), variables)
    if target is None:
        print(result)
    else:
        variables[target] = result
        print(f"{target} = {result}")


def main() -> None:
    sys.stdin.reconfigure(encoding="utf-8")
    sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    variables: dict[str, int] = {}
    for number, line in enumerate(sys.stdin, 1):
        try:
            execute(line.removesuffix("\n"), variables)
        except FormulaError as error:
            print(f"ERROR line {number} col {error.column}: {error}")


if __name__ == "__main__":
    main()
