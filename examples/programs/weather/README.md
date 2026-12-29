# Weather

Reads a table of measurements, and writes a small chart or JSON. It takes arguments like other programs of the command
line. All of it is Carnelian, with modules of the [standard library](../../../docs/library/README.md) and nothing else.

- `days.crn` turns CSV into days. A field without a number is an error that knows its date and its column, and rain that
  nobody measured is `None`.
- `report.crn` puts the days of a town together with `grouped`, and writes the result as bars or as `Json`.
- `main.crn` says which arguments there are. What can go wrong are four errors with an `except` for each, and the user gets
  one line about it.

```sh
carnelian run examples/programs/weather/main.crn
```

Without arguments it shows a few calls with a sample. What stands behind the file goes to the program:

```sh
carnelian run examples/programs/weather/main.crn table.csv --town Oslo --json
```
