import json
import math
import sys

VALID_STATUSES = {"paid", "refunded", "cancelled"}


def is_nonempty_str(val: object) -> bool:
    return isinstance(val, str) and val.strip() != ""


def is_valid_price(val: object) -> bool:
    return not isinstance(val, bool) and isinstance(val, (int, float)) and math.isfinite(val) and val >= 0


def is_valid_qty(val: object) -> bool:
    return isinstance(val, int) and not isinstance(val, bool) and val >= 1


def validate_orders(orders: list[object]) -> tuple[list[dict[str, object]], list[str]]:
    errors: list[str] = []
    valid: list[dict[str, object]] = []
    seen_ids: set[str] = set()
    for idx, item in enumerate(orders):
        if not isinstance(item, dict):
            errors.append(f"ERROR order {idx}: must be an object")
            continue
        ok = True
        oid = item.get("id")
        if not is_nonempty_str(oid):
            errors.append(f"ERROR order {idx}: invalid id")
            ok = False
        elif oid in seen_ids:
            errors.append(f"ERROR order {idx}: duplicate id {oid}")
            ok = False
        else:
            seen_ids.add(oid)
        for fld in ("region", "category"):
            if not is_nonempty_str(item.get(fld)):
                errors.append(f"ERROR order {idx}: invalid {fld}")
                ok = False
        if not is_valid_price(item.get("unit_price")):
            errors.append(f"ERROR order {idx}: invalid unit_price")
            ok = False
        if not is_valid_qty(item.get("quantity")):
            errors.append(f"ERROR order {idx}: invalid quantity")
            ok = False
        status = item.get("status")
        if not isinstance(status, str) or status not in VALID_STATUSES:
            errors.append(f"ERROR order {idx}: invalid status")
            ok = False
        if ok:
            valid.append(item)
    return valid, errors


def print_report(currency: str, orders: list[dict[str, object]]) -> None:
    counts = {"paid": 0, "refunded": 0, "cancelled": 0}
    gross = refunded = 0.0
    by_region: dict[str, list[float]] = {}
    by_category: dict[str, list[float]] = {}

    for order in orders:
        status = str(order["status"])
        counts[status] += 1
        qty = int(order["quantity"])
        amount = float(order["unit_price"]) * qty
        if status == "paid":
            gross += amount
            for bucket, key in ((by_region, str(order["region"])), (by_category, str(order["category"]))):
                st = bucket.setdefault(key, [0, 0, 0.0])
                st[0] += 1
                st[1] += qty
                st[2] += amount
        elif status == "refunded":
            refunded += amount

    print(
        f"TOTAL ORDERS: {len(orders)} "
        f"(paid={counts['paid']}, refunded={counts['refunded']}, cancelled={counts['cancelled']})"
    )
    print(f"GROSS REVENUE: {currency} {gross:.2f}")
    print(f"REFUNDED: {currency} {refunded:.2f}")
    print(f"NET REVENUE: {currency} {gross - refunded:.2f}")
    print("BY REGION")
    if not by_region:
        print("  (none)")
    else:
        for reg in sorted(by_region):
            cnt, units, rev = by_region[reg]
            print(
                f"  {reg}: orders={int(cnt)} units={int(units)} "
                f"revenue={currency} {rev:.2f} avg={currency} {rev / cnt:.2f}"
            )
    print("BY CATEGORY")
    if not by_category:
        print("  (none)")
    else:
        for cat, (cnt, units, rev) in sorted(by_category.items(), key=lambda kv: (-kv[1][2], kv[0])):
            share = (rev / gross) * 100.0 if gross > 0 else 0.0
            print(
                f"  {cat}: orders={int(cnt)} units={int(units)} "
                f"revenue={currency} {rev:.2f} share={share:.2f}%"
            )


def main() -> None:
    sys.stdin.reconfigure(encoding="utf-8")
    sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    try:
        data = json.loads(sys.stdin.read())
    except json.JSONDecodeError:
        print("ERROR: invalid json")
        return
    if not isinstance(data, dict):
        print("ERROR: root must be an object")
        return
    currency = data.get("currency")
    if not is_nonempty_str(currency):
        print("ERROR: invalid field currency")
        return
    orders = data.get("orders")
    if not isinstance(orders, list):
        print("ERROR: invalid field orders")
        return
    valid, errors = validate_orders(orders)
    if errors:
        for err in errors:
            print(err)
        return
    print_report(currency, valid)


if __name__ == "__main__":
    main()
