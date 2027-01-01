"""A crate can take the last whole value through a chain of ordinary parameters."""

from pathlib import Path

from crates import to_rust
from test_crate_checks import check
from test_crate_transfers import HEADER, execute

pytest_plugins = ["test_crate_transfers"]

WRAPPERS = """def outer(x: Parcel) -> int:
    return inner(x)


def inner(x: Parcel) -> int:
    return unpack(x.add(2))


def plain(x: Parcel) -> int:
    return unpack(x)


def maybe(x: Parcel | None) -> int:
    return optional(x)
"""


def test_whole_values(package: Path):
    """Clone panics; the method, ordinary input and optional must all receive originals."""
    code = HEADER + WRAPPERS + """

def build() -> Parcel:
    return Parcel(3)


def routed(x: Parcel, first: bool) -> int:
    if first:
        return outer(x)
    return plain(x)


def recurse(x: Parcel, n: int) -> int:
    if n == 0:
        return outer(x)
    return recurse(x, n - 1)


def present(x: Parcel | None) -> int:
    if x is None:
        return 0
    return unpack(x)


def main():
    x = Parcel(1)
    print(x.amount(), outer(x))
    for n in range(3):
        item = Parcel(n)
        print(plain(item))
    print(maybe(None), maybe(Parcel(4)), outer(build()))
    print(routed(Parcel(5), True), routed(Parcel(5), False), present(Parcel(6)))
    print(recurse(Parcel(7), 2))
"""
    ran = execute(package, code)
    assert ran.returncode == 0, ran.stderr
    assert ran.stdout.splitlines() == ["1 3", "0", "1", "2", "0 4 5", "7 5 6", "9"]


def test_where_the_value_is_needed(package: Path):
    """Identify the consuming operation on the line where the caller still needs the object."""
    prefix = HEADER + WRAPPERS + "\n\ndef main():\n    x = Parcel(2)\n"
    source = package / "src/main.crn"
    for body in [
        "print(outer(x))\n    print(x.amount())",
        "for i in range(2):\n        print(outer(x))",
        "xs = [x]\n    print(outer(x))",
        "print(outer(x), outer(x))",
        "alias = x\n    print(outer(x))\n    alias.reset()",
    ]:
        source.write_text(prefix + "    " + body + "\n", encoding="utf8")
        ran = check(package, "src/main.crn")
        assert ran.returncode == 1, (body, ran.stderr)
        assert "outer(x)" in ran.stderr and "add" in ran.stderr, ran.stderr


def test_transfer_between_files(package: Path):
    """An imported signature keeps both the ownership requirement and its source."""
    helpers = package / "src/send.crn"
    helpers.write_text(HEADER + WRAPPERS, encoding="utf8")
    source = package / "src/main.crn"
    call = """from .send import outer
from rust.parcels import Parcel


def main():
    x = Parcel(3)
    print(outer(x))
"""
    source.write_text(call, encoding="utf8")
    assert "outer(" in to_rust(source)
    source.write_text(call + "    x.reset()\n", encoding="utf8")
    ran = check(package, "src/main.crn")
    assert ran.returncode == 1 and "outer(x)" in ran.stderr and "add" in ran.stderr, ran.stderr


def test_result_kept_by_a_mutable_argument(package: Path):
    """A new parcel that left through an argument is not exclusive, even through another file."""
    source = package / "src/main.crn"
    helpers = package / "src/keepers.crn"
    for ty, put, empty in [
        ("list[Parcel]", "bag.append(p)", "[]"),
        ("dict[str, Parcel]", 'bag["p"] = p', "{}"),
    ]:
        factory = f"""def store(mutable bag: {ty}) -> Parcel:
    p = Parcel(9)
    {put}
    return p


def forward(mutable bag: {ty}) -> Parcel:
    return store(bag)


"""
        local = HEADER + WRAPPERS + "\n\n" + factory
        helpers.write_text(local, encoding="utf8")
        imported = HEADER + "from .keepers import outer, store, forward\n\n\n"
        for prefix in (local, imported):
            for make in ("store", "forward"):
                call = f"outer({make}(bag))"
                body = f"def main():\n    bag: {ty} = {empty}\n    print({call})\n"
                source.write_text(prefix + body, encoding="utf8")
                ran = check(package, "src/main.crn")
                assert ran.returncode == 1 and call in ran.stderr, ran.stderr
                assert "`add` needs the original" in ran.stderr, ran.stderr


def test_non_clone_parameter(package: Path, monkeypatch):
    """A real File passes by value into a wrapper, not just a builder that implements Clone."""
    monkeypatch.chdir(package)
    code = """from rust.std.fs import File
from rust.std.io import BufWriter


def write_line(file: File, line: str) raise IoError:
    out = BufWriter(file)
    out.write_all(line.encode()) or raise
    out.flush() or raise


def main():
    file = File.create("delivery.txt") or stop
    write_line(file, "delivered") or stop
"""
    ran = execute(package, code)
    assert ran.returncode == 0, ran.stderr
    assert (package / "delivery.txt").read_bytes() == b"delivered"
