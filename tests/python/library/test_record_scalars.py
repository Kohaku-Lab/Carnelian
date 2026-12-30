"""Exact numbers, dates and named values across typed JSON and CSV records."""

import json
from pathlib import Path

from programs import lines, run

MODEL = """from std.datetime import Date, DateTime
from std.decimal import Decimal
from std.uuid import Uuid

enum Status:
    ready
    sent

    def is_sent(self) -> bool:
        return self == Status.sent

class Order:
    day: Date
    created: DateTime
    price: Decimal
    receipt: bigint
    status: Status
    id: Uuid | None
"""


def test_scalar_fields(fixed_folder: Path):
    """Both formats use canonical text and keep every digit, including trailing zeros."""
    (fixed_folder / "model.crn").write_text(MODEL, encoding="utf-8")
    program = """
from .model import Order
from std.csv import parse_csv, to_csv
from std.json import parse_json, to_json


def main():
    orders = parse_json[list[Order]](DATA) or stop
    assert orders[0].status.is_sent()
    print(to_json(orders))
    text = to_csv(orders)
    print(to_json(text))
    print(to_json(parse_csv[Order](text) or stop))
"""
    price = "123456789012345678901234567890.1200"
    receipt = -(2**200)
    data = (
        '[{"day":"2024-02-29","created":"2024-02-29T12:00:00Z",'
        f'"price":{price},"receipt":{receipt},'
        '"status":"sent","id":"550E8400E29B41D4A716446655440000"}]'
    )
    result, text, again = [json.loads(s) for s in lines(fixed_folder, program, data=data)]
    stamp = "2024-02-29T12:00:00+00:00"
    uid = "550e8400-e29b-41d4-a716-446655440000"
    assert result == again == [dict(json.loads(data)[0], created=stamp, price=price, id=uid)]
    assert text == (
        "day,created,price,receipt,status,id\r\n"
        f"2024-02-29,{stamp},{price},{receipt},sent,{uid}\r\n"
    )


def test_exact_numbers_and_locations(folder: Path):
    """Decimals receive raw tokens, and scalar errors retain their field and location."""
    program = """
from std.json import parse_json, to_json, JsonError
from std.csv import parse_csv, CsvError
from std.decimal import Decimal
from std.datetime import Date

enum Status:
    ready
    sent

class Event:
    status: Status
    day: Date | None


def main():
    prices = parse_json[dict[str, list[Decimal | None]]](PRICES) or stop
    print(to_json(prices))
    try:
        parse_json[list[Event]](BAD)
    except JsonError as error:
        print(error)
    try:
        parse_csv[Event](CSV)
    except CsvError as error:
        print(error)
"""
    prices = '{"a":["0.0500",1.20e-8,1234567890123456789012,null]}'
    bad = '[{"status":"Sent"}]'
    csv = "status,day\nsent,2023-02-29"
    assert lines(folder, program, prices=prices, bad=bad, csv=csv) == [
        '{"a":["0.0500","1.20E-8","1234567890123456789012",null]}',
        'line 1, column 12: [0].status: expected ready or sent, got "Sent"',
        'line 2, column 6: day: expected Date, got "2023-02-29"',
    ]


def test_variant_names(folder: Path):
    """A variant may start with a lowercase letter, but cannot also be a method or constant."""
    program = """
enum Delivery:
    pickup
    ship(address: str)


def main():
    match Delivery.ship("Taipei"):
        case Delivery.ship(address):
            print(address)
        case Delivery.pickup:
            print("pickup")
"""
    assert lines(folder, program) == ["Taipei"]
    rejected = folder / "collision.crn"
    rejected.write_text(
        """enum Status:
    sent
    ready
    closed
    because_
    closed = 1

    def sent(self) -> bool:
        return True

    @staticmethod
    def ready() -> bool:
        return True

    @staticmethod
    def because() -> bool:
        return False
""",
        encoding="utf-8",
    )
    code, _, why = run(rejected)
    assert code == 1 and "`Status` has another `closed`" in why, why
    assert "`because` and `because_` in `Status` would both be `because_` in Rust" in why, why
    for name in ("sent", "ready"):
        assert f"`{name}` is already a variant of `Status`" in why, why
        assert f"rename the method: {name}_value" in why, why
