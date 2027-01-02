# Checking

The check goes through a module several times: the names of the types, the enums and the values of the whole
file, then the heads of classes and functions, then the bodies. So a field can have a type that stands below it, and a function can call
one that does.

## One mistake is said once

A value that is wrong gets the type `Broken`, which fits everywhere. `zebra * 2 + 1` with an unknown
`zebra` is one message and not three. A program with a `Broken` in it never becomes Rust: `compile`
stops when there is any diagnostic.

## Repairs

A diagnostic carries what to write, in a form that can be copied. The first repair is the one to
take in most cases. For a name that is not there it is the nearest one: at most a third of its
letters differ, where a changed, added or missing letter counts as one, and so do two that changed
places.

Some repairs carry an `Edit` besides: the places in the file and what is written there, all of it at once. One
whose `keeps` is set leaves the program with the meaning that its lines have in Python, such as `mutable` or `or raise` with the
errors in the first line. The others work, too, and mean something else, such as
`or stop`, so somebody has to choose them. A repair with a `...` in it, or one in another file, has no edit.

## The lowest int

`-9223372036854775808` fits into `int`, and `9223372036854775808` does not. The check therefore
reads a `-` before digits as part of the number.

## What is wanted

`Checker::expected` reads a value that has to be of a certain type. It hands that type down, because
an empty list has none of its own, and it turns an `int` into a `float` where one is wanted.

## Names and variables

The check turns names into variables (`program::Variable`), and nothing after it asks what a name means.
`Checker::names` says what each name means at the moment: a variable, or a place in one, as a name in a `case` does.

`b = a` gives `b` a variable of its own. That both are one object afterwards, as in Python, is said by the
[steps](steps.md).

A parameter or the item of a loop needs a second variable when its name gets another value in the function. That may show
only later. The place where the name stands is then noted in `Checker::apart`, and the function is checked again from its
start.

## Ways that meet

`check/flow/` keeps what is known at a line (`State`). Behind an `if` that is what may be so on either way.
The body of a loop is read until its end says nothing new about its start; mistakes count only the last
time.

## The words `mutable`, `view` and `own`

The check only reads them. Whether they hold depends on what the lines do, and that is found out on the steps of the function,
behind the check ([homes](homes.md#whether-the-words-hold)). Both say their mistakes together, in the order of the file.

## Keys of a sort

A key that looks at the list it sorts is refused. Python shows it an empty list.

## The order of arguments

`f(b=one(), a=two())` calls `one` first. Where the order of the arguments is not that of the parameters
and more than one of them calls something, `ExprKind::Hold` gives each a variable before the call.

## Handling errors

`or raise` stands behind a value and is for every call in it. The check keeps a stack of them
(`Checker::rescues`), and a call that may fail takes the innermost. When there is none, that is the
mistake. A handler requires a possible failure and leaves an optional result intact. Only an
explicit test such as `if found is None:` distinguishes absence from a present value.

The error behind `or raise` is made only when something fails, in a closure of Rust. So nothing in it
may fail itself or call a function; that belongs on a line before.

## Try

A call that may fail has an exit (`program::Exit`): the caller, or the `try` with a number. `Checker::raising` finds it
from the inside to the outside, by the errors that each `try` around catches. Errors of one call go to one place;
where some of them have an `except` and others do not, the message says which are missing.

An `except` begins with what may be so at every place where the `try` could fail (`Catching::came`). So a name that
got its value in the `try` has none there, unless it had one before. `finally` begins with all ways that lead out. What
comes out of it is known only when no way led past it.

`else` stands behind the lines of the `try`, and its errors go past the `except`s: the `try` is closed before it is
read (`Catching::is_open`).

## Simpler trees

Three things are gone before a body is read. `check/declarations/shaped/` rewrites the tree:

- **`with`** becomes a `try` with a `finally` (`held.rs`). What it holds is the variable `with.held`; no name of a user
  has a point in it. `return self` at the end of an `__enter__` is taken out, because the lines around know
  the object, and Rust would have to give back a reference.
- **`implement`** puts its methods into the class (`joined.rs`).
- **A class above** puts its fields and methods into each class below it (`inherit.rs`). The methods are checked again
  there, with the class below as `self`, because `self.cost()` in them may mean another method now. `super().cost()`
  calls a copy of the one above, which is called `_ticket_cost`. The lines of `super().__init__(...)` stand where it is
  called (`above.rs`). A mistake in such lines is said once.
- **A class below** stands wherever the one above is named. `as_any` marks that place (`open/kinds.rs`), and
  `isinstance` narrows a place by `Facts.kind`. What a file asks of every object of a class, to show it for instance, is
  in `Program.asks` with its line (`special/abilities/asks.rs`).

## Classes below in other files

A file does not know which classes of others are below its own. `cargo/running/together/families` puts together what all
files say, before the first of them becomes Rust: which classes have an object of another one in their place (`Program.parents`), which keep
names for their parts, which stay on one thread, and which fields cannot do what some line asks.

A method below may keep, move or give more than the one above says. Then `together/settling.rs` runs `homes::check` for
all files again, with what the methods below do added to those above, until nothing changes. A project without such a
method does not come there.

## `__init__`

A field in it is a variable, `self.row`. So the rules for a name that has no value yet are those for a field, too. At the
end the variables become an object (`ExprKind::Fields`). Where each line only gives a field its value, the Rust is
`Self { row, letter }`.

## Open types

A generic function is read once. `Type::Param` has what is behind the name (`TypeParam::can`, `traits`), and no line can
do more with it. So a call never finds a mistake inside of the function, and the Rust is generic too.

A call finds what `T` is from its arguments, from the left to the right (`check/declarations/open/choosing.rs`). What says
nothing by itself comes last: a `lambda`, `None`, an empty list. Then the head has real types, and everything after
that works as for any other call. An argument for a parameter that is `T` alone is marked
(`ExprKind::Open`), since Rust takes `&T` there, and also for an `int`.

`Type::Any` is a trait, or a class with those below it. A value becomes one by `ExprKind::AsAny`.

## Functions that are values

A `lambda` and a function in another one are the same thing, `ExprKind::Closure`. Its lines are checked as a function
of their own (`check/values/functions/new.rs`): a `return`, a loop or a `try` around it does not count in there. A name
of the function around it may get another value. The checker records which bindings a closure can keep.
`homes/captures` follows the paths from its creation to uses and writes, stopping at a fresh binding of the
same name. Direct calls can take the current value as an extra input ([steps](steps.md#easy-to-get-wrong)).
If an inner closure escapes from its maker, the search continues outward at calls of that maker or transfers
of it. `Summary.retained` starts from the types of possible destinations: results, writable inputs, and
file variables. An iterator can keep its inputs until it runs. Where a callback could fit, only a proof
that the callee uses it synchronously permits a loan. A method's summary includes the implementations
that can replace it. For Rust signatures the callback bound is `'static`; for a function value, the result
and writable input types must rule out retention.

## Cases

`check/cases/coverage.rs` answers one question: is there a value that these cases leave out? A case is a row, and
a list of rows is a matrix. The first column is split by the ways in which its value can be made (`True` and
`False`, the kinds of an enum, the lengths of a list), and each way asks again with the columns that it adds. An
answer is an example, which the message shows. The same question with the case at hand in front says whether anything
still comes to it. A column that no case looks at is not split, and that ends at a type that holds itself.

The names of a case are places in the value, so a change through one is a change of the value.

A mistake in one case would make others wrong too. Then nothing is said about what is left out.

## Values of the whole file

`check/declarations/named/consts/` folds expressions such as `60 * 60` into `3600`. A call such as
`LIMIT = read_limit()` runs on first use through a Rust `LazyLock`. A stop in the call stops the program
at that use. The checker rejects cycles, including those through functions.

## Numbers with less room

`Type::Sized` is a type of places, not of values. `Checker::value_as` makes each value that is read wider at once
(`ExprKind::Widened`), and nothing after it has to know such a type but a store. A store takes only what `u8(...)`
made (`ExprKind::Narrowed`), or digits that fit.

## Other files

A file is checked alone, with what the others offer (`check/near/exports.rs`): heads, types, constants and
class blueprints (`check/near/blueprint/`). What each function keeps, gives back and changes comes beside that, from
`homes`. All names in it get the
path that leads there from here (`moved`), and that is also how Rust names them: `super::shop::Item`. So a class has
one name in a file, whichever way it came. A subclass in another file flattens the blueprint of each ancestor above it
as if it stood in the same file.

`lib.rs` looks into a file when another one needs it, and keeps what it found. Files that need each other in a circle
are refused, because each would have to be known first.

## Values that are worked out once

`a or b` needs `a` twice: to look at it and to give it. `Checker::once` gives such a value a variable
of its own (`ExprKind::Hold`), unless it has one. Everything after the check sees only simple forms:
`or` is a choice, and `a < b < c` is two comparisons with `&&` between them.
