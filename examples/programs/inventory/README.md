# Inventory

A shop that sells, fills up what is low, and reduces prices.

- `mutable self` marks the methods that change the shop, and `mutable items` a function that changes what
  it is given. Whoever reads only the first lines knows what can change.
- `item: own Item` says that the shop keeps the item. It changes the cost, never the result.
- `tags: list[str] = []` gives each item a list of its own.
