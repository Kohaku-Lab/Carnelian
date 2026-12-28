# Parsing

## By hand

The lexer and the parser are written by hand. A mistake is where most people meet the language, and
its message has to say what is missing and what to write. The function that reads a parameter knows
that it reads a parameter, so it can say "the parameter `a` has no type" and offer `a: int`. A
parser made from a grammar file knows which tokens could have followed, and stops at the first one
that did not.

The price is that the grammar cannot be read from the code. `docs/language/grammar.md` holds it, and
`tests/compiler/grammar.rs` makes programs from it that the parser has to accept.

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
