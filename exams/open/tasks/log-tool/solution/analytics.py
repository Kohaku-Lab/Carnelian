"""Filtering and analytical aggregations for logpulse."""

from __future__ import annotations

import re
from dataclasses import dataclass
from datetime import datetime, timezone

from parser import LEVEL_ORDER, LogRecord, ScanResult


@dataclass(frozen=True)
class FilterConfig:
    since_ms: int | None = None
    until_ms: int | None = None
    services: frozenset[str] = frozenset()
    min_level: str = "DEBUG"


def filter_records(records: list[LogRecord], cfg: FilterConfig) -> list[LogRecord]:
    min_rank = LEVEL_ORDER[cfg.min_level]
    out: list[LogRecord] = []
    for rec in records:
        if cfg.since_ms is not None and rec.ts_ms < cfg.since_ms:
            continue
        if cfg.until_ms is not None and rec.ts_ms > cfg.until_ms:
            continue
        if cfg.services and rec.service not in cfg.services:
            continue
        if LEVEL_ORDER[rec.level] < min_rank:
            continue
        out.append(rec)
    return out


def _p95(latencies: list[int]) -> int:
    ordered = sorted(latencies)
    n = len(ordered)
    idx = (95 * n + 99) // 100 - 1
    return ordered[idx]


def _avg2(latencies: list[int]) -> float:
    return round(sum(latencies) / len(latencies), 2) if latencies else 0.0


def compute_summary(scan: ScanResult, matched: list[LogRecord]) -> dict:
    by_level = {"DEBUG": 0, "INFO": 0, "WARN": 0, "ERROR": 0}
    by_svc: dict[str, list[LogRecord]] = {}
    for rec in matched:
        by_level[rec.level] += 1
        by_svc.setdefault(rec.service, []).append(rec)

    services: list[dict] = []
    for svc in sorted(by_svc.keys()):
        recs = by_svc[svc]
        lats = [r.latency_ms for r in recs]
        services.append(
            {
                "service": svc,
                "count": len(recs),
                "error_count": sum(1 for r in recs if r.level == "ERROR"),
                "status_5xx": sum(1 for r in recs if 500 <= r.status <= 599),
                "avg_latency_ms": _avg2(lats),
                "p95_latency_ms": _p95(lats),
                "max_latency_ms": max(lats),
            }
        )

    return {
        "command": "summary",
        "files_scanned": scan.files_scanned,
        "valid_lines": scan.valid_lines,
        "matched_lines": len(matched),
        "malformed_lines": scan.malformed_lines,
        "by_level": by_level,
        "services": services,
    }


def compute_errors(matched: list[LogRecord], top_n: int) -> dict:
    error_recs = [r for r in matched if r.level == "ERROR" or r.status >= 500]
    groups: dict[tuple[str, int, str], list[LogRecord]] = {}
    for rec in error_recs:
        key = (rec.service, rec.status, rec.msg)
        groups.setdefault(key, []).append(rec)

    summarized: list[tuple[int, int, str, int, str, dict]] = []
    for (svc, status, msg), recs in groups.items():
        first_rec = min(recs, key=lambda r: r.ts_ms)
        last_rec = max(recs, key=lambda r: r.ts_ms)
        item = {
            "service": svc,
            "status": status,
            "msg": msg,
            "count": len(recs),
            "first_seen": first_rec.ts_utc,
            "last_seen": last_rec.ts_utc,
        }
        summarized.append((-len(recs), -last_rec.ts_ms, svc, status, msg, item))

    summarized.sort(key=lambda t: (t[0], t[1], t[2], t[3], t[4]))
    return {
        "command": "errors",
        "total_error_records": len(error_recs),
        "unique_groups": len(groups),
        "groups": [t[5] for t in summarized[:top_n]],
    }


def _bucket_key(ts_ms: int, bucket_size: str) -> str:
    dt = datetime.fromtimestamp(ts_ms / 1000.0, tz=timezone.utc)
    if bucket_size == "minute":
        return dt.strftime("%Y-%m-%dT%H:%M:00Z")
    if bucket_size == "hour":
        return dt.strftime("%Y-%m-%dT%H:00:00Z")
    return dt.strftime("%Y-%m-%d")


def compute_timeline(matched: list[LogRecord], bucket_size: str) -> dict:
    buckets_map: dict[str, list[LogRecord]] = {}
    for rec in matched:
        key = _bucket_key(rec.ts_ms, bucket_size)
        buckets_map.setdefault(key, []).append(rec)

    buckets: list[dict] = []
    for key in sorted(buckets_map.keys()):
        recs = buckets_map[key]
        lats = [r.latency_ms for r in recs]
        buckets.append(
            {
                "bucket": key,
                "count": len(recs),
                "error_count": sum(1 for r in recs if r.level == "ERROR"),
                "status_5xx": sum(1 for r in recs if 500 <= r.status <= 599),
                "avg_latency_ms": _avg2(lats),
                "max_latency_ms": max(lats),
            }
        )

    return {
        "command": "timeline",
        "bucket_size": bucket_size,
        "buckets": buckets,
    }


def compute_search(
    matched: list[LogRecord],
    pattern: re.Pattern[str],
    user: str | None,
    limit: int,
) -> dict:
    hits = [
        r
        for r in matched
        if (user is None or r.user == user) and pattern.search(r.msg) is not None
    ]
    hits.sort(key=lambda r: (r.ts_ms, r.service, r.req, r.line_no))
    shown = [
        {
            "timestamp": r.ts_utc,
            "level": r.level,
            "service": r.service,
            "req": r.req,
            "user": r.user,
            "status": r.status,
            "latency_ms": r.latency_ms,
            "msg": r.msg,
        }
        for r in hits[:limit]
    ]
    return {
        "command": "search",
        "total_matched": len(hits),
        "records": shown,
    }
