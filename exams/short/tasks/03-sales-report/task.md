# JSON Sales Report

Implement a program that reads a single JSON document from `stdin`, validates its schema and record fields, and prints a sales summary report to `stdout`.

## Input Format

The entire `stdin` is one JSON document with the following structure:

```json
{
  "currency": "USD",
  "orders": [
    {
      "id": "ORD-1",
      "region": "west",
      "category": "books",
      "unit_price": 12.5,
      "quantity": 2,
      "status": "paid"
    }
  ]
}
```

## Validation Rules

Validate in the exact order below.

### Document-Level Checks (stop immediately on failure)

1. If `stdin` is not valid JSON:
   `ERROR: invalid json`
2. If the root value is not a JSON object:
   `ERROR: root must be an object`
3. If `currency` is missing, not a string, or empty (after trimming whitespace, or empty string `""` — specifically `currency.strip() == ""`):
   `ERROR: invalid field currency`
4. If `orders` is missing or not a JSON array:
   `ERROR: invalid field orders`

### Order-Level Checks (collect all errors across all orders)

Inspect each element at 0-based index `<i>` in `orders` in order. If an element fails, record the error and continue validating remaining fields and orders:

1. If the element is not a JSON object, record:
   `ERROR order <i>: must be an object`
   and skip all field checks for this element.
2. Otherwise, check each field in this exact order:
   - `id`: must exist, be a string, and have non-empty `strip()`. If invalid:
     `ERROR order <i>: invalid id`
     Otherwise, if this exact `id` already appeared in an earlier order's valid `id` field:
     `ERROR order <i>: duplicate id <id>`
   - `region`: must exist, be a string, and have non-empty `strip()`. If invalid:
     `ERROR order <i>: invalid region`
   - `category`: must exist, be a string, and have non-empty `strip()`. If invalid:
     `ERROR order <i>: invalid category`
   - `unit_price`: must exist, be a JSON number (not a boolean), finite, and `>= 0`. If invalid:
     `ERROR order <i>: invalid unit_price`
   - `quantity`: must exist, be a JSON integer (not a boolean and not a floating-point number), and `>= 1`. If invalid:
     `ERROR order <i>: invalid quantity`
   - `status`: must exist, be a string, and be one of `"paid"`, `"refunded"`, or `"cancelled"`. If invalid:
     `ERROR order <i>: invalid status`

If one or more order-level errors were recorded, print all of them (one per line, in the order recorded) and do not print the report.

## Report Format

When all validation succeeds, compute statistics using the exact raw strings of `currency`, `region`, and `category`:

- Order total for an order is `unit_price * quantity`.
- `gross` = sum of order totals over `"paid"` orders.
- `refunded` = sum of order totals over `"refunded"` orders.
- `net` = `gross - refunded`.
- `"cancelled"` orders do not contribute to revenue, region, or category breakdowns.

Format all monetary values and percentages with exactly 2 decimal places (`0.00`).

Print the following lines:

```
TOTAL ORDERS: <total> (paid=<paid_count>, refunded=<refunded_count>, cancelled=<cancelled_count>)
GROSS REVENUE: <currency> <gross>
REFUNDED: <currency> <refunded>
NET REVENUE: <currency> <net>
BY REGION
  <region>: orders=<n> units=<u> revenue=<currency> <rev> avg=<currency> <avg>
BY CATEGORY
  <category>: orders=<n> units=<u> revenue=<currency> <rev> share=<pct>%
```

- Under `BY REGION`: include only regions with at least one `"paid"` order, sorted lexicographically by `<region>`. `avg = rev / n`. If there are no paid orders, print `  (none)`.
- Under `BY CATEGORY`: include only categories with at least one `"paid"` order, sorted by `rev` descending, breaking ties lexicographically by `<category>` ascending. `share = (rev / gross) * 100.0` if `gross > 0` else `0.00`. If there are no paid orders, print `  (none)`.
