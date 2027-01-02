"""JSON and plain-text output formatters for logpulse."""

from __future__ import annotations

import json

from parser import escape_msg


def format_output(data: dict, fmt: str) -> str:
    if fmt == "json":
        return json.dumps(data, indent=2, ensure_ascii=False)
    cmd = data["command"]
    if cmd == "summary":
        return _format_summary_text(data)
    if cmd == "errors":
        return _format_errors_text(data)
    if cmd == "timeline":
        return _format_timeline_text(data)
    if cmd == "search":
        return _format_search_text(data)
    raise ValueError(f"unknown command: {cmd}")


def _format_summary_text(data: dict) -> str:
    lvl = data["by_level"]
    lines = [
        "SUMMARY",
        f"files_scanned: {data['files_scanned']}",
        f"valid_lines: {data['valid_lines']}",
        f"matched_lines: {data['matched_lines']}",
        f"malformed_lines: {data['malformed_lines']}",
        f"levels: DEBUG={lvl['DEBUG']} INFO={lvl['INFO']} WARN={lvl['WARN']} ERROR={lvl['ERROR']}",
        "services:",
    ]
    if not data["services"]:
        lines.append("  (none)")
    else:
        for s in data["services"]:
            lines.append(
                f"  {s['service']} count={s['count']} error={s['error_count']} "
                f"s5xx={s['status_5xx']} avg={s['avg_latency_ms']:.2f}ms "
                f"p95={s['p95_latency_ms']}ms max={s['max_latency_ms']}ms"
            )
    return "\n".join(lines)


def _format_errors_text(data: dict) -> str:
    lines = [f"ERRORS (total={data['total_error_records']} unique={data['unique_groups']})"]
    if not data["groups"]:
        lines.append("(none)")
    else:
        for idx, g in enumerate(data["groups"], start=1):
            lines.append(
                f"{idx}. count={g['count']} service={g['service']} status={g['status']} "
                f"first={g['first_seen']} last={g['last_seen']} msg=\"{escape_msg(g['msg'])}\""
            )
    return "\n".join(lines)


def _format_timeline_text(data: dict) -> str:
    lines = [f"TIMELINE (bucket={data['bucket_size']})"]
    if not data["buckets"]:
        lines.append("(none)")
    else:
        for b in data["buckets"]:
            lines.append(
                f"{b['bucket']} count={b['count']} error={b['error_count']} "
                f"s5xx={b['status_5xx']} avg={b['avg_latency_ms']:.2f}ms max={b['max_latency_ms']}ms"
            )
    return "\n".join(lines)


def _format_search_text(data: dict) -> str:
    recs = data["records"]
    lines = [f"SEARCH (matched={data['total_matched']} shown={len(recs)})"]
    if not recs:
        lines.append("(none)")
    else:
        for r in recs:
            lines.append(
                f"{r['timestamp']} [{r['level']}] {r['service']} req={r['req']} "
                f"user={r['user']} status={r['status']} latency={r['latency_ms']}ms "
                f'msg="{escape_msg(r["msg"])}"'
            )
    return "\n".join(lines)
