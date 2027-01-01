"""Each Apart implementation must work in the four layouts emitted for deep copies."""

import re
import subprocess
from pathlib import Path

from crates import LIBRARY, cargo_build, to_rust
from test_crate_workers import refused
from test_run import run

SCALARS = [
    "()",
    "bool",
    "i8",
    "i16",
    "i32",
    "i64",
    "u8",
    "u16",
    "u32",
    "u64",
    "usize",
    "f32",
    "f64",
    "String",
    "crate::bigint::BigInt",
]
MAPPINGS = ["Dict", "HashMap"]
TUPLES = range(1, 9)
CALLBACKS = range(5)
ARGUMENTS = ("i64", "&i64", "&mut i64", "Option<&i64>")


def test_apart_inventory():
    """A new impl or macro case requires a corresponding sample below, and vice versa."""
    folder = Path(LIBRARY) / "apart"
    source = "\n".join(
        p.read_text(encoding="utf8") for p in folder.glob("*.rs") if p.name != "tests.rs"
    )
    heads = re.findall(r"(?m)^\s*impl.*?\bApart(?:Rc)? for (.*?) \{", source)
    assert sorted(heads) == sorted(
        [
            "$ty",
            "Vec<T>",
            "Set<T>",
            "$ty<K, V>",
            "Option<T>",
            "Box<T>",
            "Rc<T>",
            "std::cell::RefCell<T>",
            "($($name,)*)",
            "dyn Fn($($($ty)+),*) -> Out",
        ]
    )
    plain = re.findall(r"as_they_are!\s*\{([^}]*)\}", source)
    assert " ".join(plain).split() == SCALARS
    maps = re.findall(r"by_key!\s*\{([^}]*)\}", source)
    assert " ".join(maps).split() == MAPPINGS
    tuples = re.findall(r"side_by_side!\s*\{([^}]*)\}", source)
    assert [len(x.split()) // 2 for x in tuples] == list(TUPLES)
    callbacks = re.findall(r"functions!\(\[\]([^)]*)\);", source)
    assert [len(x.split()) for x in callbacks] == list(CALLBACKS)


PROBE = """class Holder[T]:
    value: T


def copy_all[T](x: T, opt: T | None):
    a = clone(Holder(x))
    b = clone([x])
    c = clone((x, 5))
    d = clone(opt)
    assert len(b) == 1 and c[1] == 5
"""


def test_all_apart_layouts(tmp_path: Path):
    """Run generated class, list, tuple and optional copies, even for Rust-only types."""
    source = tmp_path / "probe.crn"
    # Make the compiler prove the bound for each type that can be named in source, too.
    names = {"String": "str", "i64": "int", "f64": "float", "crate::bigint::BigInt": "bigint"}
    types = [names.get(t, t) for t in SCALARS[1:]]
    types += ["String", "list[int]", "set[int]", "dict[str, int]", "HashMap[str, int]"]
    types += ["tuple[" + ", ".join(["int"] * n) + "]" for n in TUPLES]
    types += ["(" + ", ".join(["int"] * n) + ") -> int" for n in CALLBACKS]
    imports = "from rust.std.collections import HashMap\nfrom rust.std.string import String\n\n\n"
    inputs = [f"def use{i}(x: {t}):\n    copy_all(x, x)\n" for i, t in enumerate(types)]
    source.write_text(imports + PROBE + "\n\n" + "\n\n".join(inputs), encoding="utf8")
    generated = to_rust(source)
    examples = [f"<{ty}>::default()" for ty in SCALARS[:-1]]
    examples += [
        "carnelian_std::bigint::BigInt::from(7i64)",
        "vec![7i64]",
        "Some(7i64)",
        "Box::new(7i64)",
        "std::rc::Rc::new(std::cell::RefCell::new(7i64))",
        "carnelian_std::Set::<i64>::new()",
    ]
    examples.extend(f"{name}::<String, i64>::new()" for name in MAPPINGS)
    examples.extend("(" + "7i64," * n + ")" for n in TUPLES)
    # Rotate argument forms so each position sees every kind of borrow at every arity.
    for n in CALLBACKS:
        for start in range(len(ARGUMENTS) if n else 1):
            parts = (ARGUMENTS * 2)[start : start + n]
            args = ",".join(parts)
            params = ",".join(f"_: {part}" for part in parts)
            examples.append(
                f"std::rc::Rc::new(|{params}| 1i64) as std::rc::Rc<dyn Fn({args}) -> i64>"
            )
    callbacks = 1 + (len(CALLBACKS) - 1) * len(ARGUMENTS)
    assert len(examples) == len(SCALARS) + 5 + len(MAPPINGS) + len(TUPLES) + callbacks
    driver = "use carnelian_std::Dict; use std::collections::HashMap; fn main() {\n"
    for expr in examples:
        driver += f"let x = {expr}; copy_all(&x, &Some(x.clone()));\n"
    driver += f'println!("{len(examples)}"); }}\n'
    (tmp_path / "src").mkdir()
    (tmp_path / "src/main.rs").write_text(generated + driver, encoding="utf8")
    (tmp_path / "Cargo.toml").write_text(
        f"""[package]
name = "apart-matrix"
version = "0.0.0"
edition = "2021"
[workspace]
[dependencies]
carnelian-std = {{ path = "{LIBRARY}", features = ["bigint"] }}
""",
        encoding="utf8",
    )
    binary = cargo_build(tmp_path, "--offline") / "apart-matrix"
    assert subprocess.check_output([binary], text=True).strip() == str(len(examples))


def test_copy_requirements_reach_map_contents(tmp_path: Path):
    """Types inside a map also need their fields checked, including across modules."""
    header = "from rust.std.collections import HashMap\n"
    types = """from rust.std.path import PathBuf


class Wrap:
    p: PathBuf
"""
    body = """class Outer:
    m: HashMap[str, Wrap]


def main():
    o = Outer(HashMap())
    other = clone(o)
    print(other.m.len())
"""
    refused(tmp_path, header + types + "\n\n" + body, "`p` cannot be copied")
    for item in ("Wrap", "tuple[Wrap, int]", "HashMap[str, Wrap]"):
        using = f"\n\ndef f(m: HashMap[str, {item}]):\n    rows = clone([m])\n"
        refused(tmp_path, header + types + using, "`p` cannot be copied")
    module = tmp_path / "values.crn"
    module.write_text(types, encoding="utf8")
    code = header + "from .values import Wrap\n\n\n" + body
    refused(tmp_path, code, "`p` cannot be copied")
    module.write_text("class Wrap:\n    p: int\n", encoding="utf8")
    assert run(tmp_path, code) == (0, "0\n", "")


def test_crate_values_in_copies(tmp_path: Path):
    """The compiler must know the available deep copies, not just produce generic bounds."""
    text = """from rust.std.collections import HashMap


class Tally:
    counts: HashMap[str, int]


def check_map(m: HashMap[str, int], opt: HashMap[str, int] | None):
    other = clone(Tally(m))
    rows = clone([m])
    pair = clone((m, 1))
    maybe = clone(opt)
    assert maybe is not None
    other.counts.insert("x", 2)
    rows[0].insert("y", 3)
    pair[0].insert("z", 4)
    maybe.insert("w", 5)
    print(m.len(), other.counts.len(), rows[0].len(), pair[0].len(), maybe.len())


def main():
    counts: HashMap[str, int] = HashMap()
    counts.insert("a", 1)
    check_map(counts, counts)
"""
    assert run(tmp_path, text) == (0, "1 2 2 2 2\n", "")
    imports = "from rust.std.collections import HashMap\nfrom rust.std.path import PathBuf\n\n\n"
    for ty in (
        "HashMap[str, PathBuf]",
        "HashMap[PathBuf, int]",
        "HashMap[str, HashMap[str, PathBuf]]",
    ):
        refused(
            tmp_path, imports + f"def f(x: {ty}):\n    y = clone([x])\n", "deep copy of `PathBuf`"
        )
