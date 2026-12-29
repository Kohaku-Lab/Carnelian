"""Dates and times give what `datetime` of Python gives."""

import datetime
import re
from pathlib import Path

from programs import lines

DATETIME = """
from std.datetime import (
    Date,
    DateTime,
    DateTimeError,
    TimeDelta,
    from_timestamp,
    parse_date,
    parse_datetime,
    strptime,
)


def main():
    fmt = "%Y-%m-%d %H:%M:%S %f %z %j %y %a %A %b %B %p %I %%"
    # What `%Y` gives for a year before 1000 depends on the system that Python runs on.
    fmt_early = "%m-%d %H:%M:%S %f %z %j %a %A %b %B %p %I %%"
    for y, m, d in DAYS:
        day = Date(y, m, d)
        iso_y, iso_w, iso_wd = day.iso_calendar()
        shifted = day + TimeDelta(days=10, hours=5)
        back = day.earlier(TimeDelta(hours=1))
        print(
            day.isoformat(),
            day.weekday(),
            day.isoweekday(),
            iso_y,
            iso_w,
            iso_wd,
            day.day_of_year(),
            day.to_ordinal(),
            shifted.isoformat(),
            back.isoformat(),
            (shifted - day).days,
            day.strftime(fmt if y >= 1900 else fmt_early),
        )

    for days, secs, us in DELTAS:
        td = TimeDelta(days, secs, us)
        print(
            td.days,
            td.seconds,
            td.microseconds,
            str(td),
            td.total_seconds(),
            str(-td),
            str(td * 3),
            str(td * -2),
        )

    for y, m, d, hh, mm, ss, us, off in MOMENTS:
        offset: int | None = None if off == 9999 else off
        dt = DateTime(y, m, d, hh, mm, ss, us, offset)
        extra = ""
        if offset is not None:
            conv = dt.to_offset(-330)
            back = from_timestamp(dt.timestamp(), offset)
            extra = f"{conv.isoformat()}|{dt.timestamp()}|{back == dt}"
        print(
            dt.isoformat(),
            str(dt),
            (dt + TimeDelta(hours=25, microseconds=7)).isoformat(),
            dt.earlier(TimeDelta(minutes=90)).isoformat(),
            dt.strftime(fmt),
            extra,
        )

    for text in RAW_DATES:
        try:
            print((parse_date(text) or raise).isoformat())
        except DateTimeError:
            print("wrong")

    for text in RAW_DATETIMES:
        try:
            print((parse_datetime(text) or raise).isoformat())
        except DateTimeError:
            print("wrong")

    for text, pattern in FORMATS:
        try:
            print((strptime(text, pattern) or raise).isoformat())
        except DateTimeError:
            print("wrong")
"""


def test_dates_and_times_match_python(folder: Path):
    dates = [
        (1, 1, 1),
        (5, 3, 4),
        (1900, 2, 28),
        (1970, 1, 1),
        (2000, 2, 29),
        (2019, 12, 30),
        (2020, 12, 31),
        (2021, 1, 1),
        (2021, 1, 4),
        (2023, 3, 1),
        (2024, 2, 29),
        (2024, 12, 31),
        (9999, 12, 20),
    ]
    deltas = [
        (0, 0, 0),
        (1, 0, 0),
        (-1, 0, 0),
        (2, 3661, 5),
        (-2, 0, 0),
        (0, -1, 0),
        (0, 0, -1),
        (-1, 86399, 999999),
        (10, 43200, 123456),
    ]
    datetimes = [
        (2024, 1, 2, 0, 5, 9, 42, 9999),
        (2024, 1, 2, 12, 0, 0, 0, 9999),
        (2024, 1, 2, 13, 30, 45, 500000, 0),
        (2023, 12, 31, 23, 30, 0, 0, 480),
        (1969, 12, 31, 23, 59, 59, 500000, 0),
        (2024, 6, 15, 8, 15, 30, 1, -330),
        (1970, 1, 1, 0, 0, 0, 0, 0),
    ]
    iso_dates = [
        "2024-02-29",
        "20240229",
        "2024-W01-1",
        "2024W011",
        "2019-W01",
        "2020W53",
        "2020-W53-7",
        "0001-01-01",
        "9999-12-31",
        "2024-02-30",
        "2023-02-29",
        "2024-W53-1",
        "2024-W01-0",
        "2024-2-9",
        "2024-w01-1",
        "2024W01-1",
        "2024-001",
        "",
    ]
    iso_datetimes = [
        "2024-01-02",
        "20240102",
        "2024-W01-2",
        "2024W012",
        "2024-W01T16:20",
        "2024W01T16",
        "2024-01-02T03",
        "2024-01-02T03:04",
        "2024-01-02 03:04:05",
        "2024-01-02_03:04:05",
        "2024-01-02T030405",
        "2024-01-02T03:04:05.1",
        "2024-01-02T03:04:05.123456789",
        "2024-01-02T03:04:05,5",
        "2024-01-02T03:04:05Z",
        "2024-01-02T03:04:05+08",
        "2024-01-02T03:04:05+08:30",
        "2024-01-02T03:04:05+0830",
        "2024-01-02T03:04:05-05:00",
        "2024-01-02T03:04:05-00:00",
        "2024-01-02T03:04:05+08:30:00",
        "2024-01-02T03:04:05z",
        "2024-01-02T24:00:00",
        "2024-01-02T03:04:05+24:00",
        "2024-01-02T03:04:05.",
        "2024-01-02T0304:05",
        "2024-01-02Z",
    ]
    strptime_cases = [
        ("2024-01-02", "%Y-%m-%d"),
        ("2024-1-2", "%Y-%m-%d"),
        ("68-01-01", "%y-%m-%d"),
        ("69-01-01", "%y-%m-%d"),
        ("2024 060", "%Y %j"),
        ("2024-01-12 060", "%Y-%m-%d %j"),
        ("2024- 2", "%Y-%d"),
        ("2024- 02", "%Y-%d"),
        ("2024t01", "%YT%m"),
        ("202412", "%Y%m%d"),
        ("0100 +012300.000", "%H%M %z"),
        ("2024-2023", "%Y-%Y"),
        ("2024-01-02 12:30 AM", "%Y-%m-%d %I:%M %p"),
        ("2024-01-02 12:30 PM", "%Y-%m-%d %I:%M %p"),
        ("2024-01-02 01:30 pm", "%Y-%m-%d %I:%M %p"),
        ("2024-01-02 10:20:30.5", "%Y-%m-%d %H:%M:%S.%f"),
        ("2024-01-02 10:20:30.005", "%Y-%m-%d %H:%M:%S.%f"),
        ("2024-01-02 +0800", "%Y-%m-%d %z"),
        ("2024-01-02 +08:30", "%Y-%m-%d %z"),
        ("2024-01-02 Z", "%Y-%m-%d %z"),
        ("Tue Jan 02 2024", "%a %b %d %Y"),
        ("tuesday january 2 2024", "%A %B %d %Y"),
        ("100% 2024", "100%% %Y"),
        ("2024\t  01", "%Y %m"),
        ("14:30", "%H:%M"),
        ("20240102030405", "%Y%m%d%H%M%S"),
        ("2024-01-02 13:30 PM", "%Y-%m-%d %I:%M %p"),
        ("2024-01-02 10:20:30.1234567", "%Y-%m-%d %H:%M:%S.%f"),
        ("2024-01-02 z", "%Y-%m-%d %z"),
        ("2023-02-29", "%Y-%m-%d"),
        ("1-01-01", "%Y-%m-%d"),
    ]

    fmt = "%Y-%m-%d %H:%M:%S %f %z %j %y %a %A %b %B %p %I %%"
    # What `%Y` gives for a year before 1000 depends on the system that Python runs on.
    fmt_early = "%m-%d %H:%M:%S %f %z %j %a %A %b %B %p %I %%"
    wanted = []
    for y, m, d in dates:
        day = datetime.date(y, m, d)
        iso = day.isocalendar()
        shifted = day + datetime.timedelta(days=10, hours=5)
        back = day - datetime.timedelta(hours=1)
        parts = [
            day.isoformat(),
            day.weekday(),
            day.isoweekday(),
            iso.year,
            iso.week,
            iso.weekday,
            day.timetuple().tm_yday,
            day.toordinal(),
            shifted.isoformat(),
            back.isoformat(),
            (shifted - day).days,
            day.strftime(fmt if y >= 1900 else fmt_early),
        ]
        wanted.append(" ".join(map(str, parts)))

    for days, secs, us in deltas:
        td = datetime.timedelta(days=days, seconds=secs, microseconds=us)
        parts = [td.days, td.seconds, td.microseconds, str(td), td.total_seconds()]
        wanted.append(" ".join(map(str, [*parts, str(-td), str(td * 3), str(td * -2)])))

    for y, m, d, hh, mm, ss, us, off in datetimes:
        tz = None if off == 9999 else datetime.timezone(datetime.timedelta(minutes=off))
        dt = datetime.datetime(y, m, d, hh, mm, ss, us, tzinfo=tz)
        extra = ""
        if tz is not None:
            conv = dt.astimezone(datetime.timezone(datetime.timedelta(minutes=-330)))
            back = datetime.datetime.fromtimestamp(dt.timestamp(), tz)
            extra = f"{conv.isoformat()}|{dt.timestamp()}|{back == dt}"
        parts = [
            dt.isoformat(),
            str(dt),
            (dt + datetime.timedelta(hours=25, microseconds=7)).isoformat(),
            (dt - datetime.timedelta(minutes=90)).isoformat(),
            dt.strftime(fmt),
            extra,
        ]
        wanted.append(" ".join(parts))

    for text in iso_dates:
        try:
            wanted.append(datetime.date.fromisoformat(text).isoformat())
        except ValueError:
            wanted.append("wrong")

    for text in iso_datetimes:
        try:
            wanted.append(datetime.datetime.fromisoformat(text).isoformat())
        except ValueError:
            wanted.append("wrong")

    for text, pattern in strptime_cases:
        try:
            wanted.append(datetime.datetime.strptime(text, pattern).isoformat())
        except (ValueError, re.error):
            wanted.append("wrong")

    assert (
        lines(
            folder,
            DATETIME,
            days=dates,
            deltas=deltas,
            moments=datetimes,
            raw_dates=iso_dates,
            raw_datetimes=iso_datetimes,
            formats=strptime_cases,
        )
        == wanted
    )
