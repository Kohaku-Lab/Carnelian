# Task: Build `logpulse`, a Multi-Command Log Analyzer CLI

Build a command-line log analysis tool named `logpulse` that scans one or more log files or directories, tolerates malformed/corrupted lines, filters records, and prints structured reports in plain text or JSON. You are encouraged to use standard libraries or existing packages for CLI argument parsing, regular expressions, and RFC3339/ISO-8601 timestamp parsing.

## Input Format & File Discovery

Inputs are one or more file or directory paths passed after the subcommand and options:

```
logpulse <subcommand> [OPTIONS] <PATH>...
```

- For each directory path, recursively discover all `*.log` files (sorted by path). Regular file paths are read directly regardless of extension.
- Read files as raw bytes split on `\n` (stripping a single trailing `\r`). Blank lines (whitespace-only) and lines whose first non-space character is `#` are skipped and **not** counted as malformed.
- Valid lines must be valid UTF-8 and match:
  `<TS> [<LEVEL>] <SERVICE> req=<REQ> user=<USER> status=<STATUS> latency=<LAT>ms msg="<MSG>"`
  with no trailing junk after the closing quote:
  - `<TS>`: valid RFC3339/ISO-8601 date-time with mandatory timezone (`Z` or `[+-]HH:MM`) and optional fractional seconds (truncated to 3 digits; normalized to UTC `YYYY-MM-DDTHH:MM:SS.mmmZ`). Invalid calendar dates (e.g., Feb 30) or out-of-range offsets are malformed.
  - `<LEVEL>`: exact uppercase `DEBUG`, `INFO`, `WARN`, or `ERROR`.
  - `<SERVICE>`: `[a-z0-9][a-z0-9_-]*`.
  - `<REQ>`: `[A-Za-z0-9_-]+`; `<USER>`: `[^\s]+`.
  - `<STATUS>`: integer `100..599`; `<LAT>`: integer `0..3600000`.
  - `<MSG>`: double-quoted string supporting `\"` and `\\` escapes (other unescaped quotes or stray escapes are malformed).
- Any non-blank, non-comment line failing UTF-8 decoding, syntax, date validation, or range checks is counted in `malformed_lines` and skipped.

## Shared Options (All Subcommands)

- `--format text|json` (default `text`)
- `--since <TS>` / `--until <TS>`: inclusive UTC timestamp bounds (accepts same RFC3339 format).
- `--service <NAME>`: repeatable; keep only listed services.
- `--min-level DEBUG|INFO|WARN|ERROR` (default `DEBUG`; hierarchy `DEBUG < INFO < WARN < ERROR`).
- `--strict`: if `malformed_lines > 0`, print an error to `stderr` naming the count and first `path:line` and exit with code `3` without printing the report.

## Subcommands

1. **`summary`**: Reports `files_scanned`, `valid_lines`, `matched_lines`, `malformed_lines`, `by_level` counts (`DEBUG`, `INFO`, `WARN`, `ERROR` always present), and per-service stats sorted by `service` ascending: `count`, `error_count` (`level == ERROR`), `status_5xx` (`500..599`), `avg_latency_ms` (rounded to 2 decimals), `p95_latency_ms` (nearest-rank integer at index `ceil(0.95 * n) - 1`), and `max_latency_ms`.
2. **`errors [--top N]`** (default `10`): Considers matched records where `level == ERROR` or `status >= 500`, grouped by `(service, status, msg)`. Reports `total_error_records`, `unique_groups`, and top `N` groups sorted by `count` desc, `last_seen` desc, `service` asc, `status` asc, `msg` asc. Each group has `service`, `status`, `msg`, `count`, `first_seen`, `last_seen`.
3. **`timeline [--bucket minute|hour|day]`** (default `hour`): Groups matched records into UTC buckets (`YYYY-MM-DDTHH:MM:00Z`, `YYYY-MM-DDTHH:00:00Z`, or `YYYY-MM-DD`), omitting empty buckets, sorted chronologically ascending. Each bucket reports `bucket`, `count`, `error_count`, `status_5xx`, `avg_latency_ms`, `max_latency_ms`.
4. **`search --pattern <REGEX> [--user <USER>] [--limit N]`** (default `50`): Matches `<REGEX>` (unanchored) against unescaped `msg` and optional exact `user`. Sorted by `(timestamp asc, service asc, req asc, source line asc)`. Reports `total_matched` and up to `N` records.

## Exit Codes & Examples

- `0`: success.
- `1`: missing or unreadable input path (stderr message starting with `error:`).
- `2`: invalid arguments, unknown subcommand, invalid timestamp, invalid regex, or non-positive `--top`/`--limit` (stderr message starting with `error:`).
- `3`: `--strict` violation (stderr message starting with `error:`).

See `given/samples/` for sample log files and exact expected JSON and text outputs for every subcommand.
