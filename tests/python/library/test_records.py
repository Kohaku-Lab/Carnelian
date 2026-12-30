"""Typed data files and the locations of malformed fields."""

import json
import subprocess
import sys
from pathlib import Path

from programs import lines, run

MODEL = """
class Customer:
    id: int
    name: str
    phone: str | None

    def to_json(self) -> str:
        return self.name

class Order:
    customer: Customer
    amount: float
    paid: bool = False
    tags: list[str] = []

class Report:
    orders: list[Order]
    stock: dict[str, int]
    title: str | None = "Daily"
    _token: str = "private"

class Unused:
    id: int
"""


def test_owned_fields_read_and_write_the_same_json(folder: Path):
    """Ownership controls storage, not the names or values in the document."""
    source = """from std.json import parse_json, to_json

class Item:
    key: str

class Group:
    tags: own list[str]
    items: own list[own Item]

def main():
    group = Group(["tea"], [Item("fruit")])
    print(to_json(group))
    read = parse_json[Group]('{"items":[{"key":"book"}],"tags":["pen"]}') or stop
    print(read.items[0].key, read.tags[0])
"""
    written, read = lines(folder, source)
    assert json.loads(written) == {"tags": ["tea"], "items": [{"key": "fruit"}]}
    assert read == "book pen"


def test_computed_field_defaults(folder: Path):
    """Each missing field evaluates its default in the class's file, once per row."""
    model = """
def _next() -> int:
    print("default")
    return 7

class Row:
    name: str
    number: int = _next()
"""
    (folder / "model.crn").write_text(model, encoding="utf-8")
    program = r"""
from .model import Row
from std.json import parse_json
from std.csv import parse_csv

def main():
    rows = parse_json[list[Row]]('[{"name":"a"},{"name":"b"},{"name":"c","number":0}]') or stop
    print([r.number for r in rows])
    data = parse_csv[Row]("name\nx\ny\n") or stop
    print([r.number for r in data])
    print(Row("sample").number)
"""
    assert lines(folder, program) == [
        "default",
        "default",
        "[7, 7, 0]",
        "default",
        "default",
        "[7, 7]",
        "default",
        "7",
    ]


def test_defaults_follow_the_parameter_mode(folder: Path):
    """Defaults, named arguments and extra keywords use the same loans and transfers."""
    program = """

def tell(n: int) -> list[int]:
    print(n)
    return [n]


def show(a: view list[int] = [1], b: own list[int] = [2], **others: list[int]):
    b.append(9)
    print(a, b, others)


def main():
    show()
    show(c=tell(4), a=tell(5))
    show(c=tell(6), b=tell(7))
    show()
"""
    assert lines(folder, program) == [
        "[1] [2, 9] {}",
        "4",
        "5",
        "[5] [2, 9] {'c': [4]}",
        "6",
        "7",
        "[1] [7, 9] {'c': [6]}",
        "[1] [2, 9] {}",
    ]


def test_nested_defaults_belong_to_each_record(folder: Path):
    """Constructors and absent JSON fields create independent nested collections."""
    program = """
from std.json import parse_json, to_json

class Settings:
    groups: list[list[str]] = [["guest"]]
    table: dict[str, list[int]] = {"x": [1]}
    tags: list[str] | None = ["on"]


def main():
    items = parse_json[list[Settings]]('[{}, {}, {"tags":null}]') or stop
    items[0].groups[0].append("two")
    items[0].table["x"].append(3)
    print(to_json(items))
    a, b = Settings(), Settings()
    a.groups[0].append("local")
    print(to_json(b))
"""
    items, untouched = [json.loads(text) for text in lines(folder, program)]
    original = {"groups": [["guest"]], "table": {"x": [1]}, "tags": ["on"]}
    assert items == [
        {"groups": [["guest", "two"]], "table": {"x": [1, 3]}, "tags": ["on"]},
        original,
        {**original, "tags": None},
    ]
    assert untouched == original


def test_json_file_records(folder: Path):
    """Reads a real file into nested, imported classes and reports the offending value."""
    (folder / "model.crn").write_text(MODEL, encoding="utf-8")
    source = folder / "orders.json"
    target = folder / "summary.json"
    orders = [
        {"amount": 2, "customer": {"name": name, "id": i}}
        for i, name in enumerate(["Ann", "Chloé", "雨"])
    ]
    payload = {"orders": orders, "stock": {"tea": 3}, "vendor": "shop"}
    source.write_text(json.dumps(payload, ensure_ascii=False, indent=2), encoding="utf-8")
    program = """
from std.json import JsonError, parse_json as load, write_json
from .model import Report

def main():
    try:
        report = load[Report](read_text(SOURCE) or stop)
        report.orders[0].tags.append("new")
        write_json(TARGET, report) or stop
    except JsonError as error:
        print(error.line, error.column, error.message)
"""
    assert lines(folder, program, source=str(source), target=str(target)) == []
    result = json.loads(target.read_text(encoding="utf-8"))
    assert result == {
        "orders": [
            {
                "customer": {**item["customer"], "phone": None},
                "amount": 2.0,
                "paid": False,
                "tags": ["new"] if i == 0 else [],
            }
            for i, item in enumerate(orders)
        ],
        "stock": {"tea": 3},
        "title": "Daily",
    }

    orders[2]["customer"]["id"] = "unknown"
    text = json.dumps(payload, ensure_ascii=False, indent=2)
    source.write_text(text, encoding="utf-8")
    before = text.split('"unknown"')[0]
    line, column = before.count("\n") + 1, len(before.split("\n")[-1]) + 1
    assert lines(folder, program, source=str(source), target=str(target)) == [
        f'{line} {column} orders[2].customer.id: expected int, got "unknown"'
    ]


def test_optional_json_and_strict_input(folder: Path):
    """Checks defaults, explicit null, strict nested fields and duplicate names."""
    program = """
from std.json import parse_json, to_json, JsonError

class Config:
    port: int
    host: str | None = "localhost"

def main():
    for data in CASES:
        try:
            items = parse_json[list[Config]](data, allow_extra=False)
            print(to_json(items))
        except JsonError as error:
            print(error.message)
"""
    cases = [
        '[{"port":0,"host":null}]',
        '[{"port":3,"hosts":"x"}]',
        '[{"port":null}]',
        "[{}]",
        '[{"port":null,"port":2}]',
        '[{"port":[1,]}]',
    ]
    assert lines(folder, program, cases=cases) == [
        cases[0],
        "[0].hosts: unexpected field",
        "[0].port: expected int, got null",
        "[0].port: missing required field",
        "duplicate field [0].port",
        "a value is missing",
    ]


def test_csv_records(folder: Path):
    """Reads reordered columns into objects and writes the public fields in order."""
    (folder / "sales.crn").write_text(
        """class Sale:
    name: str | None
    price: float
    stock: int | None = 4
    used: bool = False
    _secret: str = "none"
""",
        encoding="utf-8",
    )
    program = r"""
from .sales import Sale
from std.csv import parse_csv, to_csv
from std.json import to_json

class Note:
    text: str | None

def main():
    sales = parse_csv[Sale](DATA) or stop
    print(to_json(sales))
    print(to_json(to_csv(sales)))
    empty: list[Sale] = []
    print(to_json(to_csv(empty)))
    defaults = parse_csv[Sale]("price\n0") or stop
    print(to_json(defaults))
    notes = parse_csv[Note](NOTES, "§", "«") or stop
    print(to_json(notes))
    print(to_json(to_csv(notes, "§", "«")))
"""
    data = '\ufeffprice,name,stock,used,other\r\n1.5,,,true,x\n2,"","",False,y\n3,"茶,杯",4,TRUE,z'
    notes = "text\r\n\r\n««\r\n«a§b««c«\r\n"
    values = [json.loads(line) for line in lines(folder, program, data=data, notes=notes)]
    assert values == [
        [
            {"name": None, "price": 1.5, "stock": None, "used": True},
            {"name": "", "price": 2.0, "stock": None, "used": False},
            {"name": "茶,杯", "price": 3.0, "stock": 4, "used": True},
        ],
        'name,price,stock,used\r\n,1.5,,true\r\n"",2.0,,false\r\n"茶,杯",3.0,4,true\r\n',
        "name,price,stock,used\r\n",
        [{"name": None, "price": 0.0, "stock": 4, "used": False}],
        [{"text": None}, {"text": ""}, {"text": "a§b«c"}],
        notes,
    ]


def test_csv_record_errors(folder: Path):
    """Reports the physical line and character column, including after a multiline field."""
    program = """
from std.csv import parse_csv, CsvError

class Sale:
    name: str
    stock: int

def main():
    for text in CASES:
        try:
            parse_csv[Sale](text, allow_extra=False)
        except CsvError as error:
            print(error)
"""
    cases = [
        "",
        "name",
        "name,name",
        "name,stock,id",
        'name,stock\n"foo\n茶"',
        "name,stock\nfoo,1,x",
        'name,stock\n"foo\n茶",none',
    ]
    assert lines(folder, program, cases=cases) == [
        "line 1, column 1: missing CSV header",
        "line 1, column 1: missing required column stock",
        "line 1, column 6: duplicate column name",
        "line 1, column 12: unexpected column id",
        "line 3, column 3: expected 2 fields, got 1",
        "line 2, column 7: expected 2 fields, got 3",
        'line 3, column 4: stock: expected int, got "none"',
    ]


def test_csv_rejects_nested_fields(folder: Path):
    """A CSV field must fit in one cell."""
    program = folder / "nested.crn"
    program.write_text(
        """from std.csv import parse_csv

class Sale:
    tags: list[str]

def main():
    parse_csv[Sale]("tags") or stop
""",
        encoding="utf-8",
    )
    code, _, why = run(program)
    assert code == 1 and "CSV field `tags` has type list[str]" in why, why


def test_error_locations(folder: Path):
    """Printed errors include the filename when reading from a file."""
    source = folder / "broken.txt"
    source.write_text('"x"?', encoding="utf-8")
    program = """
from std.json import JsonError, read_json
from std.csv import CsvError, read_rows
from std.decimal import DecimalError

def main():
    try:
        read_json(SOURCE)
    except JsonError as error:
        print(error)
    except IoError:
        assert False
    try:
        read_rows(SOURCE)
    except CsvError as error:
        print(error)
    except IoError:
        assert False
    except ParseError:
        assert False
    try:
        raise JsonError(1, 23, 'age: expected int, got "4"')
    except JsonError as error:
        print(error)
    try:
        raise DecimalError(3, "missing digit")
    except DecimalError as error:
        print(error)
"""
    assert lines(folder, program, source=str(source)) == [
        f"{source}: line 1, column 4: there is something behind the value",
        f"{source}: line 1, column 4: unexpected character after closing quote",
        'line 1, column 23: age: expected int, got "4"',
        "column 3: missing digit",
    ]


def test_custom_constructor_is_not_bypassed(folder: Path):
    """A custom initializer controls how its class is made."""
    program = folder / "custom.crn"
    program.write_text(
        """from std.json import parse_json

class User:
    name: str

    def __init__(self, text: str):
        self.name = text.strip()

def main():
    parse_json[User]("{}") or stop
""",
        encoding="utf-8",
    )
    code, _, why = run(program)
    assert code == 1 and "__init__" in why and "parse_json[Data]" in why, why


def test_only_used_conversions_are_generated(folder: Path):
    """A read needs no writer and an unrelated class needs neither implementation."""
    program = folder / "model.crn"
    source = "from std.json import parse_json\n" + MODEL + """
def report(text: str) -> Report:
    return parse_json[Report](text) or stop
"""
    program.write_text(source, encoding="utf-8")
    command = [sys.executable, "-m", "carnelian", "build", str(program)]
    rust = subprocess.check_output(command, text=True, encoding="utf-8")
    assert "impl carnelian_std::FromJson for Report" in rust
    assert "impl carnelian_std::ToJson for Report" not in rust
    assert "FromJson for Unused" not in rust and "ToJson for Unused" not in rust


def test_write_only_through_a_factory(folder: Path):
    """The class defining the returned object needs only its writer."""
    model = folder / "item.crn"
    model.write_text("class Item:\n    id: int\n", encoding="utf-8")
    (folder / "factory.crn").write_text(
        "from .item import Item\n\ndef make() -> Item:\n    return Item(9)\n", encoding="utf-8"
    )
    program = """
from .factory import make
from std.json import to_json

def main():
    print(to_json(make()))
"""
    assert lines(folder, program) == ['{"id":9}']
    command = [sys.executable, "-m", "carnelian", "build", str(model)]
    rust = subprocess.check_output(command, text=True, encoding="utf-8")
    assert "impl carnelian_std::ToJson for Item" in rust and "FromJson for Item" not in rust
