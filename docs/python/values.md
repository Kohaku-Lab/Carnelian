# Standard values and unions

Pass a `datetime.date` for `Date`, a `datetime.datetime` for `DateTime`, and a
`datetime.timedelta` for `TimeDelta`. Use the exact Python classes. A timestamp is never silently
truncated to a date. A naive timestamp stays naive. An aware timestamp keeps its local time,
microseconds and UTC offset at that instant, not a time zone's changing rules or `fold`. The offset
must be a whole number of minutes. Durations keep their full range, including negative microseconds.

`Decimal` accepts a finite `decimal.Decimal`, not an integer, float or string. It keeps the sign
and representable trailing zeros. `Uuid` takes and returns `uuid.UUID`. Subclasses of these Python
classes are not accepted.

`Json` takes and returns `None`, `bool`, a signed 64-bit integer, a finite `float`, `str`, a list
of JSON values or a dict from strings to JSON values. Use these exact built-in types, not subclasses.
Each conversion makes a separate copy. Within one JSON value, repeated references to the same list
or dict share one copy, even at different depths. Every path is limited to 64 containers.
Cycles and non-string keys are errors. In `Json | None`, Python `None` means an
absent value on input. On output, both absence and `Json.Null` are `None`.

An `int | str` argument accepts a Python integer or string. The Python type selects the member
before conversion: `True`, `1` and `1.0` remain distinct in `bool | int | float`. An out-of-range
integer raises `OverflowError` rather than becoming a float. When two members can represent the
same Python value, as in `int | bigint` or `Json | str`, export separate functions instead.
Do not combine numeric alternatives in a dict key or set item: Python treats `1` and `True` as the same key.

---

[For Python: all pages](README.md)
