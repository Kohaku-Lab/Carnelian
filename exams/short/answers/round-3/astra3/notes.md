# First-pass notes

I reread each program without compiling or running it. The uncertainties below are about the guide, not observed compiler failures.

- 01 Inventory: I assumed `std.regex.split` accepts the POSIX ASCII class `[[:space:]]` and takes the pattern first.
- 02 Expression evaluator: I assumed `find_iter` yields the same `Match` type as `find`; I counted columns from matched text rather than assuming offsets count characters.
- 03 Sales report: I am unsure how `parse` classifies very large JSON numbers, especially a valid exponent outside the finite float range.
- 04 Ledger: I relied on `isinstance` recognizing both the intermediate category and the concrete error after catching `LedgerError`.
- 05 Route finder: My main concern is the full-path heap tie-break when zero-cost cycles connect several equal-cost prefixes.
- 06 Table layout: I relied on `removesuffix` removing just one final newline and `split` retaining empty rows and trailing empty cells.
- 07 Log pipeline: I assumed a `Pipeline` can itself be stored in its parent’s `list[any Stage]` alongside the concrete stages returned by `parse_stage`.
- 08 File tree: I interpreted missing ancestors as errors on the full target path except during creation, where I report the first bad ancestor.
- 09 Rule engine: I am least sure about returning a captured inner function and storing it alongside mutable action lambdas in a rule.
- 10 SQLite tasks: I assumed `db.execute` works with a plain `db: Database` parameter and that `Rejected` propagating through the transaction rolls it back before the outer handler runs.

Wanted in Carnelian:
- wrote:    type(error).__name__
  said:     The guide shows isinstance but does not describe exception type names.
  used:     Explicit isinstance checks and literal class names in the ledger.
  why:      The diagnostic needs the exact subclass name; duplicating it risks a mismatch.
- wrote:    line.to_ascii_lowercase()
  said:     The guide describes Python string methods but no ASCII-only case conversion.
  used:     Lowercase each character only if it lies between A and Z.
  why:      The log pipeline must preserve every non-ASCII letter.
- wrote:    db.scalar[int](t"SELECT EXISTS(SELECT 1 FROM tasks WHERE code = {code})")
  said:     The SQLite section shows typed rows but no scalar query helper.
  used:     Select rows by primary key and check the result length.
  why:      A task existence check needs one bit, not a complete task object.
