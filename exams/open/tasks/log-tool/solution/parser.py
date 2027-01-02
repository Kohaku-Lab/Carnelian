"""Log file discovery, byte-safe line reading, RFC3339 timestamp & log line parser."""

from __future__ import annotations

import re
from dataclasses import dataclass
from datetime import datetime, timedelta, timezone
from pathlib import Path

LEVEL_ORDER: dict[str, int] = {"DEBUG": 0, "INFO": 1, "WARN": 2, "ERROR": 3}

LINE_RE = re.compile(
    r"^(?P<ts>\S+) "
    r"\[(?P<level>DEBUG|INFO|WARN|ERROR)\] "
    r"(?P<service>[a-z0-9][a-z0-9_-]*) "
    r"req=(?P<req>[A-Za-z0-9_-]+) "
    r"user=(?P<user>\S+) "
    r"status=(?P<status>[0-9]{3}) "
    r"latency=(?P<latency>[0-9]+)ms "
    r'msg="(?P<msg>(?:\\["\\]|[^"\\])*)"$'
)

TS_RE = re.compile(
    r"^(?P<year>\d{4})-(?P<month>\d{2})-(?P<day>\d{2})"
    r"[Tt]"
    r"(?P<hour>\d{2}):(?P<minute>\d{2}):(?P<second>\d{2})"
    r"(?:\.(?P<frac>\d+))?"
    r"(?P<tz>[Zz]|[+-]\d{2}:\d{2})$"
)


@dataclass(frozen=True)
class LogRecord:
    ts_ms: int
    ts_utc: str
    level: str
    service: str
    req: str
    user: str
    status: int
    latency_ms: int
    msg: str
    line_no: int


@dataclass
class ScanResult:
    files_scanned: int
    valid_lines: int
    malformed_lines: int
    first_malformed: str | None
    records: list[LogRecord]


def parse_rfc3339_ms(raw: str) -> tuple[int, str] | None:
    """Parse strict RFC3339 timestamp with timezone -> (epoch_ms, canonical UTC string)."""
    m = TS_RE.match(raw)
    if not m:
        return None
    year = int(m.group("year"))
    month = int(m.group("month"))
    day = int(m.group("day"))
    hour = int(m.group("hour"))
    minute = int(m.group("minute"))
    second = int(m.group("second"))
    frac = m.group("frac") or ""
    ms = int((frac + "000")[:3]) if frac else 0

    tz_str = m.group("tz")
    if tz_str in ("Z", "z"):
        tz = timezone.utc
    else:
        sign = 1 if tz_str[0] == "+" else -1
        tz_h = int(tz_str[1:3])
        tz_m = int(tz_str[4:6])
        if tz_h > 23 or tz_m > 59:
            return None
        tz = timezone(timedelta(minutes=sign * (tz_h * 60 + tz_m)))

    try:
        dt = datetime(year, month, day, hour, minute, second, ms * 1000, tzinfo=tz)
    except ValueError:
        return None

    dt_utc = dt.astimezone(timezone.utc)
    epoch_sec = int(dt_utc.timestamp())
    # Exact integer milliseconds from epoch (handles pre-1970 too if ever needed).
    delta = dt_utc - datetime(1970, 1, 1, tzinfo=timezone.utc)
    ts_ms = (delta.days * 86400 + delta.seconds) * 1000 + delta.microseconds // 1000
    _ = epoch_sec
    ts_utc = dt_utc.strftime("%Y-%m-%dT%H:%M:%S") + f".{dt_utc.microsecond // 1000:03d}Z"
    return ts_ms, ts_utc


def unescape_msg(raw: str) -> str:
    out: list[str] = []
    i = 0
    n = len(raw)
    while i < n:
        ch = raw[i]
        if ch == "\\" and i + 1 < n:
            out.append(raw[i + 1])
            i += 2
        else:
            out.append(ch)
            i += 1
    return "".join(out)


def escape_msg(msg: str) -> str:
    return msg.replace("\\", "\\\\").replace('"', '\\"')


def discover_files(paths: list[str]) -> list[Path]:
    """Expand files and directories (recursively *.log). Raises OSError on invalid path."""
    files: list[Path] = []
    for raw in paths:
        p = Path(raw)
        if not p.exists():
            raise FileNotFoundError(f"path not found: {raw}")
        if p.is_dir():
            found = sorted(
                (child for child in p.rglob("*.log") if child.is_file()),
                key=lambda c: c.as_posix(),
            )
            files.extend(found)
        elif p.is_file():
            files.append(p)
        else:
            raise OSError(f"unsupported path: {raw}")
    return files


def parse_line(raw_line: bytes, line_no: int) -> LogRecord | None:
    """Return LogRecord if valid, None if malformed. Caller skips blank/comment lines."""
    try:
        text = raw_line.decode("utf-8")
    except UnicodeDecodeError:
        return None
    m = LINE_RE.match(text)
    if not m:
        return None
    parsed_ts = parse_rfc3339_ms(m.group("ts"))
    if parsed_ts is None:
        return None
    status = int(m.group("status"))
    latency = int(m.group("latency"))
    if not (100 <= status <= 599) or not (0 <= latency <= 3_600_000):
        return None
    ts_ms, ts_utc = parsed_ts
    return LogRecord(
        ts_ms=ts_ms,
        ts_utc=ts_utc,
        level=m.group("level"),
        service=m.group("service"),
        req=m.group("req"),
        user=m.group("user"),
        status=status,
        latency_ms=latency,
        msg=unescape_msg(m.group("msg")),
        line_no=line_no,
    )


def scan_logs(paths: list[str]) -> ScanResult:
    files = discover_files(paths)
    records: list[LogRecord] = []
    valid_lines = 0
    malformed_lines = 0
    first_malformed: str | None = None

    for path in files:
        data = path.read_bytes()
        raw_lines = data.split(b"\n")
        # If file ends with '\n', the trailing empty slice is not an extra line.
        if raw_lines and raw_lines[-1] == b"":
            raw_lines = raw_lines[:-1]
        for idx, raw in enumerate(raw_lines, start=1):
            if raw.endswith(b"\r"):
                raw = raw[:-1]
            stripped = raw.strip()
            if not stripped or stripped.startswith(b"#"):
                continue
            rec = parse_line(raw, idx)
            if rec is None:
                malformed_lines += 1
                if first_malformed is None:
                    first_malformed = f"{path.as_posix()}:{idx}"
            else:
                valid_lines += 1
                records.append(rec)

    return ScanResult(
        files_scanned=len(files),
        valid_lines=valid_lines,
        malformed_lines=malformed_lines,
        first_malformed=first_malformed,
        records=records,
    )
