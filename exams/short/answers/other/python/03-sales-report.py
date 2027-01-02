import json
import math
import sys
from collections import Counter, defaultdict
from dataclasses import dataclass
from enum import StrEnum
from typing import Never, TypeGuard


class Status(StrEnum):
    PAID = "paid"
    REFUNDED = "refunded"
    CANCELLED = "cancelled"


@dataclass(frozen=True, slots=True)
class Order:
    region: str
    category: str
    quantity: int
    total: float
    status: Status


@dataclass(slots=True)
class Sales:
    orders: int = 0
    units: int = 0
    revenue: float = 0.0

    def add(self, order: Order) -> None:
        self.orders += 1
        self.units += order.quantity
        self.revenue += order.total

    def describe(self, currency: str) -> str:
        return f"orders={self.orders} units={self.units} revenue={currency} {self.revenue:.2f}"


def nonempty(value: object) -> TypeGuard[str]:
    return isinstance(value, str) and bool(value.strip())


def valid_price(value: object) -> bool:
    if type(value) is int:
        return value >= 0
    return isinstance(value, float) and math.isfinite(value) and value >= 0


def validate(records: list[object]) -> tuple[list[Order], list[str]]:
    seen: set[str] = set()
    orders: list[Order] = []
    errors: list[str] = []
    for index, row in enumerate(records):
        prefix = f"ERROR order {index}: "
        if not isinstance(row, dict):
            errors.append(prefix + "must be an object")
            continue
        before = len(errors)
        key = row.get("id")
        if not nonempty(key):
            errors.append(prefix + "invalid id")
        elif key in seen:
            errors.append(prefix + f"duplicate id {key}")
        else:
            seen.add(key)
        for name in ("region", "category"):
            if not nonempty(row.get(name)):
                errors.append(prefix + f"invalid {name}")
        price = row.get("unit_price")
        if not valid_price(price):
            errors.append(prefix + "invalid unit_price")
        quantity = row.get("quantity")
        if type(quantity) is not int or quantity < 1:
            errors.append(prefix + "invalid quantity")
        status = row.get("status")
        if not isinstance(status, str) or status not in Status:
            errors.append(prefix + "invalid status")
        if len(errors) == before:
            orders.append(
                Order(row["region"], row["category"], quantity, price * quantity, Status(status))
            )
    return orders, errors


def report(currency: str, orders: list[Order]) -> None:
    counts: Counter[Status] = Counter()
    regions: defaultdict[str, Sales] = defaultdict(Sales)
    categories: defaultdict[str, Sales] = defaultdict(Sales)
    gross = refunded = 0.0
    for order in orders:
        counts[order.status] += 1
        if order.status == Status.PAID:
            gross += order.total
            regions[order.region].add(order)
            categories[order.category].add(order)
        elif order.status == Status.REFUNDED:
            refunded += order.total

    print(
        f"TOTAL ORDERS: {len(orders)} (paid={counts[Status.PAID]}, "
        f"refunded={counts[Status.REFUNDED]}, cancelled={counts[Status.CANCELLED]})"
    )
    print(f"GROSS REVENUE: {currency} {gross:.2f}")
    print(f"REFUNDED: {currency} {refunded:.2f}")
    print(f"NET REVENUE: {currency} {gross - refunded:.2f}")
    print("BY REGION")
    if not regions:
        print("  (none)")
    for name, sales in sorted(regions.items()):
        avg = sales.revenue / sales.orders
        print(f"  {name}: {sales.describe(currency)} avg={currency} {avg:.2f}")
    print("BY CATEGORY")
    if not categories:
        print("  (none)")
    for name in sorted(categories, key=lambda k: (-categories[k].revenue, k)):
        sales = categories[name]
        share = sales.revenue / gross * 100 if gross else 0.0
        print(f"  {name}: {sales.describe(currency)} share={share:.2f}%")


def reject_constant(text: str) -> Never:
    raise ValueError(text)


def main() -> None:
    sys.stdin.reconfigure(encoding="utf-8")
    sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    try:
        document = json.load(sys.stdin, parse_constant=reject_constant)
    except ValueError:
        print("ERROR: invalid json")
        return
    if not isinstance(document, dict):
        print("ERROR: root must be an object")
        return
    currency = document.get("currency")
    if not nonempty(currency):
        print("ERROR: invalid field currency")
        return
    records = document.get("orders")
    if not isinstance(records, list):
        print("ERROR: invalid field orders")
        return
    orders, errors = validate(records)
    if errors:
        print("\n".join(errors))
    else:
        report(currency, orders)


if __name__ == "__main__":
    main()
