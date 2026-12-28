# Grammar

`"def"` is written as it stands, `[ a ]` may be missing, `{ a }` comes any number of times, and
`a | b` is one of the two. `NEWLINE` ends a line that says something; `INDENT` and `DEDENT` begin
and end deeper lines. `NAME` is a word that is no keyword. `INT` is digits and `FLOAT` has a point
or an exponent, both with `_` between the digits where that helps the reader. `TEXT` stands between
`"` or `'` on one line, with `\n`, `\t`, `\r`, `\0`, `\\`, `\"` and `\'` in it.

```ebnf
module    = { class | function } ;
class     = "class" NAME ":" NEWLINE INDENT ( "pass" NEWLINE | field { field } ) DEDENT ;
field     = variable NEWLINE ;
function  = "def" NAME "(" [ variable { "," variable } [ "," ] ] ")" [ "->" type ] block ;
variable  = NAME ":" type [ "=" value ] ;
type      = NAME [ "[" type { "," type } [ "," ] "]" ] ;

block     = ":" NEWLINE INDENT statement { statement } DEDENT ;
statement = ( "pass" | "return" [ value ] | NAME [ ":" type ] "=" value | value ) NEWLINE ;

value     = sum | lambda ;
lambda    = "lambda" [ NAME { "," NAME } ] ":" value ;
sum       = term { ( "+" | "-" ) term } ;
term      = factor { "*" factor } ;
factor    = part | "-" factor ;

part      = atom { call | "." NAME | place } ;
call      = "(" [ arguments [ "," ] ] ")" ;
arguments = value { "," value } { "," named } | named { "," named } ;
named     = NAME "=" value ;
place     = "[" value "]" | "[" [ value ] ":" [ value ] "]" ;

atom      = INT | FLOAT | TEXT | "True" | "False" | NAME | "(" value ")" | list ;
list      = "[" [ value { "," value } [ "," ] ] "]"
          | "[" value "for" NAME "in" value { "if" value } "]" ;
```

`tests/compiler/grammar.rs` makes programs from these rules and gives them to the parser. Where a
rule has several ways, the first one is the simplest; the test takes it when rules stand too deep in
each other.
