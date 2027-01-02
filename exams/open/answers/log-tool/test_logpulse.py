"""Comprehensive integration tests for logpulse."""

from __future__ import annotations

import json
import math
import os
import pathlib
import subprocess
import pytest

ROOT = pathlib.Path(__file__).resolve().parent.parent
SAMPLES_LOGS = ROOT / "given" / "samples" / "logs"
SAMPLES_EXPECTED = ROOT / "given" / "samples" / "expected"


def _resolve_exe() -> pathlib.Path:
    env_exe = os.environ.get("LOGPULSE_EXE")
    if env_exe:
        return pathlib.Path(env_exe)
    final_exe = ROOT / "work" / "logpulse.exe"
    if final_exe.exists():
        return final_exe
    release_exe = ROOT / "work" / "logpulse" / "target" / "release" / "logpulse.exe"
    if release_exe.exists():
        return release_exe
    return ROOT / "work" / "logpulse" / "target" / "debug" / "logpulse.exe"


def run_logpulse(*args: str) -> subprocess.CompletedProcess[str]:
    exe = _resolve_exe()
    return subprocess.run(
        [str(exe), *args],
        capture_output=True,
        text=True,
        encoding="utf-8",
        cwd=str(ROOT),
    )


def make_line(
    ts: str = "2026-03-15T08:00:00Z",
    level: str = "INFO",
    service: str = "auth",
    req: str = "r1",
    user: str = "alice",
    status: int = 200,
    latency: int = 10,
    msg: str = "ok",
) -> str:
    return (
        f'{ts} [{level}] {service} req={req} user={user} '
        f'status={status} latency={latency}ms msg="{msg}"'
    )


# ---------------------------------------------------------------------------
# 1. Sample expected outputs (exact match)
# ---------------------------------------------------------------------------


@pytest.mark.parametrize(
    ("cli_args", "expected_file"),
    [
        (["summary", "given/samples/logs"], "summary.txt"),
        (["summary", "--format", "json", "given/samples/logs"], "summary.json"),
        (["errors", "given/samples/logs"], "errors.txt"),
        (["errors", "--format", "json", "given/samples/logs"], "errors.json"),
        (["timeline", "--bucket", "hour", "given/samples/logs"], "timeline.txt"),
        (
            ["timeline", "--bucket", "hour", "--format", "json", "given/samples/logs"],
            "timeline.json",
        ),
        (["search", "--pattern", "timeout|signature", "given/samples/logs"], "search.txt"),
        (
            [
                "search",
                "--pattern",
                "timeout|signature",
                "--format",
                "json",
                "given/samples/logs",
            ],
            "search.json",
        ),
    ],
)
def test_given_samples_exact(cli_args: list[str], expected_file: str) -> None:
    res = run_logpulse(*cli_args)
    assert res.returncode == 0, res.stderr
    assert res.stderr == ""
    expected = (
        (SAMPLES_EXPECTED / expected_file)
        .read_text(encoding="utf-8")
        .replace("\r\n", "\n")
        .rstrip("\n")
    )
    actual = res.stdout.replace("\r\n", "\n").rstrip("\n")
    assert actual == expected


# ---------------------------------------------------------------------------
# 2. File discovery & raw bytes handling
# ---------------------------------------------------------------------------


def test_recursive_discovery_and_direct_non_log_file(tmp_path: pathlib.Path) -> None:
    sub = tmp_path / "dir" / "nested"
    sub.mkdir(parents=True)
    (tmp_path / "dir" / "b.log").write_text(make_line(req="b") + "\n", encoding="utf-8")
    (sub / "a.log").write_text(make_line(req="a") + "\n", encoding="utf-8")
    (tmp_path / "dir" / "ignore.txt").write_text(make_line(req="ign") + "\n", encoding="utf-8")
    direct = tmp_path / "custom.txt"
    direct.write_text(make_line(req="direct") + "\n", encoding="utf-8")

    res = run_logpulse("summary", "--format", "json", str(tmp_path / "dir"), str(direct))
    assert res.returncode == 0, res.stderr
    data = json.loads(res.stdout)
    assert data["files_scanned"] == 3
    assert data["valid_lines"] == 3
    assert data["malformed_lines"] == 0


def test_empty_directory(tmp_path: pathlib.Path) -> None:
    empty = tmp_path / "empty"
    empty.mkdir()
    res = run_logpulse("summary", "--format", "json", str(empty))
    assert res.returncode == 0, res.stderr
    data = json.loads(res.stdout)
    assert data["files_scanned"] == 0
    assert data["valid_lines"] == 0
    assert data["matched_lines"] == 0
    assert data["malformed_lines"] == 0
    assert data["by_level"] == {"DEBUG": 0, "INFO": 0, "WARN": 0, "ERROR": 0}
    assert data["services"] == []


def test_raw_bytes_crlf_double_cr_comments_and_invalid_utf8(tmp_path: pathlib.Path) -> None:
    f = tmp_path / "raw.log"
    valid_1 = make_line(req="r1").encode("utf-8")
    valid_2 = make_line(req="r2").encode("utf-8")
    double_cr = make_line(req="r3").encode("utf-8") + b"\r\r\n"  # leaves trailing \r -> malformed
    raw = (
        b"   \r\n"  # line 1: blank
        b"\t# indented comment with bad utf8 \xff\xfe\n"  # line 2: comment
        + valid_1 + b"\r\n"  # line 3: valid CRLF
        + b"bad utf8 \xff\xfe line\n"  # line 4: malformed (first!)
        + double_cr  # line 5: malformed (trailing \r)
        + valid_2  # line 6: valid without trailing \n
    )
    f.write_bytes(raw)

    res = run_logpulse("summary", "--format", "json", str(f))
    assert res.returncode == 0, res.stderr
    data = json.loads(res.stdout)
    assert data["files_scanned"] == 1
    assert data["valid_lines"] == 2
    assert data["matched_lines"] == 2
    assert data["malformed_lines"] == 2

    strict = run_logpulse("summary", "--strict", str(f))
    assert strict.returncode == 3
    assert strict.stdout == ""
    assert strict.stderr.startswith("error:")
    assert "2" in strict.stderr
    assert f"{f}:4" in strict.stderr


# ---------------------------------------------------------------------------
# 3. Line grammar, timestamps, ranges, and message escaping
# ---------------------------------------------------------------------------


@pytest.mark.parametrize(
    "line",
    [
        # Valid edge timestamps
        make_line(ts="2024-02-29T12:00:00Z"),
        make_line(ts="2000-02-29T23:59:59.999999Z"),
        make_line(ts="2026-03-15t08:10:00z"),
        make_line(ts="2026-03-15T08:10:00-00:00"),
        make_line(ts="2026-03-15T08:10:00+23:59"),
        make_line(ts="2026-03-15T08:10:00-23:59"),
        make_line(ts="1969-12-31T23:59:59.5Z"),
        # Valid boundary values
        make_line(service="0", req="A_b-9", user="u@x", status=100, latency=0, msg=""),
        make_line(service="a0_-z", status=599, latency=3600000, msg=r"end\\"),
        make_line(msg=r"quote \" and slash \\ and unicode café"),
    ],
)
def test_valid_lines_accepted(tmp_path: pathlib.Path, line: str) -> None:
    f = tmp_path / "ok.log"
    f.write_text(line + "\n", encoding="utf-8")
    res = run_logpulse("summary", "--strict", "--format", "json", str(f))
    assert res.returncode == 0, res.stderr
    data = json.loads(res.stdout)
    assert data["valid_lines"] == 1
    assert data["malformed_lines"] == 0


@pytest.mark.parametrize(
    "bad_line",
    [
        # Bad timestamps
        make_line(ts="2026-02-29T10:00:00Z"),  # non-leap year
        make_line(ts="2100-02-29T10:00:00Z"),  # century non-leap
        make_line(ts="2026-04-31T10:00:00Z"),  # April 31
        make_line(ts="2026-13-01T10:00:00Z"),  # month 13
        make_line(ts="2026-03-15T24:00:00Z"),  # hour 24
        make_line(ts="2026-03-15T10:00:60Z"),  # second 60
        make_line(ts="2026-03-15T10:00:00"),  # missing TZ
        make_line(ts="2026-03-15T10:00:00+0800"),  # missing colon in offset
        make_line(ts="2026-03-15T10:00:00+24:00"),  # offset hour out of range
        make_line(ts="2026-03-15T10:00:00+08:60"),  # offset min out of range
        make_line(ts="2026-03-15T10:00:00.Z"),  # dot without fractional digits
        # Bad level
        make_line(level="TRACE"),
        make_line(level="info"),
        make_line(level="WARNING"),
        # Bad service
        make_line(service="Auth"),
        make_line(service="-auth"),
        make_line(service="_auth"),
        make_line(service="auth.api"),
        # Bad req / user
        make_line(req="r.1"),
        make_line(req=""),
        make_line(user=""),
        make_line(user="a\tb"),
        # Bad status / latency
        make_line(status=99),
        make_line(status=600),
        make_line(latency=-1),
        make_line(latency=3600001),
        '2026-03-15T08:00:00Z [INFO] auth req=r1 user=u status=+200 latency=10ms msg="ok"',
        '2026-03-15T08:00:00Z [INFO] auth req=r1 user=u status=200 latency=10s msg="ok"',
        '2026-03-15T08:00:00Z [INFO] auth req=r1 user=u status=99999999999999999999999 latency=10ms msg="ok"',
        # Bad msg / trailing junk / whitespace
        '2026-03-15T08:00:00Z [INFO] auth req=r1 user=u status=200 latency=10ms msg="ok" ',
        '2026-03-15T08:00:00Z [INFO] auth req=r1 user=u status=200 latency=10ms msg="ok" junk',
        '2026-03-15T08:00:00Z [INFO] auth req=r1 user=u status=200 latency=10ms msg="bad "quote""',
        r'2026-03-15T08:00:00Z [INFO] auth req=r1 user=u status=200 latency=10ms msg="bad\n"',
        r'2026-03-15T08:00:00Z [INFO] auth req=r1 user=u status=200 latency=10ms msg="unclosed\"',
        ' 2026-03-15T08:00:00Z [INFO] auth req=r1 user=u status=200 latency=10ms msg="leading space"',
        '2026-03-15T08:00:00Z  [INFO] auth req=r1 user=u status=200 latency=10ms msg="double space"',
    ],
)
def test_malformed_lines_rejected(tmp_path: pathlib.Path, bad_line: str) -> None:
    f = tmp_path / "bad.log"
    f.write_text(bad_line + "\n", encoding="utf-8")
    res = run_logpulse("summary", "--format", "json", str(f))
    assert res.returncode == 0, res.stderr
    data = json.loads(res.stdout)
    assert data["valid_lines"] == 0, f"Unexpectedly accepted: {bad_line}"
    assert data["malformed_lines"] == 1


def test_timestamp_normalization_and_truncation(tmp_path: pathlib.Path) -> None:
    f = tmp_path / "tz.log"
    lines = [
        make_line(ts="2026-01-01T00:30:00.999999+02:00", req="r1", msg="year-back"),
        make_line(ts="2025-12-31T23:30:00.05-02:00", req="r2", msg="year-fwd"),
    ]
    f.write_text("\n".join(lines) + "\n", encoding="utf-8")
    res = run_logpulse("search", "--pattern", "year", "--format", "json", str(f))
    assert res.returncode == 0, res.stderr
    data = json.loads(res.stdout)
    assert [r["timestamp"] for r in data["records"]] == [
        "2025-12-31T22:30:00.999Z",
        "2026-01-01T01:30:00.050Z",
    ]


# ---------------------------------------------------------------------------
# 4. Shared filters
# ---------------------------------------------------------------------------


def test_shared_filters_summary() -> None:
    res = run_logpulse(
        "summary",
        "--format",
        "json",
        "--since",
        "2026-03-15T16:15:00+08:00",  # 08:15:00Z
        "--until",
        "2026-03-15T09:20:00Z",
        "--service",
        "auth",
        "--service",
        "billing",
        "--min-level",
        "WARN",
        str(SAMPLES_LOGS),
    )
    assert res.returncode == 0, res.stderr
    data = json.loads(res.stdout)
    assert data["valid_lines"] == 9
    assert data["malformed_lines"] == 3
    # Included in [08:15:00Z, 09:20:00Z] & {auth, billing} & >= WARN:
    # r003 (08:15:00Z WARN auth), r004 (08:45:10.123Z ERROR billing), r006 (09:12:00Z WARN billing)
    assert data["matched_lines"] == 3
    assert data["by_level"] == {"DEBUG": 0, "INFO": 0, "WARN": 2, "ERROR": 1}
    assert [s["service"] for s in data["services"]] == ["auth", "billing"]


# ---------------------------------------------------------------------------
# 5. Subcommand specifics: p95, errors tie-breakers, timeline buckets, search
# ---------------------------------------------------------------------------


@pytest.mark.parametrize("n", [1, 2, 19, 20, 21, 100])
def test_summary_p95_nearest_rank(tmp_path: pathlib.Path, n: int) -> None:
    f = tmp_path / "p95.log"
    # Insert latencies in reverse order to verify sorting
    lines = [make_line(req=f"r{i}", latency=(n - i) * 10) for i in range(n)]
    f.write_text("\n".join(lines) + "\n", encoding="utf-8")
    res = run_logpulse("summary", "--format", "json", str(f))
    assert res.returncode == 0, res.stderr
    stat = json.loads(res.stdout)["services"][0]
    expected_p95 = sorted((n - i) * 10 for i in range(n))[math.ceil(0.95 * n) - 1]
    assert stat["p95_latency_ms"] == expected_p95
    assert stat["max_latency_ms"] == n * 10


def test_errors_sorting_tiebreakers_and_top(tmp_path: pathlib.Path) -> None:
    f = tmp_path / "errs.log"
    lines = [
        # Group A: count=2, last=09:00, billing 503 "z"
        make_line(ts="2026-03-15T09:00:00Z", level="ERROR", service="billing", status=503, msg="z"),
        make_line(ts="2026-03-15T08:00:00Z", level="INFO", service="billing", status=503, msg="z"),
        # Group B: count=1, last=10:00, auth 500 "b"
        make_line(ts="2026-03-15T10:00:00Z", level="WARN", service="auth", status=500, msg="b"),
        # Group C: count=1, last=10:00, auth 500 "a" (msg asc beats "b")
        make_line(ts="2026-03-15T10:00:00Z", level="ERROR", service="auth", status=500, msg="a"),
        # Group D: count=1, last=10:00, auth 400 "z" (status asc beats 500)
        make_line(ts="2026-03-15T10:00:00Z", level="ERROR", service="auth", status=400, msg="z"),
        # Group E: count=1, last=10:00, api 500 "z" (service asc beats "auth")
        make_line(ts="2026-03-15T10:00:00Z", level="ERROR", service="api", status=500, msg="z"),
        # Non-error record (ignored)
        make_line(ts="2026-03-15T11:00:00Z", level="WARN", service="api", status=499, msg="nope"),
    ]
    f.write_text("\n".join(lines) + "\n", encoding="utf-8")

    res = run_logpulse("errors", "--top", "4", "--format", "json", str(f))
    assert res.returncode == 0, res.stderr
    data = json.loads(res.stdout)
    assert data["total_error_records"] == 6
    assert data["unique_groups"] == 5
    assert len(data["groups"]) == 4
    order = [(g["service"], g["status"], g["msg"]) for g in data["groups"]]
    assert order == [
        ("billing", 503, "z"),
        ("api", 500, "z"),
        ("auth", 400, "z"),
        ("auth", 500, "a"),
    ]
    assert data["groups"][0]["first_seen"] == "2026-03-15T08:00:00.000Z"
    assert data["groups"][0]["last_seen"] == "2026-03-15T09:00:00.000Z"


def test_timeline_minute_and_day_buckets(tmp_path: pathlib.Path) -> None:
    f = tmp_path / "tl.log"
    lines = [
        make_line(ts="2026-03-15T08:05:10Z", latency=10),
        make_line(ts="2026-03-15T08:05:59Z", level="ERROR", status=500, latency=30),
        make_line(ts="2026-03-16T01:00:00+02:00", latency=50),  # 2026-03-15T23:00:00Z
        make_line(ts="2026-03-16T00:01:00Z", latency=70),
    ]
    f.write_text("\n".join(lines) + "\n", encoding="utf-8")

    r_min = run_logpulse("timeline", "--bucket", "minute", "--format", "json", str(f))
    assert r_min.returncode == 0, r_min.stderr
    d_min = json.loads(r_min.stdout)
    assert d_min["bucket_size"] == "minute"
    assert [b["bucket"] for b in d_min["buckets"]] == [
        "2026-03-15T08:05:00Z",
        "2026-03-15T23:00:00Z",
        "2026-03-16T00:01:00Z",
    ]
    assert d_min["buckets"][0]["count"] == 2
    assert d_min["buckets"][0]["avg_latency_ms"] == 20.0

    r_day = run_logpulse("timeline", "--bucket", "day", "--format", "json", str(f))
    assert r_day.returncode == 0, r_day.stderr
    d_day = json.loads(r_day.stdout)
    assert d_day["bucket_size"] == "day"
    assert [b["bucket"] for b in d_day["buckets"]] == ["2026-03-15", "2026-03-16"]
    assert d_day["buckets"][0]["count"] == 3
    assert d_day["buckets"][0]["avg_latency_ms"] == 30.0


def test_search_unescaped_regex_user_limit_and_tiebreakers(tmp_path: pathlib.Path) -> None:
    f = tmp_path / "search.log"
    lines = [
        # Same timestamp, test service/req/line tie-breaking
        make_line(ts="2026-03-15T08:00:00Z", service="b", req="r1", user="u1", msg=r"k=a\\b"),
        make_line(ts="2026-03-15T08:00:00Z", service="a", req="r2", user="u1", msg=r"k=a\\b"),
        make_line(ts="2026-03-15T08:00:00Z", service="a", req="r1", user="u1", msg=r"k=a\\b"),
        make_line(ts="2026-03-15T08:00:00Z", service="a", req="r1", user="u1", msg=r"k=a\\b2"),
        make_line(ts="2026-03-15T08:00:00Z", service="a", req="r1", user="u2", msg=r"k=a\\b"),
    ]
    f.write_text("\n".join(lines) + "\n", encoding="utf-8")

    # Regex matches literal single backslash in unescaped msg (`a\b`)
    res = run_logpulse(
        "search",
        "--pattern",
        r"a\\b",
        "--user",
        "u1",
        "--limit",
        "3",
        "--format",
        "json",
        str(f),
    )
    assert res.returncode == 0, res.stderr
    data = json.loads(res.stdout)
    assert data["total_matched"] == 4
    assert len(data["records"]) == 3
    assert [(r["service"], r["req"], r["msg"]) for r in data["records"]] == [
        ("a", "r1", "k=a\\b"),
        ("a", "r1", "k=a\\b2"),
        ("a", "r2", "k=a\\b"),
    ]


# ---------------------------------------------------------------------------
# 6. Exit codes 1, 2, 3
# ---------------------------------------------------------------------------


def test_exit_code_1_missing_input() -> None:
    res = run_logpulse("summary", "does_not_exist_12345.log")
    assert res.returncode == 1
    assert res.stdout == ""
    assert res.stderr.startswith("error:")


@pytest.mark.parametrize(
    "bad_args",
    [
        [],
        ["unknown", "given/samples/logs"],
        ["summary"],
        ["summary", "--bogus", "given/samples/logs"],
        ["summary", "--format", "xml", "given/samples/logs"],
        ["summary", "--min-level", "TRACE", "given/samples/logs"],
        ["summary", "--min-level", "info", "given/samples/logs"],
        ["summary", "--since", "not-a-timestamp", "given/samples/logs"],
        ["summary", "--until", "2026-02-30T00:00:00Z", "given/samples/logs"],
        ["errors", "--top", "0", "given/samples/logs"],
        ["errors", "--top", "-3", "given/samples/logs"],
        ["errors", "--top", "abc", "given/samples/logs"],
        ["timeline", "--bucket", "week", "given/samples/logs"],
        ["search", "given/samples/logs"],  # missing --pattern
        ["search", "--pattern", "[unclosed", "given/samples/logs"],
        ["search", "--pattern", "ok", "--limit", "0", "given/samples/logs"],
        ["search", "--pattern", "ok", "--limit", "-1", "given/samples/logs"],
        ["search", "--pattern", "ok", "--limit", "abc", "given/samples/logs"],
    ],
)
def test_exit_code_2_invalid_cli(bad_args: list[str]) -> None:
    res = run_logpulse(*bad_args)
    assert res.returncode == 2, f"args={bad_args}, rc={res.returncode}, stderr={res.stderr!r}"
    assert res.stdout == ""
    assert res.stderr.startswith("error:")


def test_exit_code_3_strict_violation() -> None:
    res = run_logpulse("errors", "--strict", "given/samples/logs")
    assert res.returncode == 3
    assert res.stdout == ""
    assert res.stderr.startswith("error:")
    assert "3" in res.stderr
    assert "app.log:6" in res.stderr


def test_empty_results_text_and_json(tmp_path: pathlib.Path) -> None:
    f = tmp_path / "empty.log"
    f.write_text("# only comments\n\n   \n", encoding="utf-8")

    # --strict succeeds when malformed_lines == 0
    r_sum = run_logpulse("summary", "--strict", str(f))
    assert r_sum.returncode == 0, r_sum.stderr
    assert r_sum.stdout.strip() == "\n".join(
        [
            "SUMMARY",
            "files_scanned: 1",
            "valid_lines: 0",
            "matched_lines: 0",
            "malformed_lines: 0",
            "levels: DEBUG=0 INFO=0 WARN=0 ERROR=0",
            "services:",
        ]
    )

    r_err = run_logpulse("errors", "--strict", str(f))
    assert r_err.returncode == 0, r_err.stderr
    assert r_err.stdout.strip() == "ERRORS (total=0 unique=0)"

    r_tl = run_logpulse("timeline", "--strict", str(f))
    assert r_tl.returncode == 0, r_tl.stderr
    assert r_tl.stdout.strip() == "TIMELINE (bucket=hour)"

    r_search = run_logpulse("search", "--pattern", ".*", "--strict", str(f))
    assert r_search.returncode == 0, r_search.stderr
    assert r_search.stdout.strip() == "SEARCH (matched=0 shown=0)"


def test_errors_and_search_text_escaping_roundtrip(tmp_path: pathlib.Path) -> None:
    f = tmp_path / "esc.log"
    # Unescaped message: path="a\b"
    f.write_text(
        '2026-03-15T08:00:00Z [ERROR] api req=r1 user=- status=500 latency=5ms msg="path=\\"a\\\\b\\""\n',
        encoding="utf-8",
    )

    r_err_txt = run_logpulse("errors", str(f))
    assert r_err_txt.returncode == 0, r_err_txt.stderr
    assert 'msg="path=\\"a\\\\b\\""' in r_err_txt.stdout

    r_err_json = run_logpulse("errors", "--format", "json", str(f))
    assert r_err_json.returncode == 0, r_err_json.stderr
    assert json.loads(r_err_json.stdout)["groups"][0]["msg"] == 'path="a\\b"'

    r_search_txt = run_logpulse("search", "--pattern", r'"a\\b"', "--user", "-", str(f))
    assert r_search_txt.returncode == 0, r_search_txt.stderr
    assert 'msg="path=\\"a\\\\b\\""' in r_search_txt.stdout


def test_strict_multi_file_sorted_order(tmp_path: pathlib.Path) -> None:
    d = tmp_path / "multi"
    d.mkdir()
    (d / "b.log").write_text("bad b1\nbad b2\n", encoding="utf-8")
    (d / "a.log").write_text(make_line() + "\nbad a2\n", encoding="utf-8")

    res = run_logpulse("summary", "--strict", str(d))
    assert res.returncode == 3
    assert res.stdout == ""
    assert res.stderr.startswith("error:")
    assert "3" in res.stderr
    assert "a.log:2" in res.stderr


def test_filters_apply_to_all_subcommands() -> None:
    # Only billing ERRORs in [08:40Z, 09:00Z] -> only r004
    base = [
        "--since",
        "2026-03-15T08:40:00Z",
        "--until",
        "2026-03-15T09:00:00Z",
        "--service",
        "billing",
        "--min-level",
        "ERROR",
        "--format",
        "json",
    ]
    d_err = json.loads(run_logpulse("errors", *base, str(SAMPLES_LOGS)).stdout)
    assert d_err["total_error_records"] == 1
    assert d_err["unique_groups"] == 1

    d_tl = json.loads(run_logpulse("timeline", "--bucket", "minute", *base, str(SAMPLES_LOGS)).stdout)
    assert len(d_tl["buckets"]) == 1
    assert d_tl["buckets"][0]["bucket"] == "2026-03-15T08:45:00Z"
    assert d_tl["buckets"][0]["count"] == 1

    d_srch = json.loads(
        run_logpulse("search", "--pattern", "stripe", *base, str(SAMPLES_LOGS)).stdout
    )
    assert d_srch["total_matched"] == 1
    assert d_srch["records"][0]["req"] == "r004"


def test_large_file_50k_lines(tmp_path: pathlib.Path) -> None:
    f = tmp_path / "big.log"
    chunk = [
        make_line(
            ts=f"2026-03-15T08:{(i // 60) % 60:02d}:{i % 60:02d}.{i % 1000:03d}Z",
            level="ERROR" if i % 10 == 0 else "INFO",
            service="svc-a" if i % 2 == 0 else "svc-b",
            req=f"r{i}",
            user=f"u{i % 5}",
            status=503 if i % 10 == 0 else 200,
            latency=(i % 500) + 1,
            msg="timeout on upstream" if i % 10 == 0 else "ok",
        )
        for i in range(50000)
    ]
    f.write_text("\n".join(chunk) + "\n", encoding="utf-8")

    res = run_logpulse("summary", "--strict", "--format", "json", str(f))
    assert res.returncode == 0, res.stderr
    data = json.loads(res.stdout)
    assert data["valid_lines"] == 50000
    assert data["matched_lines"] == 50000
    assert data["malformed_lines"] == 0
    assert data["by_level"]["ERROR"] == 5000
    assert data["by_level"]["INFO"] == 45000
