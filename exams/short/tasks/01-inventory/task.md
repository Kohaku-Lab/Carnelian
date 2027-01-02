# Warehouse Inventory Manager

Implement a command-line warehouse inventory manager that reads commands from standard input (`stdin`) and writes query results and error messages to standard output (`stdout`).

## Domain Model

The warehouse tracks stock-keeping units (SKUs). Each registered SKU has:

- `sku`: a non-empty string with no whitespace.
- `stock`: total units physically on hand (64-bit integer, `>= 0`).
- `reserved`: units currently reserved for pending shipments (64-bit integer, `0 <= reserved <= stock`).
- `available`: derived value equal to `stock - reserved`.
- `threshold`: low-stock reorder threshold (64-bit integer, `>= 0`).

Initially, the warehouse has no SKUs.

## Input Format

- Input is UTF-8 text separated by `\n`.
- Physical line numbers are 1-based.
- Lines that are empty or contain only whitespace, and lines whose first non-whitespace character is `#`, are ignored.
- All other lines are split on ASCII whitespace into a command name followed by arguments.

## Commands

Mutation commands produce no output when they succeed. Query commands print to `stdout`. Any failed command leaves warehouse state unchanged and prints an error line, then processing continues with the next line.

1. `ADD <sku> <stock> <threshold>`
   - Registers a new SKU with `stock >= 0`, `threshold >= 0`, and `reserved = 0`.
2. `RESTOCK <sku> <qty>`
   - Adds `qty` (`qty > 0`) to `stock`.
3. `RESERVE <sku> <qty>`
   - Adds `qty` (`qty > 0`) to `reserved`. Requires `available >= qty`.
4. `RELEASE <sku> <qty>`
   - Subtracts `qty` (`qty > 0`) from `reserved`. Requires `reserved >= qty`.
5. `SHIP <sku> <qty>`
   - Subtracts `qty` (`qty > 0`) from both `stock` and `reserved`. Requires `reserved >= qty`.
6. `STATUS <sku>`
   - Prints one line:
     `<sku>: stock=<stock> reserved=<reserved> available=<available> threshold=<threshold>`
7. `LOW`
   - Finds all SKUs where `available <= threshold`, sorted lexicographically by `sku`.
   - If none exist, prints:
     `LOW NONE`
   - Otherwise, prints one line per SKU:
     `LOW <sku> available=<available> threshold=<threshold>`
8. `SUMMARY`
   - Prints one line summing across all registered SKUs:
     `SUMMARY skus=<count> stock=<sum_stock> reserved=<sum_reserved> available=<sum_available>`

## Error Handling

Validate each non-ignored line in the following order and report the first error found, where `<L>` is the 1-based line number:

1. Unknown command name:
   `ERROR line <L>: unknown command <cmd>`
2. Wrong number of arguments for the command:
   `ERROR line <L>: invalid arguments for <cmd>`
3. Any numeric argument cannot be parsed as a base-10 integer:
   `ERROR line <L>: invalid integer`
4. Numeric range violation (`stock < 0` or `threshold < 0` for `ADD`; `qty <= 0` for `RESTOCK`, `RESERVE`, `RELEASE`, `SHIP`):
   `ERROR line <L>: invalid quantity`
5. SKU existence violation:
   - `ADD` when `<sku>` already exists: `ERROR line <L>: duplicate sku <sku>`
   - `RESTOCK`, `RESERVE`, `RELEASE`, `SHIP`, or `STATUS` when `<sku>` does not exist: `ERROR line <L>: unknown sku <sku>`
6. Capacity violation:
   - `RESERVE` when `available < qty`: `ERROR line <L>: insufficient available for <sku>`
   - `RELEASE` or `SHIP` when `reserved < qty`: `ERROR line <L>: insufficient reserved for <sku>`

All integer values fit within signed 64-bit integers.
