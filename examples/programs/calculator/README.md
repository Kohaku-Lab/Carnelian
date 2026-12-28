# Calculator

Works out formulas with `+ - * / ^`, brackets and names, and says what is wrong with the others.

- `sum`, `product`, `power` and `value` call each other, one for each level of what binds more tightly.
- Every method that reads on says `mutable self`; `next_is` only looks.
- A `Token` knows its place in the formula, so a message can say where something is wrong.
