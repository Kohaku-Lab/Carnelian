"""CLI entry point for logpulse."""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

# Allow running directly as `python path/to/logpulse.py` from any working directory.
sys.path.insert(0, str(Path(__file__).resolve().parent))

from analytics import (  # noqa: E402
    FilterConfig,
    compute_errors,
    compute_search,
    compute_summary,
    compute_timeline,
    filter_records,
)
from formatters import format_output  # noqa: E402
from parser import LEVEL_ORDER, parse_rfc3339_ms, scan_logs  # noqa: E402


class UsageError(Exception):
    """Raised on invalid CLI arguments (exit code 2)."""


class StrictArgumentParser(argparse.ArgumentParser):
    def error(self, message: str) -> None:
        raise UsageError(message)


def _add_shared_args(sub: argparse.ArgumentParser) -> None:
    sub.add_argument("--format", dest="fmt", default="text", help="Output format: text or json")
    sub.add_argument("--since", default=None, help="Inclusive start timestamp (RFC3339)")
    sub.add_argument("--until", default=None, help="Inclusive end timestamp (RFC3339)")
    sub.add_argument("--service", action="append", default=[], help="Filter by service (repeatable)")
    sub.add_argument("--min-level", default="DEBUG", help="Minimum log level")
    sub.add_argument("--strict", action="store_true", help="Fail with exit 3 if any malformed lines exist")
    sub.add_argument("paths", nargs="+", help="Log files or directories")


def build_parser() -> StrictArgumentParser:
    root = StrictArgumentParser(prog="logpulse", add_help=True)
    subs = root.add_subparsers(dest="subcommand")

    p_summary = subs.add_parser("summary")
    _add_shared_args(p_summary)

    p_errors = subs.add_parser("errors")
    p_errors.add_argument("--top", type=int, default=10)
    _add_shared_args(p_errors)

    p_timeline = subs.add_parser("timeline")
    p_timeline.add_argument("--bucket", default="hour")
    _add_shared_args(p_timeline)

    p_search = subs.add_parser("search")
    p_search.add_argument("--pattern", required=True)
    p_search.add_argument("--user", default=None)
    p_search.add_argument("--limit", type=int, default=50)
    _add_shared_args(p_search)

    return root


def run_cli(argv: list[str]) -> int:
    parser = build_parser()
    try:
        args = parser.parse_args(argv)
    except UsageError as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 2

    if not args.subcommand:
        print("error: missing subcommand (expected summary, errors, timeline, or search)", file=sys.stderr)
        return 2

    if args.fmt not in ("text", "json"):
        print(f"error: invalid --format: {args.fmt!r} (expected text or json)", file=sys.stderr)
        return 2

    if args.min_level not in LEVEL_ORDER:
        print(f"error: invalid --min-level: {args.min_level!r}", file=sys.stderr)
        return 2

    since_ms: int | None = None
    if args.since is not None:
        parsed = parse_rfc3339_ms(args.since)
        if parsed is None:
            print(f"error: invalid --since timestamp: {args.since!r}", file=sys.stderr)
            return 2
        since_ms = parsed[0]

    until_ms: int | None = None
    if args.until is not None:
        parsed = parse_rfc3339_ms(args.until)
        if parsed is None:
            print(f"error: invalid --until timestamp: {args.until!r}", file=sys.stderr)
            return 2
        until_ms = parsed[0]

    compiled_pattern: re.Pattern[str] | None = None
    if args.subcommand == "errors" and args.top <= 0:
        print("error: --top must be a positive integer", file=sys.stderr)
        return 2
    if args.subcommand == "timeline" and args.bucket not in ("minute", "hour", "day"):
        print(f"error: invalid --bucket: {args.bucket!r}", file=sys.stderr)
        return 2
    if args.subcommand == "search":
        if args.limit <= 0:
            print("error: --limit must be a positive integer", file=sys.stderr)
            return 2
        try:
            compiled_pattern = re.compile(args.pattern)
        except re.error as exc:
            print(f"error: invalid --pattern regex: {exc}", file=sys.stderr)
            return 2

    try:
        scan = scan_logs(args.paths)
    except OSError as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 1

    if args.strict and scan.malformed_lines > 0:
        print(
            f"error: strict mode failed with {scan.malformed_lines} malformed line(s) "
            f"(first at {scan.first_malformed})",
            file=sys.stderr,
        )
        return 3

    cfg = FilterConfig(
        since_ms=since_ms,
        until_ms=until_ms,
        services=frozenset(args.service),
        min_level=args.min_level,
    )
    matched = filter_records(scan.records, cfg)

    if args.subcommand == "summary":
        report = compute_summary(scan, matched)
    elif args.subcommand == "errors":
        report = compute_errors(matched, args.top)
    elif args.subcommand == "timeline":
        report = compute_timeline(matched, args.bucket)
    else:
        assert compiled_pattern is not None
        report = compute_search(matched, compiled_pattern, args.user, args.limit)

    print(format_output(report, args.fmt))
    return 0


if __name__ == "__main__":
    raise SystemExit(run_cli(sys.argv[1:]))
