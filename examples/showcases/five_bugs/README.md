# Five bugs caught before the program runs

In each folder, read `buggy.crn` first. Predict what the compiler will say, then
check it and compare with `fixed.crn`. For instance:

```sh
cd 01_missing_variant
carnelian check buggy.crn
carnelian run fixed.crn
```

| Example | Compiler message | Repair |
|---|---|---|
| [A missing receipt](01_missing_variant/) | there is no case for `Payment.Refunded` | Give refunds a message too. |
| [Lost round history](02_accidental_mutation/) | `scores` belongs to the caller, who would see the change | Use `sorted` to rank a copy. |
| [An invalid setting](03_ignored_failure/) | this may raise `JsonError`, and nothing says what happens then | Pass the failure on with `or raise`. |
| [One guest, two booths](04_aliasing_trap/) | `back` and `front` may share a value of type `list[str]` | Use `back = clone(front)` to make a separate row. |
| [A walk-in](05_unchecked_none/) | this may be None, which has no `upper` | Give the guest a badge even if `find` returns `None`. |
