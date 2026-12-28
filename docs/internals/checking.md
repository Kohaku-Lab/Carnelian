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

## Shared lists

A list that has two names is one list in Python and two in Rust, where a value belongs to one name.
As long as nobody changes it, no program can tell. `sort` is what changes a list, so it asks who else
has it (`check/sharing.rs`). Each name knows its `Owner`:

- `Own`: the list was made here. A written list, a comprehension and a slice are new lists.
- `Caller`: it came in as a parameter.
- `Shared`: something else has it. That happens to both names in `b = a`, to a list that is put into
  an object or another list, and to a part of an object.

A call decides by the types alone: when the type of a parameter can hold the type of the result, the
result may be a part of what was given. The body of the function is not looked at, so changing it
never breaks a caller. This refuses some programs that would be fine, and their repair is one line.

A key that looks at the list it sorts is refused. Python shows it an empty list.
