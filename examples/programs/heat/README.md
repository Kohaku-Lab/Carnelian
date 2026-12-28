# Heat

A plate with a hot upper edge. In each step a cell comes closer to its four neighbours, until almost
nothing changes any more.

- `spread` reads `heat` and writes into `clone(heat)`. The caller keeps the plate it had.
- `row = after[y]` is a second name for that row, as in Python: `row[x] += ...` changes `after`.
- `after` becomes `now` at the end of the loop. Nothing is copied there by hand.
