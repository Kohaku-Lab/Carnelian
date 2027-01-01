# Time

## `std.time`

`seconds(0.25)` gives the same duration as `milliseconds(250)`. To time work, save `start = Instant()` and read
`start.elapsed().total_seconds()` afterwards.

| Name | What it does |
|---|---|
| `Instant()` | reads a monotonic clock; `elapsed()` and `duration_since(earlier)` give a `Duration` |
| `seconds(value)` | a duration rounded to the nearest nanosecond |
| `milliseconds(value)`, `microseconds(value)`, `nanoseconds(value)` | a duration from an integer count |
| `Duration(nanos)` | a non-negative span; supports `+`, `-`, `<`, `<=`, `==` and `is_zero()`, and prints as `1.5ms` |
| `total_seconds()` | seconds including the fraction |
| `whole_seconds()`, `whole_milliseconds()`, `whole_microseconds()`, `whole_nanoseconds()` | whole units, dropping any fraction |
| `saturating_sub(other)` | subtracts `other`, giving `Duration(0)` where `-` would go negative and stop |
| `sleep(value)`, `sleep_duration(duration)` | waits for a number of seconds or a duration |
| `unix_timestamp()`, `unix_timestamp_millis()`, `unix_timestamp_float()` | whole seconds, milliseconds or fractional seconds since 1970-01-01 UTC |

## `std.datetime`

`today_utc()` gives today's date in UTC. For tomorrow, use `today_utc() + TimeDelta(days=1)`.

| Name | What it does |
|---|---|
| `Date(year, month, day)` | a calendar day in years 1 to 9999 |
| `from_ordinal(ordinal)`, `from_iso_calendar(year, week, weekday)` | a date from an ordinal or ISO week date |
| `DateTime(year, month, day, hour=0, minute=0, second=0, microsecond=0, offset_minutes=None)` | a date and time with an optional UTC offset |
| `now_utc()`, `from_timestamp(seconds, offset_minutes=0)` | a `DateTime` from the clock or a Unix timestamp |
| `TimeDelta(days=0, seconds=0, microseconds=0, milliseconds=0, minutes=0, hours=0, weeks=0)` | a signed span with `total_seconds()` and `abs()` |
| `replace_offset(offset_minutes)` | keeps the clock reading: `12:00+00:00` with `480` becomes `12:00+08:00` |
| `to_offset(offset_minutes)` | keeps the instant: `12:00+00:00` with `480` becomes `20:00+08:00` |
| `parse_date(text)`, `parse_datetime(text)` | reads ISO 8601 as `fromisoformat` of Python 3.13 takes it (with offset minutes in `00`–`59`), or raises `DateTimeError` |
| `strptime(text, format)` | reads a `DateTime` using `%Y %m %d %H %M %S %f %z %j %y %a %A %b %B %p %I %%`, or raises `DateTimeError` |
| `DateTimeError` | a text that is not a valid date, time, offset, or format |

Both types are dict keys and support `weekday()`, `isoweekday()`, `iso_calendar()`, `day_of_year()`, `isoformat()`,
`strftime(format)` and `replace(year=..., month=..., day=...)`. `Date` adds `to_ordinal()`. `DateTime` adds `date()`,
`timestamp()` and a separator for `isoformat(sep="T")`. Offsets are fixed minutes, not named time zones.
Comparing or subtracting two times requires both to have an offset or both to omit it. `timestamp()` and `to_offset`
need an offset.

Subtract two dates or two datetimes for a `TimeDelta`. `+` shifts forward and `earlier(delta)` shifts backward.
A date uses the whole days of the span: `Date(2024, 1, 2).earlier(TimeDelta(hours=1))` stays on January 2,
while adding `-TimeDelta(hours=1)` uses the normalized day count of `-1` and gives January 1.

---

[The standard library: all pages](README.md)
