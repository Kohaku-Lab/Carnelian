# Grammar

`"def"` is written as it stands, `[ a ]` may be missing, `{ a }` comes any number of times, and
`a | b` is one of the two. `NEWLINE` ends a line that says something; `INDENT` and `DEDENT` begin
and end deeper lines. `NAME` is a word that is no keyword. `match` and `case` are names except
where they introduce a matching block or one of its arms.

`INT` is decimal digits, or digits in the base given by `0x`, `0o` or `0b`. Only zero may have leading zeros
in decimal. `FLOAT` has a point with digits on at least one side, an exponent (`e` or `E`, optional sign,
digits), or both. Leading zeros are allowed in floats. A single `_` can stand between digits or just after
a base prefix. Base prefixes and string prefixes ignore case. Unlike Python, Carnelian reads a dot followed
by a name as field or method access (`5.is_even()`), unless the name is a complete exponent (`5.e2`).

`TEXT` stands between `"` or `'` on one line, or between three of them on several. A `u` has no effect.
`BYTES` starts with `b` and admits only ASCII source characters. Both accept `\a`, `\b`, `\f`, `\n`,
`\t`, `\r`, `\v`, `\\`, `\"`, `\'`, one to three octal digits after a backslash (up to `\377`), `\x41`
(two hex digits), and a backslash followed by a newline to join lines. Text also accepts `\u1234`,
`\U0001F600` (four or eight hex digits, no surrogates), and Unicode 16.0 character names such as
`\N{SNOWMAN}`. Other escapes are errors. A raw prefix `r`, alone or on either side of `b`, `f` or `t`,
keeps backslashes, including those that escape a quote or a line end.

`FORMAT` is one behind an `f`, in which a value stands between braces and `{{` is a brace. A value may be
followed by `=` to show its spelling, `!s` for text or `!r` for a representation, and `:spec` to say how to format it,
in that order, as in `f"{name= !r:>10}"`. A width or precision in `spec` may be an integer expression
between braces, as in `f"{price:>{width}.{digits}f}"`. These inner braces take no format of their own.
`TEMPLATE` starts with `t` and uses single or triple quotes. It has the same braces as `FORMAT`,
but a value stands alone between them, as in `t"<p>{name}</p>"`.
`RUST` is lines that are deeper than the one above them, and nobody looks into them.
In `part-case`, `NAME parts` can match a class. Use its fields in declaration order, by name, or both
(`case Point(a, y=2):`). `case Point():` tests the class alone.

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
member    = empty NEWLINE | variable NEWLINE | NAME "=" values NEWLINE | class-method ;
trait     = "trait" NAME ":" NEWLINE INDENT [ TEXT NEWLINE ] promise { promise } { method } DEDENT ;
implement = "implement" type ":" NEWLINE INDENT ( empty NEWLINE | class-method { class-method } ) DEDENT
          | "implement" type "for" type ":" NEWLINE INDENT ( empty NEWLINE | method { method } ) DEDENT ;
class-method = method
             | "@staticmethod" NEWLINE function
             | "@classmethod" NEWLINE [ "async" ] "def" NAME [ generics ] "(" "cls" [ "," parameter { "," parameter } ] ")" head body ;
method    = promised body ;
promise   = promised NEWLINE ;
promised  = [ "async" ] "def" NAME [ generics ] "(" [ "mutable" ] "self" [ "," parameters ] ")" head
          | "@property" NEWLINE "def" NAME "(" "self" ")" "->" result ;

function  = { decorator } [ "async" ] "def" NAME [ generics ] "(" [ parameters [ "," ] ] ")" head body ;
decorator = "@" NAME NEWLINE ;
head      = [ "->" result ] [ "raise" [ NAME { "," NAME } ] ] ;
result    = "None" | [ "view" | "own" ] type | NAME "[" "view" type "]" | "yield" [ "own" ] type ;
parameters = parameter { "," parameter } [ "," starred-parameters ] | starred-parameters ;
parameter = [ "mutable" ] NAME ":" [ "view" | "own" ] type [ "=" value ] ;
starred-parameters = "**" NAME ":" type | "*" ( NAME ":" type | "," parameter ) { "," parameter } [ "," "**" NAME ":" type ] ;
variable  = NAME ":" type [ "=" value ] ;
generics  = "[" generic { "," generic } "]" ;
generic   = NAME [ ":" type { "and" type } ] ;
type      = [ "any" ] NAME [ "[" type { "," type } [ "," ] "]" ] { "|" named-type } [ "|" "None" ]
          | callback [ "|" "None" ] | iterator | "(" iterator ")" ;
iterator  = "Iterator" "[" [ "own" ] type "]" [ "raise" [ NAME { "," NAME } ] ] ;
callback-input = [ "mutable" ] type ;
callback  = "(" callback ")"
          | "(" [ callback-input { "," callback-input } ] ")" [ "->" result ] [ "raise" [ NAME { "," NAME } ] ] ;
named-type = [ "any" ] NAME [ "[" type { "," type } [ "," ] "]" ] ;

body      = ":" ( NEWLINE INDENT [ TEXT NEWLINE ] ( statement { statement } | "rust" ":" NEWLINE RUST ) DEDENT
                | line NEWLINE ) ;
block     = ":" ( NEWLINE INDENT statement { statement } DEDENT | line NEWLINE ) ;
statement = line NEWLINE | flow | inner | taker "match" value ":" NEWLINE INDENT found { found } DEDENT ;
inner     = [ "async" ] "def" NAME [ generics ] "(" [ inner-params [ "," ] ] ")" head body ;
inner-params = open { "," open } [ "," inner-star ] | inner-star ;
inner-star = "**" NAME [ ":" type ] | "*" ( NAME [ ":" type ] | "," open ) { "," open } [ "," "**" NAME [ ":" type ] ] ;
open      = [ "mutable" ] NAME [ "=" value ] | parameter ;
taker     = "return" | NAME [ ":" type ] "=" | target "=" ;
found     = "case" cases [ "if" value ] ":" ( outcome | NEWLINE INDENT outcome DEDENT ) ;
outcome   = ( value | "raise" [ value [ "from" value ] ] | "return" [ values ] | "continue" | "break" ) NEWLINE ;
empty     = "pass" | "..." ;
line      = empty | "break" | "continue" | "return" [ values ] | "yield" ( values | "from" value )
          | "raise" [ value [ "from" value ] ]
          | "del" deletions | "assert" value [ "," value ]
          | NAME ":" type [ "=" values ] | targets "=" { targets "=" } values
          | target update value | value ;
values    = value | list-part "," [ list-part { "," list-part } [ "," ] ] ;
target    = NAME | part "." NAME | part place ;
destination = target | "(" targets ")" | "[" targets "]" ;
targets   = destination { "," destination } [ "," ] | starred ;
starred   = destination "," { destination "," } "*" destination { "," destination } [ "," ]
          | "*" destination "," [ destination { "," destination } [ "," ] ] ;
deletions = deletion { "," deletion } ;
deletion  = target | "(" deletions ")" | "[" deletions "]" ;
update    = "+=" | "-=" | "*=" | "/=" | "//=" | "%=" | "**=" | "|=" | "&=" | "^=" | "<<=" | ">>=" ;
flow      = "if" test block { "elif" test block } [ "else" block ]
          | "together" block
          | "while" test block
          | "for" targets "in" value block
          | "try" block ( handler { handler } [ "else" block ] [ "finally" block ] | "finally" block )
          | "with" ( contexts | "(" contexts [ "," ] ")" ) block
          | "match" value ":" NEWLINE INDENT arm { arm } DEDENT ;
handler   = "except" ( NAME | "(" NAME { "," NAME } ")" ) [ "as" NAME ] block ;
contexts  = context { "," context } ;
context   = value | part "as" destination ;
test      = value | NAME ":=" value ;
arm       = "case" cases [ "if" value ] block ;
cases     = case | case "," case { "," piece } ;
piece     = case | "*" NAME ;
case      = part-case { "|" part-case } [ "as" NAME ] ;
part-case = "None" | "True" | "False" | TEXT { TEXT } | bytes | [ "-" ] ( INT | FLOAT ) | NAME | NAME "." NAME [ parts ] | NAME parts
          | "[" [ piece { "," piece } [ "," ] ] "]" | "(" case ")" | "(" case "," [ piece { "," piece } ] ")" ;
parts     = "(" [ case { "," case } { "," NAME "=" case } | NAME "=" case { "," NAME "=" case } ] ")" ;

value     = handled ;
handled   = choice { rescue } ;
rescue    = "or" "raise" [ part ] | "or" "stop" | "fallback" ( choice | "pass" ) ;
choice    = either [ "if" either "else" choice ] | lambda ;
lambda    = "lambda" [ lambda-params [ "," ] ] ":" value ;
lambda-params = untyped { "," untyped } [ "," lambda-star ] | lambda-star ;
lambda-star = "**" NAME | "*" ( NAME | "," untyped ) { "," untyped } [ "," "**" NAME ] ;
untyped   = [ "mutable" ] NAME [ "=" value ] ;
either    = both { "or" both } ;
both      = inverse { "and" inverse } ;
inverse   = compared | "not" inverse ;
compared  = bits { ( "==" | "!=" | "<" | "<=" | ">" | ">=" | "in" | "not" "in" | "is" [ "not" ] ) bits } ;

bits      = differ { "|" differ } ;
differ    = shared { "^" shared } ;
shared    = shifted { "&" shifted } ;
shifted   = sum { ( "<<" | ">>" ) sum } ;
sum       = term { ( "+" | "-" ) term } ;
term      = factor { ( "*" | "/" | "//" | "%" ) factor } ;
factor    = power | ( "+" | "-" | "~" ) factor ;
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
clause    = "for" targets "in" either { rescue } { "if" either { rescue } } ;
```

Assignments, `for` and `with ... as` take the same destinations. A pair of brackets
like `[a, b]` unpacks as `(a, b)` does. In `with`, put the sequence in brackets:
`with (A() as (x, y), B() as p.z):`. One `*` collects the remaining items of a sequence.
In a comprehension a target may only bind names: to write a field or an item, use a `for` loop.
`a = b = make()` evaluates `make()` once and binds the same result to both names, left to right.
`del xs[0], xs[0]` deletes the first item twice, finding each place when it is reached.

`:=` may bind the first value tested by `if`, `elif` or `while`, including the leftmost
operand of a comparison. In `while` the assignment runs at every test, including after `continue`.

`or raise` and `or stop` are two-word keywords. They handle errors, not `None`. Ordinary `or` tests truth.
A `raise` statement stands on its own; `or (raise Error())` is not an expression.

In a function header or a function type, `raise` without a name means `raise Exception`.
A `raise` statement without a value passes on the error being handled.

In `-> yield T raise E`, advancing or closing may raise `E`. In `-> Iterator[T] raise E`, the call
may raise `E`. Write `-> (Iterator[T] raise E)` to return an iterator whose steps can fail.

Writing `-> None` and omitting the return type both mean the function returns nothing. In a function
type, `mutable` before an input type permits changing that argument, as it does before a parameter name.

Parentheses around just one callback type group it unless another `->` follows. Thus `((str) -> bool)` and
`(((str) -> bool))` mean `(str) -> bool`. In `((str) -> bool) | None` the callback can be absent;
`(str) -> bool | None` means its result can be absent. An outer arrow, as in `((str) -> bool) -> None`,
would describe another function taking the callback, not a grouping.

A callback result with an error clause needs parentheses: `def make() -> (() -> str raise IoError):`.
A `raise` after the closing parenthesis belongs to the outer function: `def make() -> (() -> str) raise IoError:`.
In a comma-separated list, group a callback with more than one error, as in
`def use(f: ((str) -> int raise IoError, ParseError), path: str):`. A type alias needs no grouping.

`tests/compiler/grammar/` makes programs from these rules and gives them to the parser. Where a
rule has several ways, the first one is the simplest; the test takes it when rules stand too deep in
each other.
