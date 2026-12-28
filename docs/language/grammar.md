# Grammar

`"def"` is written as it stands, `[ a ]` may be missing, `{ a }` comes any number of times, and
`a | b` is one of the two. `NEWLINE` ends a line that says something; `INDENT` and `DEDENT` begin
and end deeper lines. `NAME` is a word that is no keyword, and `INT` is digits, with `_` between
them where that helps the reader.

```ebnf
module    = { function } ;
function  = "def" NAME "(" [ param { "," param } [ "," ] ] ")" [ "->" type ] block ;
param     = NAME ":" type ;
type      = NAME ;

block     = ":" NEWLINE INDENT statement { statement } DEDENT ;
statement = ( "pass" | "return" [ value ] | value ) NEWLINE ;

value     = term { ( "+" | "-" ) term } ;
term      = factor { "*" factor } ;
factor    = called | "-" factor ;
called    = atom { "(" [ value { "," value } [ "," ] ] ")" } ;
atom      = INT | NAME | "(" value ")" ;
```

`tests/compiler/grammar.rs` makes programs from these rules and gives them to the parser. Where a
rule has several ways, the first one is the simplest; the test takes it when rules stand too deep in
each other.
