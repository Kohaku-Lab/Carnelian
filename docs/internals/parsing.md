# Parsing

## By hand

The lexer and the parser are written by hand. A mistake is where most people meet the language, and
its message has to say what is missing and what to write. The function that reads a parameter knows
that it reads a parameter, so it can say "the parameter `a` has no type" and offer `a: int`. A
parser made from a grammar file knows which tokens could have followed, and stops at the first one
that did not.

The price is that the grammar cannot be read from the code. `docs/language/grammar.md` holds it, and
`tests/compiler/grammar/` makes a program for each choice in it, which the parser has to accept.

## Indentation

The lexer turns the space before a line into `Indent` and `Dedent`, so the parser never counts
spaces. It keeps a stack of how deep each block around the line is. Inside brackets a line end means
nothing and no such token is made. A line with only a comment has no depth.

A `def` at the left edge ends every bracket that is still open. It can never stand inside one, and
without this rule a single missing `)` would hide every mistake below it.

## Operators

`Op::binds` says how tightly an operator binds. `Parser::binary` reads a value, then takes operators
for as long as they bind at least as tightly as it was told, and reads the right side of each with
one more than its own number. That makes `a - b - c` mean `(a - b) - c`. A new operator needs an
entry in `Op` and no change in the parser.

## Going on after a mistake

A function that reads something gives `Err(Failed)` after it noted a diagnostic. `Failed` holds
nothing: the reason is already among the diagnostics, and the caller has nothing to add. The error
travels up to the loop over the lines of a block or over the declarations of a file, which calls
`Parser::recover` and goes on with the next line.

`recover` skips the rest of the line and a block that belongs to it. Without the block, each line of
a function whose head is wrong would be reported as a line that stands too deep. Every way through
`recover` passes at least one token or stands before a line that was not read yet, so the parser
ends on any text.

## One form

The writer gives one text for each tree. Reading and writing a file twice has to give the same text,
which is how the tests see a tree without comparing trees.

## The layout

`carnelian format` (`syntax/layout/`) begins with tokens and not with the tree, because the tree knows no comments and not how a number or
a text was written.

- `pieces/` makes a row of each line: its tokens, the comments behind them, the spaces between them, and how well the line can end at each.
  Around a value stand brackets with an empty text; one that has to be split gets them written.
- `splitting/` makes several lines of one that is too long. It does what Black does, step by step, so somebody who knows
  Black finds nothing new; its license is beside the code. `or raise` and `or stop` count as `or`, and `fallback` as `if`.
- `blanks.rs` counts the empty lines, `rust.rs` moves the lines of `rust:` as a block and changes nothing in them.

A comma that the first pass adds can ask the next one for other lines. So there are two passes at once, as in Black, and a file that was
laid out stays as it is.

What came out is parsed again. When its tree or its comments differ, nothing is written, and the command says that this is a
mistake of the compiler.

It is unlike Black in three things:

- A `with` keeps its brackets, which Carnelian needs there.
- A long type behind `->` is split in its own `[...]`. Black puts brackets around it, and `(int)` is a function in Carnelian.
- `a**b` counts as wide as it is written, where Black counts it with spaces.

The grammar test lays out its programs, too, and `tests/compiler/layout.rs` every program of the repository: the Rust has to
stay the same, and a second time must change nothing. `tests/python/test_format.py` compares with Black itself.
