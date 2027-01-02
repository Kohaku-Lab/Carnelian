"""Whole projects that use Carnelian as a user does."""

import re
import shutil
import subprocess
import sys
import zipfile
from pathlib import Path

import pytest
from crates import TARGET, environment, into_target

ROOT = Path(__file__).resolve().parents[2]
PROJECTS = ROOT / "tests" / "projects"


@pytest.fixture
def folder(request: pytest.FixtureRequest) -> Path:
    """An empty folder, which is the same each time, so that cargo knows what it built there."""
    made = TARGET / "projects" / re.sub(r"\W+", "_", request.node.name)
    shutil.rmtree(made, ignore_errors=True)
    made.mkdir(parents=True)
    return made


def run(*command: str | Path, at: Path, **more: str) -> subprocess.CompletedProcess:
    """Runs a command in a folder, with some more variables around it."""
    return subprocess.run(
        into_target([str(part) for part in command]),
        cwd=at,
        env=environment() | more,
        capture_output=True,
        encoding="utf-8",
        check=False,
    )


def copy(name: str, folder: Path) -> Path:
    """A project that can be changed."""
    project = folder / name
    ignored = shutil.ignore_patterns("Cargo.lock")
    # A plain copy is newer than what was built before.
    shutil.copytree(PROJECTS / name, project, ignore=ignored, copy_function=shutil.copy)

    manifest = project / "Cargo.toml"
    text = manifest.read_text(encoding="utf-8")
    assert '"../../.."' in text
    text = text.replace("../../..", ROOT.as_posix())

    # Cargo takes two projects of one name and version for the same, wherever they are.
    text = re.sub(r'^version = ".*"$', 'version = "9.0.0"', text, count=1, flags=re.MULTILINE)
    manifest.write_text(text, encoding="utf-8")
    return project


def change(file: Path, old: str, new: str):
    """Changes one place in a file."""
    text = file.read_text(encoding="utf-8")
    assert text.count(old) == 1
    file.write_text(text.replace(old, new), encoding="utf-8")


RANDOM = """def draw(count: int) -> bytes raise IoError:
    rust:
        carnelian_std::random::os_random(count)
"""


def test_a_program_and_an_extension_get_the_features_they_need(folder: Path):
    program = folder / "source.crn"
    main = "\ndef main():\n    print(len(draw(37) or stop))\n"
    program.write_text(RANDOM + main, encoding="utf-8")
    ran = run(sys.executable, "-m", "carnelian", "run", program, at=folder)
    assert ran.returncode == 0 and ran.stdout == "37\n", ran.stderr

    program.write_text("export draw to python\n\n" + RANDOM, encoding="utf-8")
    read = "import carnelian; carnelian.allow_imports(); import source; print(len(source.draw(51)))"
    ran = run(sys.executable, "-c", read, at=folder)
    assert ran.returncode == 0 and ran.stdout == "51\n", ran.stderr


def test_cargo_rebuilds_when_a_return_type_changes(folder: Path):
    """Cargo sees the difference between an owned and a shared result."""
    manifest = f"""[package]
name = "collection_result"
version = "0.0.0"
edition = "2021"

[dependencies]
carnelian-std = {{ path = "{ROOT.as_posix()}/src/carnelian-std", features = ["own"] }}

[build-dependencies]
carnelian = {{ path = "{ROOT.as_posix()}" }}
"""
    (folder / "Cargo.toml").write_text(manifest, encoding="utf-8")
    (folder / "build.rs").write_text('fn main() { carnelian::build("src"); }')
    src = folder / "src"
    src.mkdir()
    (src / "main.rs").write_text(
        'include!(concat!(env!("OUT_DIR"), "/carnelian.rs"));\n'
        'fn main() { println!("{}", std::any::type_name_of_val(&items::values())); }\n'
    )

    for prefix, expected in [("", "Rc"), ("own ", "Vec"), ("", "Rc")]:
        (src / "items.crn").write_text(f"def values() -> {prefix}list[int]:\n    return [1]\n")
        ran = run("cargo", "run", "--quiet", at=folder)
        assert ran.returncode == 0, ran.stderr
        assert ran.stdout.partition("<")[0].split("::")[-1] == expected


def test_async_entry_point_runs_from_a_synchronous_rust_host(folder: Path):
    """Only the async entry point requires a Tokio runtime."""
    project = copy("rust_only", folder)
    module = project / "src/shop.crn"
    module.write_text("async def main():\n    print(42)\n", encoding="utf-8")
    checked = run("cargo", "check", "--quiet", at=project)
    assert checked.returncode != 0 and "cargo add tokio --features rt,time,net" in checked.stderr
    left = run(sys.executable, "-m", "carnelian", "eject", at=project)
    assert left.returncode != 0 and "cargo add tokio --features rt,time,net" in left.stderr
    assert module.exists()

    tokio = 'tokio = { version = "1", features = ["rt"] }'
    change(project / "Cargo.toml", "[dependencies]", f"[dependencies]\n{tokio}")
    (project / "src/main.rs").write_text(
        'include!(concat!(env!("OUT_DIR"), "/carnelian.rs"));\nfn main() { shop::main(); }\n',
        encoding="utf-8",
    )
    ran = run("cargo", "run", "--quiet", at=project)
    assert ran.returncode == 0 and ran.stdout == "42\n", ran.stderr


def test_serde_feature_is_needed_only_for_serde_collections(folder: Path):
    """A Serde call and a separate dictionary do not by themselves require the feature."""
    project = copy("rust_only", folder)
    manifest = project / "Cargo.toml"
    change(manifest, "[dependencies]", '[dependencies]\nserde_json = "1"')
    module = project / "src/read.crn"
    source = """from rust.serde_json import from_str


def read(text: str) -> list[str]:
    return from_str[list[str]](text) or stop


def prices() -> dict[str, int]:
    return {"tea": 1}
"""
    module.write_text(source, encoding="utf-8")
    built = run("cargo", "check", "--quiet", at=project)
    assert built.returncode == 0, built.stderr
    module.write_text(source.replace("list[str]", "dict[str, str]"), encoding="utf-8")
    built = run("cargo", "check", "--quiet", at=project)
    assert built.returncode != 0 and 'features = ["own", "serde"]' in built.stderr, built.stderr
    change(manifest, '["own"]', '["own", "serde"]')
    built = run("cargo", "check", "--quiet", at=project)
    assert built.returncode == 0, built.stderr


def test_the_dependency_and_its_features_in_a_project(folder: Path):
    project = copy("rust_only", folder)
    manifest = project / "Cargo.toml"
    line = next(s for s in manifest.read_text().splitlines() if s.startswith("carnelian-std ="))
    change(manifest, line, "")
    check = run("cargo", "check", "--quiet", at=project)
    assert check.returncode != 0 and "carnelian-std = { git = " in check.stderr, check.stderr

    (project / "src/draw.crn").write_text(RANDOM, encoding="utf-8")
    left = run(sys.executable, "-m", "carnelian", "eject", at=project)
    needed = '["own", "random"]'
    assert left.returncode != 0 and f"features = {needed}" in left.stderr, left.stderr
    assert not (project / "src/draw.rs").exists()

    change(manifest, "[dependencies]", f"[dependencies]\n{line}")
    check = run("cargo", "check", "--quiet", at=project)
    assert check.returncode != 0 and 'features = ["own", "random"]' in check.stderr, check.stderr

    enabled = line.replace('["own"]', '["own", "random"]')
    change(manifest, line, enabled)
    check = run("cargo", "check", "--quiet", at=project)
    assert check.returncode == 0, check.stderr
    left = run(sys.executable, "-m", "carnelian", "eject", at=project)
    assert left.returncode == 0 and enabled in manifest.read_text(encoding="utf-8"), left.stderr
    check = run("cargo", "check", "--quiet", at=project)
    assert check.returncode == 0, check.stderr


LOGGING = r"""from std.logging import INFO, OFF, Logger, debug, error, info, warning
from std.logging import is_enabled, set_level


def quiet():
    set_level(OFF)


def report():
    debug("checking")
    info("starting", module="shop")
    warning("missing", module="ignored")
    error("failure")


def structured():
    events = Logger("shop", OFF, fields={"stage": "start", "region": "west"})
    assert events.is_enabled(INFO)
    assert not is_enabled(INFO, "ignored")
    events.info("message\nnext", {"stage": "finish", "a\nb": "C:\\temp\n\t"})
"""

HOST = r"""
struct Host;

impl log::Log for Host {
    fn enabled(&self, meta: &log::Metadata) -> bool {
        meta.target() != "ignored"
    }

    fn log(&self, event: &log::Record) {
        assert_eq!(event.module_path(), Some(event.target()));
        let fields = event.key_values();
        if fields.count() != 0 {
            assert_eq!(fields.count(), 3);
            assert_eq!(event.args().to_string(), "message\nnext");
            assert_eq!(fields.get("region".into()).unwrap().to_string(), "west");
            assert_eq!(fields.get("stage".into()).unwrap().to_string(), "finish");
            assert_eq!(fields.get("a\nb".into()).unwrap().to_string(), "C:\\temp\n\t");
            println!("fields received");
            return;
        }
        println!("{} {}: {}", event.level(), event.target(), event.args());
    }

    fn flush(&self) {}
}

fn main() {
    log::set_logger(&Host).unwrap();
    log::set_max_level(log::LevelFilter::Off);
    leaderboard::events::report();
    leaderboard::events::quiet();
    leaderboard::events::report();

    log::set_max_level(log::LevelFilter::Info);
    leaderboard::events::report();
    leaderboard::events::structured();
}
"""


def test_a_rust_logger_controls_the_log_but_not_standard_error(folder: Path):
    project = copy("rust_only", folder)
    change(project / "Cargo.toml", "[dependencies]", '[dependencies]\nlog = "0.4"')
    change(project / "Cargo.toml", '["own"]', '["own", "log"]')
    (project / "src/events.crn").write_text(LOGGING, encoding="utf-8")
    (project / "src/main.rs").write_text(HOST, encoding="utf-8")

    ran = run("cargo", "run", "--quiet", at=project)
    assert ran.returncode == 0, ran.stderr
    assert ran.stdout == "INFO shop: starting\nERROR root: failure\nfields received\n"
    assert re.sub(r"^\S+ \S+Z ", "", ran.stderr, flags=re.MULTILINE) == (
        "WARNING ignored: missing\nERROR root: failure\n"
    )


def test_a_cargo_project_uses_modules():
    tested = run("cargo", "test", "--quiet", at=PROJECTS / "rust_only")
    assert tested.returncode == 0, tested.stdout + tested.stderr
    assert "2 passed" in tested.stdout


def test_three_parts_of_a_crate_in_use_pass_its_own_tests():
    tested = run("cargo", "test", "--quiet", at=PROJECTS / "karyo")
    assert tested.returncode == 0, tested.stdout + tested.stderr
    assert "12 passed" in tested.stdout


def test_a_file_and_the_rust_beside_it_use_the_types_of_each_other():
    tested = run("cargo", "test", "--quiet", at=PROJECTS / "own_rust")
    assert tested.returncode == 0, tested.stdout + tested.stderr
    assert "5 passed" in tested.stdout


# What a file cannot take from the Rust of its project, or do with it, and what is said.
NOT_FROM_RUST = {
    "from rust.crate.model import secret": "`secret` is private to `crate::model`",
    "from rust.crate.model import Ordr": "the nearest name: Order",
    "from rust.crate.desk import Summary": "`Summary` is declared in a `.crn` file",
    """from rust.crate.model import Sealed


def f() -> Sealed:
    return Sealed("a", 1)""": "what it takes: Sealed(name: str)",
    """from rust.crate.model import Stage


def f(stage: Stage) -> int:
    match stage:
        case Stage.Open:
            return 1""": "there is no case for `Stage.Paid`",
    """from rust.crate.model import Payment


def f(payment: Payment) -> dict[Payment, int]:
    return {}""": "Payment cannot be a key",
    """from rust.crate.model import Order

export f to python


def f(order: Order) -> int:
    return 1""": "Python cannot take or give `Order`, a type of Rust",
}


def test_what_a_file_cannot_do_with_the_rust_beside_it(folder: Path):
    project = copy("own_rust", folder)
    for text, message in NOT_FROM_RUST.items():
        (project / "src/match.crn").write_text(text + "\n", encoding="utf-8")
        checked = run(sys.executable, "-m", "carnelian", "check", "src/match.crn", at=project)
        assert checked.returncode != 0
        assert message in checked.stdout + checked.stderr, text

    # Only the project can build it, and a mistake in its Rust is said where the file asks for it.
    text = "from rust.crate.model import Stage\n\n\ndef main():\n    print(Stage.Open)\n"
    (project / "src/match.crn").write_text(text, encoding="utf-8")
    ran = run(sys.executable, "-m", "carnelian", "run", "src/match.crn", at=project)
    assert ran.returncode != 0 and "`cargo run`" in ran.stderr, ran.stderr
    assert "build.rs" not in ran.stderr

    trait = "\n\ntrait Named:\n    def name(self) -> str\n"
    (project / "src/match.crn").write_text(text + trait, encoding="utf-8")
    log = project / "src/log.rs"
    whole = log.read_text(encoding="utf-8")
    named = "impl crate::r#match::Named for Log { fn name(&self) -> String { String::new() } }"
    log.write_text(f"{whole}\n{named}\n", encoding="utf-8")
    checked = run(sys.executable, "-m", "carnelian", "check", "src/match.crn", at=project)
    said = "a trait that Rust implements stands in a `.crn` file that takes nothing from"
    assert said in checked.stdout + checked.stderr, checked.stderr
    log.write_text(whole, encoding="utf-8")

    change(project / "src/model.rs", "price: i64) -> i64", "price: Nothing) -> i64")
    checked = run(sys.executable, "-m", "carnelian", "check", "src/match.crn", at=project)
    said = "cannot look into the Rust of this project: cannot find type `Nothing` in this scope"
    assert f"{said} (src/model.rs:" in checked.stdout + checked.stderr, checked.stderr


def test_a_database_needs_no_line_of_rust():
    tested = run("cargo", "test", "--quiet", at=PROJECTS / "database")
    assert tested.returncode == 0, tested.stdout + tested.stderr
    assert "2 passed" in tested.stdout


def test_a_project_takes_what_it_needs_from_crates(folder: Path):
    project = PROJECTS / "crate_user"
    tested = run("cargo", "test", "--quiet", at=project)
    assert tested.returncode == 0, tested.stdout + tested.stderr
    assert "5 passed" in tested.stdout

    # The project says which crates there are.
    project = copy("crate_user", folder)
    change(project / "src/words.crn", "rust.regex", "rust.rand")
    built = run("cargo", "check", "--quiet", at=project)
    assert built.returncode != 0
    assert "src/words.crn:3:11: name: this project does not use the crate `rand`" in built.stderr
    assert "cargo add rand" in built.stderr


def test_a_stored_function_can_be_kept_by_a_thread(folder: Path):
    """A printer can keep a formatter and the caller can still use it."""
    project = copy("crate_user", folder)
    change(
        project / "src/printing.crn",
        'Printer(lambda count: f"{product}: {count}")',
        "Printer(label)",
    )
    built = run("cargo", "test", "--quiet", at=project)
    assert built.returncode == 0, built.stderr


def test_rust_tuple_struct_constructor_keeps_argument_identity(folder: Path):
    """A nested field remembers its source, including repeated arguments and loop iterations."""
    project = copy("crate_user", folder)
    sample = project / "src/shared.crn"
    source = """from rust.shop import Pair
from rust.std.cmp import Reverse


def direct():
    row = [5]
    other = Reverse(row)
    other[0].append(6)
    print(row)


def swapped():
    row = [5]
    other = Reverse(row)
    row.append(6)
    print(other[0])


def nested():
    row = [5]
    other = [Reverse(Reverse(row))]
    other[0][0][0].append(6)
    print(row)


def mapping():
    row = [5]
    other = {1: Reverse(row)}
    other[1][0].append(6)
    print(row)


def repeated():
    row = [5]
    pair = Pair(row, row)
    pair[0].append(6)
    print(pair[1])


def looped():
    row = [5]
    many: list[Reverse[list[int]]] = []
    for _ in range(2):
        many.append(Reverse(row))
    many[0][0].append(6)
    print(many[1][0])
"""
    cases = ["direct", "swapped", "nested", "mapping", "repeated", "looped"]
    main = "\n\ndef main():\n" + "".join(f"    {case}()\n" for case in cases)
    sample.write_text(source + main, encoding="utf-8")
    library = (
        f'carnelian-std = {{ path = "{ROOT.as_posix()}/src/carnelian-std", features = ["own"] }}'
    )
    change(project / "Cargo.toml", "[dependencies]", f"[dependencies]\n{library}")
    (project / "src/bin/shared.rs").write_text("fn main() { finder::shared::main(); }\n")
    ran = run("cargo", "run", "--quiet", "--bin", "shared", at=project)
    assert ran.returncode == 0, ran.stderr
    assert ran.stdout == "[5, 6]\n" * len(cases)


def test_only_public_tuple_structs_expose_their_fields(folder: Path):
    """A private field prevents construction, indexing and pattern matching."""
    project = copy("crate_user", folder)
    sample = project / "src/hidden.crn"
    source = """from rust.shop import Pack


def hidden(value: Pack[int]) -> int:
    return value[0]


def build():
    print(Pack(3))


def unwrap(value: Pack[int]) -> int:
    match value:
        case Pack(n):
            return n
"""
    sample.write_text(source, encoding="utf-8")
    checked = run(sys.executable, "-m", "carnelian", "check", sample, at=project)
    assert checked.returncode != 0, checked.stderr
    for line in (5, 9, 14):
        assert f"hidden.crn:{line}:" in checked.stderr, checked.stderr


def test_a_derive_needs_the_macro_not_just_a_trait(folder: Path):
    """Serde exports the trait even when the macro is unavailable."""
    project = copy("crate_user", folder)
    change(
        project / "Cargo.toml", 'serde = { version = "1", features = ["derive"] }', 'serde = "1"'
    )
    checked = run(sys.executable, "-m", "carnelian", "check", "src/orders.crn", at=project)
    assert checked.returncode == 1, checked.stderr
    assert "cargo add serde --features derive" in checked.stderr


LOOKS = """text = 'a' + 'b'
    one = view(text)
    if len(text) > 1:
        text = 'c'
    print(one.text())"""
CHANGED_TITLE = '''title = "tea"
    printer = Printer(lambda n: title)
    title = "milk"'''
LOCAL_CAPTURE = 'names = ["tea"]\n    printer = Printer(lambda n: names[0])'
REFUSED = {
    "print(for_good('a' + 'b'))": "it takes something that is there as long as the program",
    "print(chosen())": "it is for types that the call does not say",
    "print(Form().is_yes())": "it belongs to one form of a type that has several",
    "print(view('a').forever())": "it belongs to one form of a type that has several",
    LOOKS: "`one` still looks into `text`",
    "print(join_words(once(12)))": "does not have the required `std::iter::Iterator::Item`",
    "print(joined(once(12)))": "it requires `Borrow` of a specific type",
    CHANGED_TITLE: "a stored function needs a value that stays the same",
    LOCAL_CAPTURE: "`names` holds a pointer local to this thread",
}


def test_what_rust_would_refuse_is_refused_before(folder: Path):
    project = copy("crate_user", folder)
    names = "Form, chosen, for_good, risky, view"
    head = (
        f"from rust.shop.edges import {names}\nfrom rust.shop import Printer, join_words, joined\n"
    )
    head += "from rust.std.iter import once\n\nclass Missing(Exception):\n    pass\n"

    for body, why in REFUSED.items():
        program = f"{head}\ndef f() raise Missing:\n    {body}\n"
        (project / "src/edges.crn").write_text(program, encoding="utf-8")
        checked = run(sys.executable, "-m", "carnelian", "check", "src/edges.crn", at=project)
        assert checked.returncode == 1, body
        assert why in checked.stderr, checked.stderr


def test_a_local_cause_stays_on_the_callers_thread(folder: Path):
    """Rust can recover the original local error, but a worker cannot send it back."""
    project = copy("crate_user", folder)
    source = project / "src/edges.crn"
    local = """from rust.shop.edges import risky


class Missing(Exception):
    pass


def f() raise Missing:
    print(risky(1) or raise Missing())


def load(n: int) -> int raise Missing:
    return risky(n) or raise Missing()
"""
    source.write_text(local, encoding="utf-8")
    rust = """use std::error::Error;

#[test]
fn local_cause() {
    finder::edges::f().unwrap();
    let error = finder::edges::load(-7).unwrap_err();
    let local = error.source().unwrap().downcast_ref::<shop::edges::Local>().unwrap();
    assert_eq!(*local.0, -7);
}
"""
    (project / "tests/local.rs").write_text(rust, encoding="utf-8")
    tested = run("cargo", "test", "--quiet", "--test", "local", at=project)
    assert tested.returncode == 0, tested.stderr

    worker = """

def blocked() raise Missing:
    together:
        a = load(1) or raise
        b = load(2) or raise
    print(a, b)
"""
    source.write_text(local + worker, encoding="utf-8")
    checked = run(sys.executable, "-m", "carnelian", "check", "src/edges.crn", at=project)
    assert checked.returncode == 1, checked.stderr
    assert "Missing.cause -> shop::edges::Local" in checked.stderr
    assert "cannot cross threads" in checked.stderr


def test_a_member_of_a_workspace_has_the_features_that_are_asked_for(folder: Path):
    files = {
        "Cargo.toml": "[workspace]\nresolver = '2'\nmembers = ['app', 'tool']\n",
        "app/Cargo.toml": "[package]\nname = 'app'\nedition = '2021'\n[dependencies]\n"
        "tool = {path = '../tool', features = ['extra']}\n",
        "app/src/lib.rs": "",
        "app/src/use.crn": "from rust.tool import extra\n\ndef f() -> int:\n    return extra()\n",
        "tool/Cargo.toml": "[package]\nname = 'tool'\nedition = '2021'\n[features]\nextra = []\n",
        "tool/src/lib.rs": '#[cfg(feature = "extra")]\npub fn extra() -> i64 {\n    7\n}\n',
    }
    for name, text in files.items():
        (folder / name).parent.mkdir(parents=True, exist_ok=True)
        (folder / name).write_text(text, encoding="utf-8")

    checked = run(sys.executable, "-m", "carnelian", "check", "src/use.crn", at=folder / "app")
    assert checked.returncode == 0, checked.stderr


def test_a_cargo_project_can_enable_std_hashlib(folder: Path):
    """Checks Cargo and eject with and without the hashlib feature."""
    manifest = f"""[package]
name = 'hash_project'
version = '0.0.0'
edition = '2021'

[workspace]

[dependencies]
carnelian-std = {{ path = '{(ROOT / 'src' / 'carnelian-std').as_posix()}' }}

[build-dependencies]
carnelian = {{ path = '{ROOT.as_posix()}' }}
"""
    files = {
        "Cargo.toml": manifest,
        "build.rs": 'fn main() { carnelian::build("src"); }\n',
        "src/lib.rs": (
            'include!(concat!(env!("OUT_DIR"), "/carnelian.rs"));\npub use hash::digest;\n'
        ),
        "src/hash.crn": """
from std.hashlib import sha256


def digest(data: bytes) -> bytes:
    return sha256(data).digest()
""",
        "tests/hash.rs": """
use hash_project::digest;

#[test]
fn hash_is_available_from_a_cargo_project() {
    assert_eq!(
        digest(b"abc"),
        vec![
            0xba, 0x78, 0x16, 0xbf, 0x8f, 0x01, 0xcf, 0xea, 0x41, 0x41, 0x40, 0xde, 0x5d, 0xae,
            0x22, 0x23, 0xb0, 0x03, 0x61, 0xa3, 0x96, 0x17, 0x7a, 0x9c, 0xb4, 0x10, 0xff, 0x61,
            0xf2, 0x00, 0x15, 0xad,
        ]
    );
}
""",
    }
    for name, text in files.items():
        (folder / name).parent.mkdir(parents=True, exist_ok=True)
        (folder / name).write_text(text, encoding="utf-8")

    for command in [("cargo", "check", "--quiet"), (sys.executable, "-m", "carnelian", "eject")]:
        failed = run(*command, at=folder)
        assert failed.returncode != 0 and 'features = ["hashlib"]' in failed.stderr, failed.stderr
    change(folder / "Cargo.toml", "-std' }", "-std', features = ['hashlib'] }")
    tested = run("cargo", "test", "--quiet", at=folder)
    assert tested.returncode == 0, tested.stdout + tested.stderr


def use_wheel(project: Path, folder: Path):
    """Builds the wheel of a project, and runs the tests of the project with it."""
    built = run(sys.executable, "-m", "maturin", "build", "--out", folder / "made", at=project)
    assert built.returncode == 0, built.stdout + built.stderr

    [wheel] = (folder / "made").glob("*.whl")
    with zipfile.ZipFile(wheel) as packed:
        names = packed.namelist()
        packed.extractall(folder / "installed")
    assert {"leaderboard/_rs.pyi", "leaderboard/py.typed"} <= set(names)

    tested = run(
        *(sys.executable, "-m", "pytest", "-q", "-p", "no:cacheprovider", "tests"),
        at=project,
        PYTHONPATH=str(folder / "installed"),
    )
    assert "3 passed" in tested.stdout, tested.stdout + tested.stderr


def test_a_wheel_is_built_and_used(folder: Path):
    use_wheel(PROJECTS / "rust_python", folder)


def test_the_stub_is_that_of_today():
    project = PROJECTS / "rust_python"
    source = "src/leaderboard-rust/rank.crn"
    made = run(sys.executable, "-m", "carnelian", "stubs", source, at=project)
    assert made.returncode == 0, made.stderr

    stub = (project / "src/leaderboard/_rs.pyi").read_text(encoding="utf-8")
    assert stub == made.stdout


@pytest.mark.parametrize("name", ["rust_python", "crate_user"])
def test_generated_rust_compiles_without_warnings(name: str):
    """Generated library and test code must compile; Clippy also checks for likely bugs."""
    features = ["--features", "python"] if name == "rust_python" else []
    project = PROJECTS / name
    targets = ["--quiet", "--all-targets", *features]
    checked = run("cargo", "check", *targets, at=project)
    assert checked.returncode == 0, checked.stderr
    if run("cargo", "clippy", "--version", at=ROOT).returncode == 0:
        # With other `RUSTFLAGS` all crates would be built again, so the rest is allowed here.
        checks = ["-Aclippy::all", "-Dclippy::correctness", "-Dclippy::suspicious"]
        ran = run("cargo", "clippy", *targets, "--no-deps", "--", *checks, at=project)
        assert ran.returncode == 0, ran.stderr


@pytest.mark.parametrize("name", ["rust_python", "own_python", "crate_user"])
def test_clippy_has_nothing_to_say(name: str):
    if run("cargo", "clippy", "--version", at=ROOT).returncode != 0:
        pytest.skip("clippy is not installed")

    features = ["--features", "python"] if name != "crate_user" else []
    command = ["cargo", "clippy", "--quiet", "--no-deps", "--all-targets", *features]
    ran = run(*command, "--", "-D", "warnings", at=PROJECTS / name)
    assert ran.returncode == 0, ran.stderr


def test_a_mistake_ends_the_build_at_its_line(folder: Path):
    project = copy("rust_only", folder)
    change(project / "src/rank.crn", "counts.get(player.team, 0)", 'counts.get(player.team, "")')

    built = run("cargo", "check", "--quiet", at=project)
    assert built.returncode != 0
    assert "src/rank.crn:19:55: type:" in built.stderr, built.stderr


def test_an_error_of_rustc_is_at_the_line_of_the_program(folder: Path):
    project = copy("rust_only", folder)
    change(project / "src/rank.crn", "f64::max)", "f64::maximal)")

    checked = run(sys.executable, "-m", "carnelian", "cargo", "check", "-q", at=project)
    assert checked.returncode != 0
    assert "src/rank.crn:27:38: rust: no associated function" in checked.stderr, checked.stderr
    line = "27 |         points().fold(f64::MIN, f64::maximal)"
    assert line in checked.stderr
    assert "\x1b" not in checked.stderr and "--explain" not in checked.stderr


def test_a_new_file_is_seen(folder: Path):
    project = copy("rust_only", folder)
    assert run("cargo", "check", "-q", at=project).returncode == 0

    (project / "src/more.crn").write_text("def two() -> int:\n    return 2\n", encoding="utf-8")
    change(project / "src/lib.rs", "mod storage;", "mod storage;\npub use more::two;")
    checked = run("cargo", "check", "-q", at=project)
    assert checked.returncode == 0, checked.stderr


WRITES = """
use std::io::Write;

fn main() {
    println!("{}", r#"{"reason":"sold out"}"#);
    std::io::stdout().write_all(&[65, 255, 10, 66]).unwrap();
    std::process::exit(7);
}
"""


def test_what_a_program_writes_comes_through_as_it_is(folder: Path):
    project = copy("rust_only", folder)
    (project / "src/main.rs").write_text(WRITES, encoding="utf-8")

    command = [sys.executable, "-m", "carnelian", "cargo", "run", "-q"]
    ran = subprocess.run(into_target(command), cwd=project, env=environment(), capture_output=True)
    assert ran.returncode == 7, ran.stderr
    assert ran.stdout == b'{"reason":"sold out"}\nA\xff\nB'


def eject(name: str, folder: Path) -> Path:
    """A project that has left Carnelian, without its `.crn` files."""
    project = copy(name, folder)
    left = run(sys.executable, "-m", "carnelian", "eject", at=project)
    assert left.returncode == 0, left.stderr

    for program in project.rglob("*.crn"):
        assert program.with_suffix(".rs").exists()
        program.unlink()
    files = [project / "Cargo.toml", *project.rglob("*.rs"), *project.rglob("*.pyi")]
    said = [file for file in files if "carnelian" in without_library(file)]
    assert not said and not (project / "build.rs").exists()
    return project


def without_library(file: Path) -> str:
    """A text without the crate for dicts and sets, which a project keeps, and where it lies."""
    text = file.read_text(encoding="utf-8").replace(ROOT.as_posix(), "")
    return re.sub(r"\bcarnelian[-_]std\b", "", text)


@pytest.mark.parametrize(("name", "count"), [("rust_only", 2), ("crate_user", 5)])
def test_a_project_goes_on_without_carnelian(name: str, count: int, folder: Path):
    project = eject(name, folder)

    # A stop names the line of the Rust now, before its message.
    for test in (project / "tests").glob("*.rs"):
        text = test.read_text(encoding="utf-8")
        test.write_text(re.sub(r"src/\w+\.crn:\d+: ", "", text), encoding="utf-8")

    tested = run("cargo", "test", "--quiet", at=project)
    assert tested.returncode == 0, tested.stdout + tested.stderr
    assert f"{count} passed" in tested.stdout
    assert "carnelian" not in without_library(project / "Cargo.lock")


def test_a_wheel_is_built_without_carnelian(folder: Path):
    use_wheel(eject("rust_python", folder), folder)


@pytest.mark.parametrize("extra", ["", 'println!("cargo:rerun-if-changed=data"); '])
def test_eject_keeps_other_work_on_the_same_line(folder: Path, extra: str):
    """Build the ejected crate with and without another build step."""
    project = copy("rust_only", folder)
    script = project / "build.rs"
    script.write_text("fn main() { " + extra + 'carnelian::build("src"); }', encoding="utf-8")
    left = run(sys.executable, "-m", "carnelian", "eject", at=project)
    assert left.returncode == 0, left.stderr

    if extra:
        assert script.read_text(encoding="utf-8") == "fn main() { " + extra + "}"
    else:
        assert not script.exists()
    checked = run("cargo", "check", "--quiet", at=project)
    assert checked.returncode == 0, checked.stderr


def test_nothing_changes_when_a_project_cannot_leave(folder: Path):
    project = copy("rust_only", folder)
    files = {file: file.read_bytes() for file in project.rglob("*") if file.is_file()}
    program = project / "src/rank.crn"

    def refused(why: str):
        left = run(sys.executable, "-m", "carnelian", "eject", at=project)
        assert left.returncode == 1
        assert why in left.stderr and left.stderr.endswith("carnelian: nothing was changed\n")
        now = {file: file.read_bytes() for file in project.rglob("*") if file.is_file()}
        assert now.keys() == there.keys() and now == there

    there = files | {program: files[program].replace(b"team, 0", b"team, xs")}
    program.write_bytes(there[program])
    refused("src/rank.crn:19:55: name:")

    program.write_bytes(files[program])
    there = files | {project / "src/rank.rs": b""}
    (project / "src/rank.rs").write_bytes(b"")
    refused("src/rank.rs is there already")


def test_a_project_using_std_regex_declares_the_regex_crate(folder: Path):
    """Checks strict Cargo projects with and without the crate used by std.regex."""

    def make(name: str, with_regex: bool) -> Path:
        project = folder / name
        (project / "src").mkdir(parents=True)
        dependencies = '\nregex = "1"' if with_regex else ""
        (project / "Cargo.toml").write_text(
            f"""[package]
name = "{name}"
version = "0.0.0"
edition = "2021"
publish = false

[workspace]

[dependencies]
carnelian-std = {{ path = "{ROOT.as_posix()}/src/carnelian-std" }}{dependencies}

[build-dependencies]
carnelian = {{ path = "{ROOT.as_posix()}" }}
""",
            encoding="utf-8",
        )
        (project / "build.rs").write_text(
            """fn main() {
    println!("cargo:rerun-if-changed=src");
    carnelian::build("src");
}
""",
            encoding="utf-8",
        )
        (project / "src" / "lib.rs").write_text(
            'include!(concat!(env!("OUT_DIR"), "/carnelian.rs"));\n', encoding="utf-8"
        )
        (project / "src" / "regex.crn").write_text(
            """from std.regex import is_match


def main():
    print(is_match("a+", "aaa"))
""",
            encoding="utf-8",
        )
        return project

    with_crate = make("regex_with_crate", True)
    checked = run("cargo", "check", "--quiet", at=with_crate)
    assert checked.returncode == 0, checked.stdout + checked.stderr
    left = run(sys.executable, "-m", "carnelian", "eject", at=with_crate)
    assert left.returncode == 0, left.stderr
    checked = run("cargo", "check", "--quiet", at=with_crate)
    assert checked.returncode == 0, checked.stdout + checked.stderr

    without_crate = make("regex_without_crate", False)
    checked = run("cargo", "check", "--quiet", at=without_crate)
    said = checked.stdout + checked.stderr
    assert checked.returncode != 0
    assert "this project does not use the crate `regex`" in said
    assert "cargo add regex" in said
