# Grammar

`"def"` is written as it stands, `[ a ]` may be missing, `{ a }` comes any number of times, and
`a | b` is one of the two. `NEWLINE` ends a line that says something; `INDENT` and `DEDENT` begin
and end deeper lines. `NAME` is a word that is no keyword. `INT` is digits and `FLOAT` has a point
or an exponent, both with `_` between the digits where that helps the reader. `TEXT` stands between
`"` or `'` on one line, or between three of them on several, with `\n`, `\t`, `\r`, `\0`, `\\`, `\"` and `\'` in it. `FORMAT` is such a
text behind an `f`, in which `{value}` and `{value:spec}` stand for a value, and `{{` for a brace.
`RUST` is lines that are deeper than the one above them, and nobody looks into them.

```ebnf
module    = [ TEXT NEWLINE ] { import } { class | function } ;
import    = "from" "rust" "." NAME { "." NAME } "import" imported { "," imported } NEWLINE ;
imported  = NAME [ "as" NAME ] ;
mark      = "@" NAME NEWLINE ;
class     = { mark } "class" NAME [ "(" NAME ")" ] ":" NEWLINE INDENT [ TEXT NEWLINE ] member { member } DEDENT ;
member    = "pass" NEWLINE | variable NEWLINE | method ;
method    = "def" NAME "(" [ "mutable" ] "self" [ "," parameter { "," parameter } ] ")" head body ;

function  = { mark } "def" NAME "(" [ parameter { "," parameter } [ "," ] ] ")" head body ;
head      = [ "->" type ] [ "raises" NAME { "," NAME } ] ;
parameter = [ "mutable" | "take" ] variable ;
variable  = NAME ":" type [ "=" value ] ;
type      = NAME [ "[" type { "," type } [ "," ] "]" ] [ "|" "None" ] ;

body      = ":" NEWLINE INDENT [ TEXT NEWLINE ] ( statement { statement } | "rust" ":" NEWLINE RUST ) DEDENT ;
block     = ":" NEWLINE INDENT statement { statement } DEDENT ;
statement = line NEWLINE | flow ;
line      = "pass" | "break" | "continue" | "return" [ value ] | "raise" value | "del" value
          | NAME [ ":" type ] "=" value | target "=" value | target update value | value ;
target    = NAME | NAME "." NAME | NAME "[" value "]" ;
update    = "+=" | "-=" | "*=" | "/=" | "//=" | "%=" | "**=" ;
flow      = "if" value block { "elif" value block } [ "else" block ]
          | "while" value block
          | "for" names "in" value block ;
names     = name { "," name } ;
name      = NAME | "(" name "," name { "," name } ")" ;

value     = either [ "if" either "else" value ] | lambda ;
lambda    = "lambda" [ NAME { "," NAME } ] ":" value ;
either    = both { "or" ( both | "raise" [ part ] | "stop" ) } ;
both      = inverse { "and" inverse } ;
inverse   = compared | "not" inverse ;
compared  = sum ( { ( "==" | "!=" | "<" | "<=" | ">" | ">=" | "in" | "not" "in" ) sum } | "is" [ "not" ] "None" ) ;

sum       = term { ( "+" | "-" ) term } ;
term      = factor { ( "*" | "/" | "//" | "%" ) factor } ;
factor    = power | "-" factor ;
power     = part [ "**" factor ] ;

part      = atom { call | "." NAME | place } ;
call      = "(" [ arguments [ "," ] ] ")" | "(" value each ")" ;
arguments = value { "," value } { "," named } | named { "," named } ;
named     = NAME "=" value ;
place     = "[" value "]" | "[" [ value ] ":" [ value ] "]" ;

atom      = INT | FLOAT | TEXT | FORMAT | "True" | "False" | "None" | NAME | "(" value ")" | list | dict ;
list      = "[" [ value { "," value } [ "," ] ] "]" | "[" value each "]" ;
dict      = "{" [ entry { "," entry } [ "," ] ] "}" | "{" entry each "}" ;
entry     = value ":" value ;
each      = "for" names "in" either { "if" either } ;
```

`tests/compiler/grammar.rs` makes programs from these rules and gives them to the parser. Where a
rule has several ways, the first one is the simplest; the test takes it when rules stand too deep in
each other.
