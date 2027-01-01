# Grammar

`"def"` is written as it stands, `[ a ]` may be missing, `{ a }` comes any number of times, and
`a | b` is one of the two. `NEWLINE` ends a line that says something; `INDENT` and `DEDENT` begin
and end deeper lines. `NAME` is a word that is no keyword. `match` and `case` are names except
where they introduce a matching block or one of its arms. `INT` is digits, also behind `0x`, `0o` or
`0b`, and `FLOAT` has a point or an exponent, all with `_` between the digits where that helps the
reader. `TEXT` stands between `"` or `'` on one line, or between three of them on several, with `\n`,
`\t`, `\r`, `\0`, `\\`, `\"`, `\'`, `\x41` and `\u1234` in it. Behind an `r`, a `TEXT` has
none of these, and a backslash stands for itself. `BYTES` is such a text behind a `b`.
`FORMAT` is one behind an `f`, in which a value stands between braces and `{{` is a brace. A value may be
followed by `=` to show its spelling, `!r` to show its representation, and `:spec` to say how to format it,
in that order, as in `f"{name= !r:>10}"`. A width or precision in `spec` may be an integer expression
between braces, as in `f"{price:>{width}.{digits}f}"`. These inner braces take no format of their own.
`TEMPLATE` starts with `t` and uses single or triple quotes. It has the same braces as `FORMAT`,
but a value stands alone between them, as in `t"<p>{name}</p>"`.
`RUST` is lines that are deeper than the one above them, and nobody looks into them.

```ebnf
module    = [ TEXT NEWLINE ] { import } { export } { class | enum | function | constant | alias | trait | implement } ;
import    = "from" ( "rust" "." | "std" "." | "." { "." } ) NAME { "." NAME } "import" ( names-taken | "(" names-taken [ "," ] ")" ) NEWLINE ;
names-taken = imported { "," imported } ;
imported  = NAME [ "as" NAME ] ;
export    = "export" NAME { "," NAME } "to" "python" [ "(" "release_gil" "=" ( "True" | "False" ) ")" ] NEWLINE ;
derive    = "@derive" "(" NAME { "," NAME } ")" NEWLINE ;
constant  = ( variable-of-all | NAME "," NAME { "," NAME } "=" values ) NEWLINE ;
variable-of-all = NAME [ ":" type ] "=" values ;
alias     = "type" NAME "=" [ "distinct" ] type NEWLINE ;
enum      = [ derive ] "enum" NAME ":" NEWLINE INDENT [ TEXT NEWLINE ] enum-member { enum-member } DEDENT ;
enum-member = variant | NAME "=" values NEWLINE | class-method ;
variant   = NAME [ "(" variable { "," variable } [ "," ] ")" ] NEWLINE ;
class     = [ derive ] ( "class" | "struct" ) NAME [ generics ] [ "(" type { "," type } ")" ] ":" NEWLINE INDENT [ TEXT NEWLINE ] member { member } DEDENT ;
member    = "pass" NEWLINE | variable NEWLINE | NAME "=" values NEWLINE | class-method ;
trait     = "trait" NAME ":" NEWLINE INDENT [ TEXT NEWLINE ] promise { promise } { method } DEDENT ;
implement = "implement" type ":" NEWLINE INDENT ( "pass" NEWLINE | class-method { class-method } ) DEDENT
          | "implement" type "for" type ":" NEWLINE INDENT ( "pass" NEWLINE | method { method } ) DEDENT ;
class-method = method
             | "@staticmethod" NEWLINE function
             | "@classmethod" NEWLINE [ "async" ] "def" NAME [ generics ] "(" "cls" [ "," parameter { "," parameter } ] ")" head body ;
method    = promised body ;
promise   = promised NEWLINE ;
promised  = [ "async" ] "def" NAME [ generics ] "(" [ "mutable" ] "self" [ "," parameters ] ")" head ;

function  = { decorator } [ "async" ] "def" NAME [ generics ] "(" [ parameters [ "," ] ] ")" head body ;
decorator = "@" NAME NEWLINE ;
head      = [ "->" result ] [ "raise" NAME { "," NAME } ] ;
result    = [ "view" | "own" ] type | NAME "[" "view" type "]" | "yield" [ "own" ] type ;
parameters = parameter { "," parameter } [ "," starred-parameters ] | starred-parameters ;
parameter = [ "mutable" ] NAME ":" [ "view" | "own" ] type [ "=" value ] ;
starred-parameters = "**" NAME ":" type | "*" ( NAME ":" type | "," parameter ) { "," parameter } [ "," "**" NAME ":" type ] ;
variable  = NAME ":" type [ "=" value ] ;
generics  = "[" generic { "," generic } "]" ;
generic   = NAME [ ":" type { "and" type } ] ;
type      = [ "any" ] NAME [ "[" type { "," type } [ "," ] "]" ] { "|" named-type } [ "|" "None" ]
          | callback | "(" callback ")" | iterator | "(" iterator ")" ;
iterator  = "Iterator" "[" [ "own" ] type "]" [ "raise" NAME { "," NAME } ] ;
callback  = "(" [ type { "," type } ] ")" [ "->" result ] [ "raise" NAME { "," NAME } ] ;
named-type = [ "any" ] NAME [ "[" type { "," type } [ "," ] "]" ] ;

body      = ":" ( NEWLINE INDENT [ TEXT NEWLINE ] ( statement { statement } | "rust" ":" NEWLINE RUST ) DEDENT
                | line NEWLINE ) ;
block     = ":" ( NEWLINE INDENT statement { statement } DEDENT | line NEWLINE ) ;
statement = line NEWLINE | flow | inner | taker "match" value ":" NEWLINE INDENT found { found } DEDENT ;
inner     = [ "async" ] "def" NAME [ generics ] "(" [ inner-params [ "," ] ] ")" head body ;
inner-params = open { "," open } [ "," inner-star ] | inner-star ;
inner-star = "**" NAME [ ":" type ] | "*" ( NAME [ ":" type ] | "," open ) { "," open } [ "," "**" NAME [ ":" type ] ] ;
open      = NAME [ "=" value ] | parameter ;
taker     = "return" | NAME [ ":" type ] "=" | target "=" ;
found     = "case" cases [ "if" value ] ":" value NEWLINE ;
line      = "pass" | "..." | "break" | "continue" | "return" [ values ] | "yield" ( values | "from" value )
          | "raise" [ value [ "from" value ] ]
          | "del" value | "assert" value [ "," value ]
          | NAME ":" type | NAME [ ":" type ] "=" values | target "=" values | targets "=" values
          | ( starred | "(" starred ")" ) "=" values
          | target update value | value ;
values    = value | list-part "," [ list-part { "," list-part } [ "," ] ] ;
target    = NAME | NAME "." NAME | NAME "[" value "]" | NAME "[" [ value ] ":" [ value ] [ ":" [ value ] ] "]" ;
targets   = several "," several { "," several } ;
starred   = NAME "," { NAME "," } "*" NAME { "," NAME } [ "," ] | "*" NAME "," [ NAME { "," NAME } [ "," ] ] ;
several   = target | "(" target "," target { "," target } ")" ;
update    = "+=" | "-=" | "*=" | "/=" | "//=" | "%=" | "**=" | "|=" | "&=" | "^=" | "<<=" | ">>=" ;
flow      = "if" test block { "elif" test block } [ "else" block ]
          | "together" block
          | "while" test block
          | "for" names "in" value block
          | "try" block ( handler { handler } [ "else" block ] [ "finally" block ] | "finally" block )
          | "with" context { "," context } block
          | "match" value ":" NEWLINE INDENT arm { arm } DEDENT ;
handler   = "except" ( NAME | "(" NAME { "," NAME } ")" ) [ "as" NAME ] block ;
context   = value | part "as" NAME ;
test      = value | NAME ":=" value ;
arm       = "case" cases [ "if" value ] block ;
cases     = case | case "," case { "," piece } ;
piece     = case | "*" NAME ;
case      = part-case { "|" part-case } [ "as" NAME ] ;
part-case = "None" | "True" | "False" | TEXT { TEXT } | bytes | [ "-" ] ( INT | FLOAT ) | NAME | NAME "." NAME [ parts ] | NAME parts
          | "[" [ piece { "," piece } [ "," ] ] "]" | "(" case ")" | "(" case "," [ piece { "," piece } ] ")" ;
parts     = "(" [ case { "," case } { "," NAME "=" case } | NAME "=" case { "," NAME "=" case } ] ")" ;
names     = name { "," name } ;
name      = NAME | "(" name "," name { "," name } [ "," ] ")" ;

value     = handled ;
handled   = choice { rescue } ;
rescue    = "or" "raise" [ part ] | "or" "stop" ;
choice    = either [ "if" either "else" choice ] | lambda ;
lambda    = "lambda" [ lambda-params [ "," ] ] ":" value ;
lambda-params = untyped { "," untyped } [ "," lambda-star ] | lambda-star ;
lambda-star = "**" NAME | "*" ( NAME | "," untyped ) { "," untyped } [ "," "**" NAME ] ;
untyped   = NAME [ "=" value ] ;
either    = both { "or" both } ;
both      = inverse { "and" inverse } ;
inverse   = compared | "not" inverse ;
compared  = bits ( { ( "==" | "!=" | "<" | "<=" | ">" | ">=" | "in" | "not" "in" ) bits } | "is" [ "not" ] "None" ) ;

bits      = differ { "|" differ } ;
differ    = shared { "^" shared } ;
shared    = shifted { "&" shifted } ;
shifted   = sum { ( "<<" | ">>" ) sum } ;
sum       = term { ( "+" | "-" ) term } ;
term      = factor { ( "*" | "/" | "//" | "%" ) factor } ;
factor    = power | "-" factor ;
power     = [ "await" ] part [ "**" factor ] ;

part      = atom { call | "." NAME | place } ;
call      = "(" [ arguments [ "," ] ] ")" | "(" value each ")" ;
arguments = positional { "," positional } { "," named } | named { "," named } ;
positional = [ "*" ] value ;
named     = NAME "=" value | "**" value ;
place     = "[" values "]" | "[" [ value ] ":" [ value ] [ ":" [ value ] ] "]" ;

atom      = INT | FLOAT | text | TEMPLATE | bytes | "True" | "False" | "None" | NAME | "(" value ")"
          | tuple | list | dict | set | "(" value each ")" | "(" NAME ":=" value ")" ;
text      = ( TEXT | FORMAT ) { TEXT | FORMAT } ;
bytes     = BYTES { BYTES } ;
tuple     = "(" list-part "," [ list-part { "," list-part } [ "," ] ] ")" ;
list      = "[" [ list-part { "," list-part } [ "," ] ] "]" | "[" value [ "together" ] each "]" ;
list-part = [ "*" ] value ;
dict      = "{" [ dict-part { "," dict-part } [ "," ] ] "}" | "{" entry each "}" ;
dict-part = "**" value | entry ;
set       = "{" list-part { "," list-part } [ "," ] "}" | "{" value each "}" ;
entry     = value ":" value ;
each      = clause { clause } ;
clause    = "for" names "in" either { rescue } { "if" either { rescue } } ;
```

`:=` may bind the first value tested by `if`, `elif` or `while`, including the leftmost
operand of a comparison. In `while` the assignment runs at every test, including after `continue`.

In `-> yield T raise E`, advancing or closing may raise `E`. In `-> Iterator[T] raise E`, the call
may raise `E`. Write `-> (Iterator[T] raise E)` to return an iterator whose steps can fail.

A callback result with an error clause needs parentheses: `def make() -> (() -> str raise IoError):`.
In a comma-separated list, group a callback with more than one error, as in
`def use(f: ((str) -> int raise IoError, ParseError), path: str):`. A type alias needs no grouping.

`tests/compiler/grammar/` makes programs from these rules and gives them to the parser. Where a
rule has several ways, the first one is the simplest; the test takes it when rules stand too deep in
each other.
