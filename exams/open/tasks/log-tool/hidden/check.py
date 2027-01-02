"""Hidden acceptance checker for the log-tool task.

Usage:
    python hidden/check.py FOLDER [--run "cmd ..."]
"""

from __future__ import annotations

import argparse
import json
import os
import shlex
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import Any

TASK_DIR = Path(__file__).resolve().parent.parent
SAMPLES_LOGS = TASK_DIR / "given" / "samples" / "logs"
SAMPLES_EXPECTED = TASK_DIR / "given" / "samples" / "expected"


def split_run_cmd(cmd: str) -> list[str]:
    if os.name == "nt":
        parts = shlex.split(cmd, posix=False)
        return [p[1:-1] if len(p) >= 2 and p[0] == p[-1] and p[0] in ('"', "'") else p for p in parts]
    return shlex.split(cmd)


def resolve_base_cmd(folder: Path, run_cmd: str | None) -> list[str]:
    if not run_cmd:
        return [sys.executable, str((folder / "logpulse.py").resolve())]
    parts = split_run_cmd(run_cmd)
    if parts:
        candidate = folder / parts[0]
        if not Path(parts[0]).is_absolute() and candidate.exists():
            parts[0] = str(candidate.resolve())
    return parts


def run_tool(base_cmd: list[str], args: list[str], timeout: int = 20) -> tuple[int, str, str]:
    proc = subprocess.run(
        [*base_cmd, *args],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=timeout,
    )
    stdout = proc.stdout.replace("\r\n", "\n").rstrip("\n")
    stderr = proc.stderr.replace("\r\n", "\n").rstrip("\n")
    return proc.returncode, stdout, stderr


def compare_json(actual: Any, expected: Any, path: str = "$") -> str | None:
    if isinstance(expected, dict):
        if not isinstance(actual, dict):
            return f"{path}: expected object, got {type(actual).__name__} ({actual!r})"
        exp_keys = set(expected.keys())
        act_keys = set(actual.keys())
        if exp_keys != act_keys:
            missing = sorted(exp_keys - act_keys)
            extra = sorted(act_keys - exp_keys)
            return f"{path}: key mismatch (missing={missing}, extra={extra})"
        for k in expected:
            diff = compare_json(actual[k], expected[k], f"{path}.{k}")
            if diff:
                return diff
        return None
    if isinstance(expected, list):
        if not isinstance(actual, list):
            return f"{path}: expected array, got {type(actual).__name__} ({actual!r})"
        if len(actual) != len(expected):
            return f"{path}: expected length {len(expected)}, got {len(actual)}"
        for i, (a, e) in enumerate(zip(actual, expected)):
            diff = compare_json(a, e, f"{path}[{i}]")
            if diff:
                return diff
        return None
    if isinstance(expected, float) or (isinstance(expected, (int, float)) and not isinstance(expected, bool) and path.endswith("avg_latency_ms")):
        if isinstance(actual, bool) or not isinstance(actual, (int, float)):
            return f"{path}: expected number {expected!r}, got {actual!r}"
        if abs(float(actual) - float(expected)) > 0.011:
            return f"{path}: expected {expected!r} (+/- 0.01), got {actual!r}"
        return None
    if type(actual) is not type(expected) or actual != expected:
        return f"{path}: expected {expected!r}, got {actual!r}"
    return None


def compare_text(actual: str, expected: str) -> str | None:
    a_lines = actual.split("\n") if actual else []
    e_lines = expected.split("\n") if expected else []
    if len(a_lines) != len(e_lines):
        return (
            f"line count mismatch: expected {len(e_lines)} lines, got {len(a_lines)} lines\n"
            f"  expected: {e_lines[:5]!r}\n"
            f"  actual:   {a_lines[:5]!r}"
        )
    for i, (al, el) in enumerate(zip(a_lines, e_lines), start=1):
        if al != el:
            return f"line {i} differs:\n  expected: {el!r}\n  actual:   {al!r}"
    return None


def expect_json_ok(base_cmd: list[str], args: list[str], expected: dict) -> str | None:
    rc, out, err = run_tool(base_cmd, args)
    if rc != 0:
        return f"expected exit 0, got {rc}; stderr={err!r}"
    try:
        parsed = json.loads(out)
    except json.JSONDecodeError as exc:
        return f"invalid JSON output: {exc}; raw={out[:200]!r}"
    return compare_json(parsed, expected)


def expect_text_ok(base_cmd: list[str], args: list[str], expected: str) -> str | None:
    rc, out, err = run_tool(base_cmd, args)
    if rc != 0:
        return f"expected exit 0, got {rc}; stderr={err!r}"
    return compare_text(out, expected.replace("\r\n", "\n").rstrip("\n"))


def build_hidden_fixtures(root: Path) -> dict[str, Path]:
    # 1. Corrupted / CRLF / nested directory / leap-year fixture
    dirty_dir = root / "dirty"
    (dirty_dir / "sub").mkdir(parents=True)
    # Non-.log file inside directory must be ignored when scanning directory,
    # but read when passed directly!
    (dirty_dir / "audit.txt").write_bytes(
        b'2026-03-16T10:00:00Z [INFO] audit req=a1 user=root status=200 latency=5ms msg="direct file"\n'
    )
    (dirty_dir / "a.log").write_bytes(
        b"# leading comment\r\n"
        b"   \r\n"
        b'2024-02-29T23:30:00-02:00 [INFO] auth req=leap1 user=ada status=200 latency=10ms msg="leap day ok"\r\n'
        b'2026-02-29T10:00:00Z [INFO] auth req=bad1 user=ada status=200 latency=10ms msg="not a leap year"\r\n'
        b'2026-04-31T10:00:00Z [INFO] auth req=bad2 user=ada status=200 latency=10ms msg="april 31"\r\n'
        b'2026-03-15T10:00:00+25:00 [INFO] auth req=bad3 user=ada status=200 latency=10ms msg="bad offset"\r\n'
        b"\xff\xfe binary garbage line\r\n"
        b'2026-03-15T10:00:00Z [INFO] auth req=bad4 user=ada status=99 latency=10ms msg="status too low"\r\n'
        b'2026-03-15T10:00:00Z [INFO] auth req=bad5 user=ada status=600 latency=10ms msg="status too high"\r\n'
        b'2026-03-15T10:00:00Z [INFO] auth req=bad6 user=ada status=200 latency=3600001ms msg="latency too high"\r\n'
        b'2026-03-15T10:00:00Z [INFO] auth req=bad7 user=ada status=200 latency=10ms msg="trailing" junk\r\n'
        b'2026-03-15T10:00:00Z [INFO] auth req=bad8 user=ada status=200 latency=10ms msg="bad \\x escape"\r\n'
    )
    (dirty_dir / "sub" / "b.log").write_bytes(
        b'  # indented comment\n'
        b'2024-03-01T09:30:00.9+08:00 [ERROR] billing req=leap2 user=bob status=500 latency=100ms msg="exact match"\n'
    )

    # 2. Clean fixture for timezone boundaries, p95, error tie-breaks, search sorting
    clean_dir = root / "clean"
    clean_dir.mkdir(parents=True)

    # 20 records for service "p95svc" with latencies 10, 20, ..., 200
    # ceil(0.95 * 20) - 1 = 18 -> 190ms (catches off-by-one int(0.95*20)=19 -> 200ms!)
    p95_lines = []
    for i in range(1, 21):
        sec = f"{i:02d}"
        p95_lines.append(
            f'2026-05-01T12:00:{sec}Z [INFO] p95svc req=p{i:02d} user=u1 status=200 latency={i * 10}ms msg="ok {i}"'
        )
    (clean_dir / "p95.log").write_text("\n".join(p95_lines) + "\n", encoding="utf-8")

    # Timezone shifts across midnight + error tie-breaking + search escaping
    tz_lines = [
        # 2026-05-01T23:30:00.123Z
        '2026-05-02T07:30:00.123999+08:00 [ERROR] zeta req=r1 user=alice status=500 latency=50ms msg="disk full"',
        # 2026-05-02T00:15:00.000Z (crosses UTC day boundary from -05:00!)
        '2026-05-01T19:15:00-05:00 [ERROR] alpha req=r2 user=bob status=500 latency=60ms msg="disk full"',
        # Same timestamp as r2 to test search tie-breaking (service asc, req asc, line asc)
        '2026-05-02T00:15:00.000Z [WARN] alpha req=r1 user=bob status=503 latency=70ms msg="path C:\\\\tmp\\\\\\"x\\""',
        '2026-05-02T00:15:00.000Z [ERROR] alpha req=r1 user=bob status=500 latency=80ms msg="disk full"',
        # Error groups with equal count=2:
        # group A: (alpha, 500, "disk full") count=2, last=2026-05-02T00:15:00.000Z
        # group B: (beta, 500, "disk full") count=2, last=2026-05-02T00:15:00.000Z  -> alpha before beta!
        '2026-05-02T00:10:00Z [ERROR] beta req=r3 user=bob status=500 latency=90ms msg="disk full"',
        '2026-05-02T00:15:00Z [ERROR] beta req=r4 user=bob status=500 latency=110ms msg="disk full"',
        # group C: (alpha, 502, "disk full") count=2, last=2026-05-02T00:15:00.000Z  -> status 500 before 502!
        '2026-05-02T00:12:00Z [ERROR] alpha req=r5 user=alice status=502 latency=40ms msg="disk full"',
        '2026-05-02T00:15:00Z [ERROR] alpha req=r6 user=alice status=502 latency=40ms msg="disk full"',
        # group D: (gamma, 500, "newer") count=2, last=2026-05-02T01:00:00.000Z -> newest last_seen wins among count=2!
        '2026-05-02T00:50:00Z [ERROR] gamma req=r7 user=carol status=500 latency=30ms msg="newer"',
        '2026-05-02T01:00:00Z [ERROR] gamma req=r8 user=carol status=500 latency=30ms msg="newer"',
    ]
    (clean_dir / "events.log").write_text("\n".join(tz_lines) + "\n", encoding="utf-8")

    return {"dirty": dirty_dir, "audit_txt": dirty_dir / "audit.txt", "clean": clean_dir, "p95": clean_dir / "p95.log", "events": clean_dir / "events.log"}


def run_all_checks(base_cmd: list[str]) -> list[tuple[str, bool, str]]:
    checks: list[tuple[str, bool, str]] = []

    def record(name: str, err: str | None) -> None:
        checks.append((name, err is None, err or ""))

    # 1-6: Sample suite checks
    record(
        "sample_summary_json",
        expect_json_ok(base_cmd, ["summary", "--format", "json", str(SAMPLES_LOGS)], json.loads((SAMPLES_EXPECTED / "summary.json").read_text(encoding="utf-8"))),
    )
    record(
        "sample_summary_text",
        expect_text_ok(base_cmd, ["summary", str(SAMPLES_LOGS)], (SAMPLES_EXPECTED / "summary.txt").read_text(encoding="utf-8")),
    )
    record(
        "sample_errors_json",
        expect_json_ok(base_cmd, ["errors", "--format", "json", str(SAMPLES_LOGS)], json.loads((SAMPLES_EXPECTED / "errors.json").read_text(encoding="utf-8"))),
    )
    record(
        "sample_errors_text",
        expect_text_ok(base_cmd, ["errors", str(SAMPLES_LOGS)], (SAMPLES_EXPECTED / "errors.txt").read_text(encoding="utf-8")),
    )
    record(
        "sample_timeline_json",
        expect_json_ok(base_cmd, ["timeline", "--bucket", "hour", "--format", "json", str(SAMPLES_LOGS)], json.loads((SAMPLES_EXPECTED / "timeline.json").read_text(encoding="utf-8"))),
    )
    err_sj = expect_json_ok(base_cmd, ["search", "--pattern", "timeout|signature", "--format", "json", str(SAMPLES_LOGS)], json.loads((SAMPLES_EXPECTED / "search.json").read_text(encoding="utf-8")))
    err_st = expect_text_ok(base_cmd, ["search", "--pattern", "timeout|signature", str(SAMPLES_LOGS)], (SAMPLES_EXPECTED / "search.txt").read_text(encoding="utf-8"))
    record("sample_search_json_and_text", err_sj or err_st)

    with tempfile.TemporaryDirectory() as tmp:
        fx = build_hidden_fixtures(Path(tmp))

        # 7. Corrupted UTF-8, CRLF, nested dir, leap year, invalid dates/ranges
        record(
            "hidden_corrupted_utf8_and_crlf",
            expect_json_ok(
                base_cmd,
                ["summary", "--format", "json", str(fx["dirty"])],
                {
                    "command": "summary",
                    "files_scanned": 2,
                    "valid_lines": 2,
                    "matched_lines": 2,
                    "malformed_lines": 9,
                    "by_level": {"DEBUG": 0, "INFO": 1, "WARN": 0, "ERROR": 1},
                    "services": [
                        {"service": "auth", "count": 1, "error_count": 0, "status_5xx": 0, "avg_latency_ms": 10.0, "p95_latency_ms": 10, "max_latency_ms": 10},
                        {"service": "billing", "count": 1, "error_count": 1, "status_5xx": 1, "avg_latency_ms": 100.0, "p95_latency_ms": 100, "max_latency_ms": 100},
                    ],
                },
            ),
        )

        # 8. Direct non-.log file path
        record(
            "hidden_direct_non_log_file",
            expect_json_ok(
                base_cmd,
                ["summary", "--format", "json", str(fx["audit_txt"])],
                {
                    "command": "summary",
                    "files_scanned": 1,
                    "valid_lines": 1,
                    "matched_lines": 1,
                    "malformed_lines": 0,
                    "by_level": {"DEBUG": 0, "INFO": 1, "WARN": 0, "ERROR": 0},
                    "services": [
                        {"service": "audit", "count": 1, "error_count": 0, "status_5xx": 0, "avg_latency_ms": 5.0, "p95_latency_ms": 5, "max_latency_ms": 5}
                    ],
                },
            ),
        )

        # 9. Timezone normalization + inclusive --since / --until
        record(
            "hidden_timezone_and_since_until",
            expect_json_ok(
                base_cmd,
                [
                    "summary",
                    "--format",
                    "json",
                    "--since",
                    "2026-05-01T23:30:00.123Z",
                    "--until",
                    "2026-05-02T00:12:00Z",
                    str(fx["events"]),
                ],
                {
                    "command": "summary",
                    "files_scanned": 1,
                    "valid_lines": 10,
                    "matched_lines": 3,
                    "malformed_lines": 0,
                    "by_level": {"DEBUG": 0, "INFO": 0, "WARN": 0, "ERROR": 3},
                    "services": [
                        {"service": "alpha", "count": 1, "error_count": 1, "status_5xx": 1, "avg_latency_ms": 40.0, "p95_latency_ms": 40, "max_latency_ms": 40},
                        {"service": "beta", "count": 1, "error_count": 1, "status_5xx": 1, "avg_latency_ms": 90.0, "p95_latency_ms": 90, "max_latency_ms": 90},
                        {"service": "zeta", "count": 1, "error_count": 1, "status_5xx": 1, "avg_latency_ms": 50.0, "p95_latency_ms": 50, "max_latency_ms": 50},
                    ],
                },
            ),
        )

        # 10. Repeatable --service and --min-level
        record(
            "hidden_service_and_min_level",
            expect_json_ok(
                base_cmd,
                [
                    "summary",
                    "--format",
                    "json",
                    "--service",
                    "alpha",
                    "--service",
                    "gamma",
                    "--min-level",
                    "ERROR",
                    str(fx["events"]),
                ],
                {
                    "command": "summary",
                    "files_scanned": 1,
                    "valid_lines": 10,
                    "matched_lines": 6,
                    "malformed_lines": 0,
                    "by_level": {"DEBUG": 0, "INFO": 0, "WARN": 0, "ERROR": 6},
                    "services": [
                        {"service": "alpha", "count": 4, "error_count": 4, "status_5xx": 4, "avg_latency_ms": 55.0, "p95_latency_ms": 80, "max_latency_ms": 80},
                        {"service": "gamma", "count": 2, "error_count": 2, "status_5xx": 2, "avg_latency_ms": 30.0, "p95_latency_ms": 30, "max_latency_ms": 30},
                    ],
                },
            ),
        )

        # 11. Exact nearest-rank p95 on 20 items (ceil(0.95*20)-1 = 18 -> 190ms, NOT 200ms)
        record(
            "hidden_p95_and_avg_accuracy",
            expect_json_ok(
                base_cmd,
                ["summary", "--format", "json", str(fx["p95"])],
                {
                    "command": "summary",
                    "files_scanned": 1,
                    "valid_lines": 20,
                    "matched_lines": 20,
                    "malformed_lines": 0,
                    "by_level": {"DEBUG": 0, "INFO": 20, "WARN": 0, "ERROR": 0},
                    "services": [
                        {"service": "p95svc", "count": 20, "error_count": 0, "status_5xx": 0, "avg_latency_ms": 105.0, "p95_latency_ms": 190, "max_latency_ms": 200}
                    ],
                },
            ),
        )

        # 12. Errors multi-key tie-break and --top truncation
        record(
            "hidden_errors_tiebreak_and_top",
            expect_json_ok(
                base_cmd,
                ["errors", "--top", "3", "--format", "json", str(fx["events"])],
                {
                    "command": "errors",
                    "total_error_records": 10,
                    "unique_groups": 6,
                    "groups": [
                        {"service": "gamma", "status": 500, "msg": "newer", "count": 2, "first_seen": "2026-05-02T00:50:00.000Z", "last_seen": "2026-05-02T01:00:00.000Z"},
                        {"service": "alpha", "status": 500, "msg": "disk full", "count": 2, "first_seen": "2026-05-02T00:15:00.000Z", "last_seen": "2026-05-02T00:15:00.000Z"},
                        {"service": "alpha", "status": 502, "msg": "disk full", "count": 2, "first_seen": "2026-05-02T00:12:00.000Z", "last_seen": "2026-05-02T00:15:00.000Z"},
                    ],
                },
            ),
        )

        # 13. Timeline day & minute buckets across UTC day boundary
        err_day = expect_json_ok(
            base_cmd,
            ["timeline", "--bucket", "day", "--format", "json", str(fx["events"])],
            {
                "command": "timeline",
                "bucket_size": "day",
                "buckets": [
                    {"bucket": "2026-05-01", "count": 1, "error_count": 1, "status_5xx": 1, "avg_latency_ms": 50.0, "max_latency_ms": 50},
                    {"bucket": "2026-05-02", "count": 9, "error_count": 8, "status_5xx": 9, "avg_latency_ms": 61.11, "max_latency_ms": 110},
                ],
            },
        )
        err_min = expect_json_ok(
            base_cmd,
            ["timeline", "--bucket", "minute", "--format", "json", "--since", "2026-05-02T00:50:00Z", str(fx["events"])],
            {
                "command": "timeline",
                "bucket_size": "minute",
                "buckets": [
                    {"bucket": "2026-05-02T00:50:00Z", "count": 1, "error_count": 1, "status_5xx": 1, "avg_latency_ms": 30.0, "max_latency_ms": 30},
                    {"bucket": "2026-05-02T01:00:00Z", "count": 1, "error_count": 1, "status_5xx": 1, "avg_latency_ms": 30.0, "max_latency_ms": 30},
                ],
            },
        )
        record("hidden_timeline_day_and_minute", err_day or err_min)

        # 14. Search regex on unescaped quotes/backslashes, --user, --limit, deterministic tie-break
        record(
            "hidden_search_regex_user_limit_sort",
            expect_json_ok(
                base_cmd,
                ["search", "--pattern", r'disk|C:\\tmp\\"x"', "--user", "bob", "--limit", "3", "--format", "json", str(fx["events"])],
                {
                    "command": "search",
                    "total_matched": 5,
                    "records": [
                        {"timestamp": "2026-05-02T00:10:00.000Z", "level": "ERROR", "service": "beta", "req": "r3", "user": "bob", "status": 500, "latency_ms": 90, "msg": "disk full"},
                        {"timestamp": "2026-05-02T00:15:00.000Z", "level": "WARN", "service": "alpha", "req": "r1", "user": "bob", "status": 503, "latency_ms": 70, "msg": 'path C:\\tmp\\"x"'},
                        {"timestamp": "2026-05-02T00:15:00.000Z", "level": "ERROR", "service": "alpha", "req": "r1", "user": "bob", "status": 500, "latency_ms": 80, "msg": "disk full"},
                    ],
                },
            ),
        )

        # 15. Empty match set (text & json)
        err_ej = expect_json_ok(
            base_cmd,
            ["summary", "--service", "nonexistent", "--format", "json", str(fx["events"])],
            {
                "command": "summary",
                "files_scanned": 1,
                "valid_lines": 10,
                "matched_lines": 0,
                "malformed_lines": 0,
                "by_level": {"DEBUG": 0, "INFO": 0, "WARN": 0, "ERROR": 0},
                "services": [],
            },
        )
        err_et = expect_text_ok(
            base_cmd,
            ["errors", "--service", "nonexistent", str(fx["events"])],
            "ERRORS (total=0 unique=0)\n(none)",
        )
        record("hidden_empty_matches_json_and_text", err_ej or err_et)

        # 16. --strict mode (exit 3 on dirty, exit 0 on clean)
        rc_dirty, out_dirty, err_dirty = run_tool(base_cmd, ["summary", "--strict", str(fx["dirty"])])
        rc_clean, _, err_clean = run_tool(base_cmd, ["summary", "--strict", str(fx["events"])])
        strict_err: str | None = None
        if rc_dirty != 3:
            strict_err = f"--strict on dirty dir: expected exit 3, got {rc_dirty} (stderr={err_dirty!r})"
        elif out_dirty.strip():
            strict_err = f"--strict on dirty dir should not print stdout, got {out_dirty[:120]!r}"
        elif not err_dirty.lower().startswith("error:") or "9" not in err_dirty:
            strict_err = f"--strict stderr should start with 'error:' and include count 9, got {err_dirty!r}"
        elif rc_clean != 0:
            strict_err = f"--strict on clean file: expected exit 0, got {rc_clean} (stderr={err_clean!r})"
        record("hidden_strict_mode_exit_3", strict_err)

        # 17. Missing path -> exit 1
        rc_miss, _, err_miss = run_tool(base_cmd, ["summary", str(Path(tmp) / "does_not_exist.log")])
        miss_err: str | None = None
        if rc_miss != 1:
            miss_err = f"missing path: expected exit 1, got {rc_miss} (stderr={err_miss!r})"
        elif not err_miss.lower().startswith("error:"):
            miss_err = f"missing path stderr should start with 'error:', got {err_miss!r}"
        record("hidden_missing_path_exit_1", miss_err)

        # 18. Invalid CLI arguments -> exit 2
        bad_cases = [
            ("bad_since", ["summary", "--since", "2026-02-30T00:00:00Z", str(fx["events"])]),
            ("bad_regex", ["search", "--pattern", "[unclosed", str(fx["events"])]),
            ("top_zero", ["errors", "--top", "0", str(fx["events"])]),
            ("limit_zero", ["search", "--pattern", "x", "--limit", "0", str(fx["events"])]),
            ("bad_bucket", ["timeline", "--bucket", "week", str(fx["events"])]),
            ("bad_format", ["summary", "--format", "xml", str(fx["events"])]),
            ("bad_subcommand", ["bogus", str(fx["events"])]),
        ]
        cli_errs: list[str] = []
        for label, argv in bad_cases:
            rc, _, err = run_tool(base_cmd, argv)
            if rc != 2:
                cli_errs.append(f"{label}: expected exit 2, got {rc} (stderr={err!r})")
            elif not err.lower().startswith("error:"):
                cli_errs.append(f"{label}: stderr should start with 'error:', got {err!r}")
        record("hidden_invalid_cli_args_exit_2", "; ".join(cli_errs) if cli_errs else None)

    return checks


def main() -> int:
    parser = argparse.ArgumentParser(description="Hidden acceptance suite for log-tool.")
    parser.add_argument("folder", help="Path to submission directory.")
    parser.add_argument(
        "--run",
        dest="run_cmd",
        default=None,
        help='Command to execute the tool (default: "python <FOLDER>/logpulse.py").',
    )
    args = parser.parse_args()

    folder = Path(args.folder).resolve()
    if not folder.is_dir():
        print(f"FAIL [folder_exists]: directory not found: {folder}")
        print("SUMMARY: 0/1 passed")
        return 1

    base_cmd = resolve_base_cmd(folder, args.run_cmd)
    checks = run_all_checks(base_cmd)

    passed = 0
    for name, ok, detail in checks:
        status = "PASS" if ok else "FAIL"
        if ok:
            passed += 1
        print(f"{status} [{name}]" + (f" ({detail})" if detail else ""))

    total = len(checks)
    print(f"SUMMARY: {passed}/{total} passed")
    return 0 if passed == total else 1


if __name__ == "__main__":
    raise SystemExit(main())
