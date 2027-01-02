import sys


class Item:
    def __init__(self, sku: str, stock: int, threshold: int) -> None:
        self.sku = sku
        self.stock = stock
        self.reserved = 0
        self.threshold = threshold

    @property
    def available(self) -> int:
        return self.stock - self.reserved


class Inventory:
    def __init__(self) -> None:
        self.items: dict[str, Item] = {}

    def add(self, sku: str, stock: int, threshold: int) -> str | None:
        if sku in self.items:
            return f"duplicate sku {sku}"
        self.items[sku] = Item(sku, stock, threshold)
        return None

    def update(self, cmd: str, sku: str, qty: int) -> str | None:
        item = self.items.get(sku)
        if item is None:
            return f"unknown sku {sku}"
        if cmd == "RESTOCK":
            item.stock += qty
        elif cmd == "RESERVE":
            if item.available < qty:
                return f"insufficient available for {sku}"
            item.reserved += qty
        elif cmd == "RELEASE":
            if item.reserved < qty:
                return f"insufficient reserved for {sku}"
            item.reserved -= qty
        else:
            if item.reserved < qty:
                return f"insufficient reserved for {sku}"
            item.stock -= qty
            item.reserved -= qty
        return None

    def status(self, sku: str) -> tuple[str | None, str | None]:
        item = self.items.get(sku)
        if item is None:
            return None, f"unknown sku {sku}"
        return (
            f"{item.sku}: stock={item.stock} reserved={item.reserved} "
            f"available={item.available} threshold={item.threshold}",
            None,
        )

    def low_lines(self) -> list[str]:
        lows = [
            it for it in sorted(self.items.values(), key=lambda x: x.sku)
            if it.available <= it.threshold
        ]
        if not lows:
            return ["LOW NONE"]
        return [f"LOW {it.sku} available={it.available} threshold={it.threshold}" for it in lows]

    def summary_line(self) -> str:
        stock = sum(it.stock for it in self.items.values())
        reserved = sum(it.reserved for it in self.items.values())
        return (
            f"SUMMARY skus={len(self.items)} stock={stock} "
            f"reserved={reserved} available={stock - reserved}"
        )


ARITY = {
    "ADD": 3, "RESTOCK": 2, "RESERVE": 2, "RELEASE": 2,
    "SHIP": 2, "STATUS": 1, "LOW": 0, "SUMMARY": 0,
}


def parse_int(text: str) -> int | None:
    s = text[1:] if text and text[0] in "+-" else text
    return int(text) if s and s.isascii() and s.isdigit() else None


def handle_line(inv: Inventory, line_no: int, raw: str) -> list[str]:
    stripped = raw.strip()
    if not stripped or stripped.startswith("#"):
        return []
    parts = stripped.split()
    cmd, args = parts[0], parts[1:]
    if cmd not in ARITY:
        return [f"ERROR line {line_no}: unknown command {cmd}"]
    if len(args) != ARITY[cmd]:
        return [f"ERROR line {line_no}: invalid arguments for {cmd}"]
    if cmd == "LOW":
        return inv.low_lines()
    if cmd == "SUMMARY":
        return [inv.summary_line()]
    if cmd == "STATUS":
        out, err = inv.status(args[0])
        return [f"ERROR line {line_no}: {err}"] if err else [out or ""]
    if cmd == "ADD":
        stock, threshold = parse_int(args[1]), parse_int(args[2])
        if stock is None or threshold is None:
            return [f"ERROR line {line_no}: invalid integer"]
        if stock < 0 or threshold < 0:
            return [f"ERROR line {line_no}: invalid quantity"]
        err = inv.add(args[0], stock, threshold)
        return [f"ERROR line {line_no}: {err}"] if err else []
    qty = parse_int(args[1])
    if qty is None:
        return [f"ERROR line {line_no}: invalid integer"]
    if qty <= 0:
        return [f"ERROR line {line_no}: invalid quantity"]
    err = inv.update(cmd, args[0], qty)
    return [f"ERROR line {line_no}: {err}"] if err else []


def main() -> None:
    sys.stdin.reconfigure(encoding="utf-8")
    sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    inv = Inventory()
    for line_no, raw in enumerate(sys.stdin.read().splitlines(), start=1):
        for out in handle_line(inv, line_no, raw):
            print(out)


if __name__ == "__main__":
    main()
