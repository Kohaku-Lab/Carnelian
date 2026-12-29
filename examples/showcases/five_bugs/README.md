# 5 Python Bugs Caught Before Runtime

Spot the bug in each Carnelian snippet, then press **Enter** to reveal what would
happen in Python. See the live compiler diagnostic, a small diff, and the output
of the repaired program. Press **Enter** again to advance.

| Scene | Python surprise | Repair |
| --- | --- | --- |
| [The disappearing receipt](01_missing_variant/) | Refunds fall through to `None` | Match `Payment.Refunded` |
| [The leaderboard rewrites history](02_accidental_mutation/) | Sorting changes the original scores | Rank with `sorted` |
| [The 3 AM deploy](03_ignored_failure/) | Ignoring `JsonError` leaves a checked failure unhandled | Pass `parse(setting)` with `or raise` |
| [One guest, two booths](04_aliasing_trap/) | One booking appears in both rows | Append `clone(row)` |
| [The walk-in who broke check-in](05_unchecked_none/) | `std.seq.find` can return `None`, so `.upper()` is unsafe | Handle `None` before formatting |

Follow the [repository setup](../../../README.md#try-it) for Python 3.10+, Rust
and Carnelian. The runner uses only the Python standard library. From the repo root run

```sh
python3 examples/showcases/five_bugs/showreel.py
python3 examples/showcases/five_bugs/showreel.py --no-color
python3 examples/showcases/five_bugs/showreel.py --verify
```

Non-interactive or redirected runs skip prompts; redirected output omits color.
Verification checks each refusal (exit 1, diagnostic and hint), then formats,
checks and runs each fix (exit 0, exact stdout).

## Standard-library gaps

These scenes use `std.json` and `std.seq`. A pure Carnelian version of this
showreel would also need a process API for subprocess capture and exit codes, a
terminal API for TTY detection, `NO_COLOR`, ANSI styling and prompts, a diff API
for unified patches, and a path API for joining and resolving files. A small
`std.testing` module with assertions and captured output would make verification
pleasant. `std.cli` could cover argument parsing, while `std.env` already covers
arguments and environment variables. The main missing pieces are process,
terminal, diff, path and testing support.

## Sample from the refund scene

```text
buggy.crn:11:11: type: there is no case for `Payment.Refunded`
   |
11 |     match payment:
   |           ^^^^^^^
   = say what happens then:                case Payment.Refunded:
   = say what happens in every other case: case _:

  Δ  buggy.crn → fixed.crn
@@ -15,2 +15,4 @@
             return "Try another card."
+        case Payment.Refunded:
+            return "Refund on its way."
 

  ✓  carnelian format --check fixed.crn
  ✓  carnelian check fixed.crn
  ▶  carnelian run fixed.crn
Refund on its way.
```
