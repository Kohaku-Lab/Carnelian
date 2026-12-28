# Checking

The check goes through a module three times: the names of the classes, then the heads of classes and
functions, then the bodies. So a field can have a type that stands below it, and a function can call
one that does.

## One mistake is said once

A value that is wrong gets the type `Broken`, which fits everywhere. `zebra * 2 + 1` with an unknown
`zebra` is one message and not three. A program with a `Broken` in it is never lowered: `compile`
stops when there is any diagnostic.

## Repairs

A diagnostic carries what to write, in a form that can be copied. The first repair is the one to
take in most cases. For a name that is not there it is the nearest one: at most a third of its
letters differ, where a changed, added or missing letter counts as one, and so do two that changed
places.

## The lowest int

`-9223372036854775808` fits into `int`, and `9223372036854775808` does not. The check therefore
reads a `-` before digits as part of the number.

## What is wanted

`Checker::expected` reads a value that has to be of a certain type. It hands that type down, because
an empty list has none of its own, and it turns an `int` into a `float` where one is wanted.

## Names and variables

The check turns names into variables (`program::Variable`), and nothing after it looks at a name again.
`Checker::names` says what each name means at the moment: a variable or a field of one.

`b = a` makes no variable. It lets `b` mean what `a` means, which is what Python does, and gives no Rust.
A number is copied instead, since its name may get another value soon. When a name gets a new value,
its variable is used again if nothing else means it; otherwise the name gets a new one, and the other
name keeps the old.

## Values in two places

A list that is put into an object is one list in Python and two in Rust, where a value belongs to one
place. As long as nobody changes it, no program can tell. So a change asks who else has the value
(`check/sharing/`). Each variable has an `Owner`, which says it for the value itself and for what is
inside of it. A change of the value needs the first to be `Own`, and a change of a part needs both.

- A written list, a comprehension and a slice are new lists. What is in them may be elsewhere too:
  `[one for one in rows]` is a new list of the same rows.
- A parameter belongs to the caller, and an item to the list it comes from.
- What is kept in a list or an object is held there from then on.

A call decides by the types alone: when what it was given can hold something of the type that it gives,
that may be a part of it. The body of the function is not looked at, so changing it never breaks a
caller. This refuses some programs that would be fine, and their repair is one line.

A key that looks at the list it sorts is refused. Python shows it an empty list.

## The order of arguments

`f(b=one(), a=two())` calls `one` first. Where the order of the arguments is not that of the parameters
and more than one of them calls something, `ExprKind::Hold` gives each a variable before the call.

## Handling errors

`or raise` stands behind a value and is for every call in it. The check keeps a stack of them
(`Checker::rescues`), and a call that may fail takes the innermost. When there is none, that is the
mistake. After the value was read the check knows whether a call has used it. If none has, the value is
tested for being true instead, and a bare `or raise` has nothing to pass on.

The error behind `or raise` is made only when something fails, in a closure of Rust. So nothing in it
may fail itself or call a function; that belongs on a line before.

## Values that are worked out once

`a or b` needs `a` twice: to look at it and to give it. `Checker::held` gives such a value a variable
of its own (`ExprKind::Hold`), unless it has one. Everything after the check sees only simple forms:
`or` is a choice, and `a < b < c` is two comparisons with `&&` between them.
