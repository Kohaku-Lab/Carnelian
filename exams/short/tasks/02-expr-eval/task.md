# Formula Expression Evaluator

Implement a tokenizer, recursive-descent parser, and evaluator for integer formulas read from `stdin`, reporting syntax and evaluation errors with exact line and column positions.

## Input Format

- Input is UTF-8 text separated by `\n`.
- Physical line numbers `<L>` and column numbers `<C>` are both 1-based, measured in characters on the original input line (without trailing `\n`).
- Lines that are empty or contain only ASCII spaces/tabs, and lines whose first non-whitespace character is `#`, are ignored.
- Each non-ignored line is one statement:
  - `SET <ident> = <expr>`
  - `EVAL <expr>`

## Lexical Rules

- Horizontal whitespace (`' '` and `'\t'`) separates tokens and is otherwise ignored.
- Identifiers match `[A-Za-z_][A-Za-z0-9_]*`.
- Integer literals match `[0-9]+` (unsigned digits; negative numbers are parsed via unary `-`).
- Operators and punctuation: `+`, `-`, `*`, `/`, `%`, `(`, `)`, `=`.
- Statement keywords `SET` and `EVAL` are matched case-sensitively as the first token on the line.

## Statement Rules

1. Inspect the first whitespace-delimited word on the line:
   - If it is not `SET` or `EVAL`, report:
     `ERROR line <L> col <C>: unknown statement`
     where `<C>` is the 1-based column of the first non-whitespace character on the line.
2. For `SET`:
   - Expect an identifier token next; if absent or not a valid identifier token, report:
     `ERROR line <L> col <C>: expected identifier`
   - Expect `=` next; if absent or another character/token appears, report:
     `ERROR line <L> col <C>: expected '='`
   - Parse and evaluate `<expr>` from the remainder of the line.
   - If successful, bind `<ident>` to the result (creating or overwriting it) and print:
     `<ident> = <value>`
   - If an error occurs, do not modify `<ident>`.
3. For `EVAL`:
   - Parse and evaluate `<expr>` from the remainder of the line.
   - If successful, print:
     `<value>`

When an expected token is missing at the end of a line, `<C>` is `len(line) + 1`.

## Expression Grammar and Semantics

Expressions are processed in three distinct phases: **tokenize**, **parse**, then **evaluate**. Errors from an earlier phase take precedence over later phases.

```
expr    := term (('+' | '-') term)*
term    := unary (('*' | '/' | '%') unary)*
unary   := ('+' | '-') unary | primary
primary := INT | IDENT | '(' expr ')'
```

- Binary operators `+`, `-`, `*`, `/`, `%` are left-associative.
- All arithmetic uses signed 64-bit integers. Inputs guarantee no overflow.
- Division `/` truncates toward zero (for example, `-7 / 2 = -3` and `7 / -2 = -3`).
- Modulo `%` is defined as `a - (a / b) * b` using truncating division (for example, `-7 % 2 = -1` and `7 % -2 = 1`).
- Sub-expressions are evaluated left to right.

## Error Messages

Report the first error encountered on a line, then continue with the next line:

- Phase 1 (Lexing):
  - Any unrecognized character `<ch>` (including `=` inside `<expr>`):
    `ERROR line <L> col <C>: unexpected character '<ch>'`
- Phase 2 (Parsing):
  - Missing or unexpected token where a `primary` expression is required:
    `ERROR line <L> col <C>: expected expression`
  - Missing closing parenthesis `)`:
    `ERROR line <L> col <C>: expected ')'`
  - Extra token remaining after parsing `expr`:
    `ERROR line <L> col <C>: unexpected token '<text>'`
- Phase 3 (Evaluation):
  - Reference to an unbound variable `<name>` (column is the identifier's start):
    `ERROR line <L> col <C>: undefined variable '<name>'`
  - Right-hand side of `/` or `%` evaluates to `0` (column is the `/` or `%` operator):
    `ERROR line <L> col <C>: division by zero`
