# Checking

The check reads a module twice: first the heads of all functions, then their bodies. A function can
call one that stands below it.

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
