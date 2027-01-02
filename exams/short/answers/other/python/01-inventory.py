import re
import sys
from dataclasses import dataclass


ARITY: dict[str, int] = {
    "ADD": 3,
    "RESTOCK": 2,
    "RESERVE": 2,
    "RELEASE": 2,
    "SHIP": 2,
    "STATUS": 1,
    "LOW": 0,
    "SUMMARY": 0,
}


class CommandError(Exception):
    pass


@dataclass(slots=True)
class Item:
    stock: int
    threshold: int
    reserved: int = 0

    @property
    def available(self) -> int:
        return self.stock - self.reserved

    def describe(self) -> str:
        return f"available={self.available} threshold={self.threshold}"


def integer(text: str) -> int:
    if not re.fullmatch(r"[+-]?[0-9]+", text):
        raise CommandError("invalid integer")
    return int(text)


def execute(items: dict[str, Item], command: str, args: list[str]) -> None:
    if command not in ARITY:
        raise CommandError(f"unknown command {command}")
    if len(args) != ARITY[command]:
        raise CommandError(f"invalid arguments for {command}")

    if command == "SUMMARY":
        stock = sum(item.stock for item in items.values())
        reserved = sum(item.reserved for item in items.values())
        print(
            f"SUMMARY skus={len(items)} stock={stock} reserved={reserved} "
            f"available={stock - reserved}"
        )
        return
    if command == "LOW":
        low = sorted(k for k, v in items.items() if v.available <= v.threshold)
        if not low:
            print("LOW NONE")
        for sku in low:
            print(f"LOW {sku} {items[sku].describe()}")
        return

    sku = args[0]
    if command == "ADD":
        stock, threshold = map(integer, args[1:])
        if stock < 0 or threshold < 0:
            raise CommandError("invalid quantity")
        if sku in items:
            raise CommandError(f"duplicate sku {sku}")
        items[sku] = Item(stock, threshold)
        return

    qty = integer(args[1]) if command != "STATUS" else None
    if qty is not None and qty <= 0:
        raise CommandError("invalid quantity")
    if sku not in items:
        raise CommandError(f"unknown sku {sku}")
    item = items[sku]
    if qty is None:
        print(f"{sku}: stock={item.stock} reserved={item.reserved} {item.describe()}")
    elif command == "RESTOCK":
        item.stock += qty
    elif command == "RESERVE":
        if item.available < qty:
            raise CommandError(f"insufficient available for {sku}")
        item.reserved += qty
    else:
        if item.reserved < qty:
            raise CommandError(f"insufficient reserved for {sku}")
        item.reserved -= qty
        if command == "SHIP":
            item.stock -= qty


def main() -> None:
    sys.stdin.reconfigure(encoding="utf-8")
    sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    items: dict[str, Item] = {}
    for number, line in enumerate(sys.stdin, 1):
        words = re.findall(r"\S+", line, re.ASCII)
        if not words or words[0].startswith("#"):
            continue
        try:
            execute(items, words[0], words[1:])
        except CommandError as error:
            print(f"ERROR line {number}: {error}")


if __name__ == "__main__":
    main()
