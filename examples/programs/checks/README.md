# Checks

Runs due repository or release checks on a schedule, logs warnings and failures to standard error, and records when each
check last passed. All of it is Carnelian, using `std.process`, `std.datetime`, `std.logging`, and `std.cli`.

- `history.crn` reads and writes `ISO8601_UTC  name` lines with `parse_datetime` and formats elapsed `TimeDelta` spans.
- `runner.crn` checks whether `last_ok + check.every <= at`, runs due commands directly without a shell via
  `std.process.run`, turns non-zero exits into `ProcessError` via `check()`, and logs each event with `std.logging`.
- `main.crn` wires up the command-line flags (`--history`, `--as-of`, `--only`, `--force`, `--verbose`, `--quiet`,
  `--write`) and formats the status table.

```sh
carnelian run examples/programs/checks/main.crn
```

Without arguments it runs a sample schedule at a fixed UTC time. Pass arguments after the file to check your own
history file:

```sh
carnelian run examples/programs/checks/main.crn --history checks.log --write --verbose
```
