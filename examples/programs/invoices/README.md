# Invoices

Calculates exact client invoices, volume discounts, and line-item taxes from a CSV table without floating-point
rounding drift. All of it is Carnelian, using `std.decimal`, `std.csv`, `std.seq`, and `std.cli`.

- `items.crn` reads CSV rows with `std.csv.parse_dicts` and validates quantities, unit prices, and tax percentages into
  exact `Decimal` values, reporting row and column on bad input.
- `billing.crn` groups line items per client, applies a volume discount when `subtotal >= discount_at`, rounds to exact
  cents with `ROUND_HALF_EVEN` or `ROUND_HALF_UP`, and formats either an aligned table or a summary CSV via
  `std.csv.write_dicts`.
- `main.crn` provides command-line options (`--client`, `--discount-at`, `--discount-pct`, `--half-up`, `--csv`) and
  runs a sample batch when called without arguments.

```sh
carnelian run examples/programs/invoices/main.crn
```

Pass a CSV file behind the program to bill your own table:

```sh
carnelian run examples/programs/invoices/main.crn march.csv --half-up --csv
```
