# Calculator

Works out formulas with `+ - * / ^`, brackets and names, and says what is wrong with the others.

- `sum`, `product`, `power` and `value` call each other, one for each level of what binds more tightly.
- Every method that reads on says `mutable self`; `next_is` only looks.
- `clone(names)` gives the reader names of its own. It is changed while it reads, and what belongs to the
  caller must not change with it.
