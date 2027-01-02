"""The examples and the README: they run, and they say what the compiler does today."""

import contextlib
import hashlib
import io
import os
import re
import runpy
import subprocess
import sys
import tempfile
from collections.abc import Callable, Iterator
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from textwrap import indent
from threading import Thread
from types import SimpleNamespace

import pytest
from as_python import as_python
from crates import (
    LIBRARY,
    TARGET,
    build,
    build_extension,
    build_group,
    cargo_build,
    environment,
    into_target,
    renew,
    standalone,
    to_rust,
)

ROOT = Path(__file__).resolve().parents[2]
EXAMPLES = ROOT / "examples"
PYTHON = EXAMPLES / "language" / "python"
FILES = EXAMPLES / "language" / "files"
TOPICS = sorted(path for path in (EXAMPLES / "language").iterdir() if path not in [PYTHON, FILES])
PROGRAMS = sorted(path.parent for path in (EXAMPLES / "programs").glob("*/main.rs"))

# Programs of several files, which need no Rust beside them.
SEVERAL = [FILES / "files.crn", *sorted((EXAMPLES / "programs").glob("*/main.crn"))]


def word_count(program: SimpleNamespace) -> str:
    text = "The tea is hot. The cup is not! Is the tea too hot, or is the cup too thin?"
    ignored = ["the", "is", "or"]
    counts = program.count_words(text, ignored)

    parts = [program.report(text, [], 3), "", program.report(text, ignored), ""]
    return "\n".join([*parts, f"tea: {counts['tea']}", program.report("...")])


def text_table(program: SimpleNamespace) -> str:
    rivers = """
        Nile, Africa, 6650
        Amazon, South America, 6400
        Yangtze, Asia, 6300
        Danube, Europe, 2850
        Unknown
    """
    return program.table(["River", "Continent", "Length in km"], program.cells(rivers))


def heat(program: SimpleNamespace) -> str:
    start = program.plate(24, 9)
    now = start
    for _ in range(40):
        now = program.spread(now)

    steady = program.moments_until_steady(start)
    parts = [program.picture(start), "", program.picture(now), ""]
    return "\n".join([*parts, f"steady after {steady} moments"])


def timetable(program: SimpleNamespace) -> str:
    talks = [
        program.Talk("Tables without tears", "data", 10 * 60, 45),
        program.Talk("Welcome", "general", 9 * 60),
        program.Talk("Reading error messages", "tools", 9 * 60 + 30, 60),
        program.Talk("A parser by hand", "tools", 9 * 60 + 30),
        program.Talk("Questions", "general", 10 * 60 + 45),
    ]
    rooms = program.show_rooms(program.assign_rooms(talks))
    return "\n".join([rooms, "", program.show_topics(talks)])


def inventory(program: SimpleNamespace) -> str:
    shop = program.Inventory()
    shop.add(program.Item("tea", 4.5, 12, ["drink"]))
    shop.add(program.Item("coffee", 8.0, 3, ["drink", "new"]))
    shop.add(program.Item("cup", 6.25, 7))
    before = shop.report()

    said = [
        f"sold 4 cups: {str(shop.sell('cup', 4)).lower()}",
        f"sold 9 coffees: {str(shop.sell('coffee', 9)).lower()}",
        f"has milk: {str(shop.has('milk')).lower()}",
        f"low: {', '.join(shop.low())}",
    ]

    program.restock(shop)
    program.reduce_prices(shop.items, "drink", 0.5)
    return "\n".join([before, "", *said, "", shop.report()])


# What `main.rs` does, for each program that Python can run.
IN_PYTHON: dict[str, Callable[[SimpleNamespace], str]] = {
    one.__name__: one for one in [word_count, text_table, heat, timetable, inventory]
}


# Intentional errors, methods added to int, yield annotations and templates need Carnelian.
NOT_IN_PYTHON = ["errors", "extending", "iterators", "templates"]


def name_of(example: Path) -> str:
    return example.name


def source(example: Path) -> Path:
    return example / f"{example.name}.crn"


def expected(example: Path) -> str:
    return (example / "expected.txt").read_text(encoding="utf-8")


def carnelian(*args: str, folder: Path) -> subprocess.CompletedProcess[str]:
    """What the command says, called from a folder."""
    command = [sys.executable, "-m", "carnelian", *args]
    return subprocess.run(command, cwd=folder, capture_output=True, encoding="utf-8", check=False)


@pytest.fixture(scope="module")
def binary() -> Path:
    """Each example as a program: a topic with its own `main`, the others with their `main.rs`."""
    programs = {}
    for topic in TOPICS:
        module = f"pub mod made {{\n{standalone(source(topic))}}}\n"
        programs[topic.name] = module + "fn main() {\n    made::main()\n}\n"

    for program in PROGRAMS:
        line = f"mod {program.name};\n"
        main = (program / "main.rs").read_text(encoding="utf-8")
        assert line in main
        module = f"pub mod {program.name} {{\n{standalone(source(program))}}}\n"
        programs[program.name] = main.replace(line, module)
    return build_group("examples", programs)


@pytest.mark.parametrize("example", TOPICS + PROGRAMS, ids=name_of)
def test_an_example_prints_what_it_should(example: Path, binary: Path):
    ran = subprocess.run([binary, example.name], capture_output=True, encoding="utf-8", check=False)
    assert ran.stdout == expected(example)

    # `stopped.txt` belongs to one that ends with an error on purpose.
    stops = (example / "stopped.txt").exists()
    assert (ran.returncode != 0) == stops, ran.stderr


@pytest.mark.parametrize("main", SEVERAL, ids=lambda main: main.parent.name)
def test_a_program_of_several_files_prints_what_it_should(main: Path):
    ran = carnelian("run", main.name, folder=main.parent)
    assert (ran.returncode, ran.stdout) == (0, expected(main.parent)), ran.stderr


def test_python_prints_the_same_for_several_files():
    said = io.StringIO()
    with contextlib.redirect_stdout(said):
        as_python((FILES / "files.crn").read_text(encoding="utf-8"), FILES).main()
    assert said.getvalue() == expected(FILES)


def test_an_error_ends_a_program_with_its_message():
    errors = EXAMPLES / "language" / "errors"
    ran = carnelian("run", "errors.crn", folder=errors)
    assert ran.returncode != 0
    assert ran.stdout == expected(errors)
    assert ran.stderr == (errors / "stopped.txt").read_text(encoding="utf-8")


@pytest.mark.parametrize("topic", TOPICS, ids=name_of)
def test_python_prints_the_same_for_a_topic(topic: Path):
    text = source(topic).read_text(encoding="utf-8")
    can_run = "from rust." not in text and "from std." not in text
    assert can_run == (topic.name not in ("crates", "library", "opening", "standard"))
    can_run = can_run and topic.name not in NOT_IN_PYTHON

    if can_run:
        said = io.StringIO()
        with contextlib.redirect_stdout(said):
            as_python(text).main()
        assert said.getvalue() == expected(topic)


@pytest.mark.parametrize("program", PROGRAMS, ids=name_of)
def test_python_gives_the_same_for_a_program(program: Path):
    text = source(program).read_text(encoding="utf-8")
    can_run = not re.search(r"\bdef\b[^\n]*\braise [A-Z]", text)
    assert can_run == (program.name in IN_PYTHON)

    if can_run:
        assert IN_PYTHON[program.name](as_python(text)) + "\n" == expected(program)


def test_python_uses_what_is_marked(monkeypatch: pytest.MonkeyPatch):
    monkeypatch.setitem(sys.modules, "shop", build_extension("shop", to_rust(source(PYTHON))))

    said = io.StringIO()
    with contextlib.redirect_stdout(said):
        runpy.run_path(str(PYTHON / "use.py"))
    assert said.getvalue() == expected(PYTHON)


def test_what_is_refused_gets_its_message():
    refused = [topic for topic in TOPICS if (topic / "refused.crn").exists()]
    names = {"changes", "enums", "errors", "matching", "none", "sharing", "trying"}
    names |= {"generics", "inheritance", "lambdas", "library", "opening", "standard", "traits"}
    assert names <= {topic.name for topic in refused}

    for topic in refused:
        program = "refused.crn"
        if (topic / "refused_steps.crn").exists():
            local = carnelian("check", program, folder=topic)
            assert local.returncode == 1
            assert local.stderr == (topic / "refused_local.txt").read_text(encoding="utf-8") + "\n"
            program = "refused_steps.crn"
        expected = topic / "refused.txt"
        if (topic / "refused_steps.txt").exists():
            expected = topic / "refused_steps.txt"
        ran = carnelian("check", program, folder=topic)
        assert ran.returncode == 1, topic.name
        message = expected.read_text(encoding="utf-8")
        if expected.stem == "refused_steps":
            message += "\n"
        assert ran.stdout + ran.stderr == message, topic.name


def test_showcases():
    """Check every showcase source and the five refusals in the walkthrough."""
    root = EXAMPLES / "showcases"
    readme = (root / "five_bugs/README.md").read_text(encoding="utf-8")
    rows = re.findall(r"\]\((\w+)/\) \| (.+?) \|", readme)
    refused = {Path("five_bugs", name, "buggy.crn"): message for name, message in rows}
    assert len(refused) == 5

    files = sorted(path.relative_to(root) for path in root.rglob("*.crn"))
    formatted = carnelian("format", "--check", *map(str, files), folder=root)
    assert formatted.returncode == 0, formatted.stdout + formatted.stderr

    for path in files:
        ran = carnelian("check", str(path), folder=root)
        output = ran.stdout + ran.stderr
        if path in refused:
            assert ran.returncode == 1 and refused.pop(path) in output, output
        else:
            assert ran.returncode == 0, output
    assert not refused


def test_every_example_is_listed():
    topics = sorted(topic.name for topic in [*TOPICS, PYTHON, FILES])
    programs = [program.name for program in PROGRAMS]
    manifest = (EXAMPLES / "programs" / "Cargo.toml").read_text(encoding="utf-8")
    ignored = (EXAMPLES / "programs" / ".gitignore").read_text(encoding="utf-8")
    assert sorted(re.findall(r'path = "(\w+)/main.rs"', manifest)) == programs
    assert sorted(re.findall(r"^/(\w+)/\1\.rs$", ignored, re.MULTILINE)) == programs

    text = (EXAMPLES / "README.md").read_text(encoding="utf-8")
    assert sorted(re.findall(r"\]\(language/(\w+)/\1\.crn\)", text)) == topics
    listed = sorted(re.findall(r"\]\(programs/(\w+)/\)", text))
    assert listed == sorted([*programs, *(main.parent.name for main in SEVERAL[1:])])
    folders = [*PROGRAMS, *(main.parent for main in SEVERAL[1:])]
    assert all((program / "README.md").is_file() for program in folders)


def readme_blocks(language: str, path: str | Path = "README.md", *, section: str = "") -> list[str]:
    """The blocks of a document or one of its sections in a language."""
    text = (ROOT / path).read_text(encoding="utf-8")
    if section:
        text = re.split(rf"^#+ {section}\n", text, maxsplit=1, flags=re.M)[1]
        text = re.split(r"^#{1,3} ", text, maxsplit=1, flags=re.M)[0]
    return re.findall(rf"^```{language}\n(.*?)^```$", text, re.MULTILINE | re.DOTALL)


def block_with(part: str, language: str = "python", path: str = "README.md") -> str:
    """The first block of a document with this text in it."""
    return next(block for block in readme_blocks(language, path) if part in block)


@pytest.fixture
def folder() -> Iterator[Path]:
    """An empty folder that is gone after the test."""
    with tempfile.TemporaryDirectory() as made:
        yield Path(made)


NICER = pytest.mark.skipif(
    bool(os.environ.get("CARNELIAN_PLAIN")), reason="the README shows the nicer ways"
)


def laid_out(file: Path) -> str:
    """The Rust that `carnelian build -o` writes for a file."""
    rust = file.with_suffix(".rs")
    built = carnelian("build", file.name, "-o", rust.name, folder=file.parent)
    assert built.returncode == 0, built.stderr
    return rust.read_text(encoding="utf-8")


@NICER
def test_the_readme_shows_the_rust_it_becomes(folder: Path):
    file = folder / "users.crn"
    program = next(block for block in readme_blocks("python") if "def top_names" in block)
    file.write_text(program, encoding="utf-8")

    shown = next(block for block in readme_blocks("rust") if "fn top_names" in block)
    assert shown.strip()
    assert shown in laid_out(file)


def faster_users() -> str:
    """The users of the README with the first line that lends the list and hands over the names."""
    program, first = [block for block in readme_blocks("python") if "def top_names" in block]
    slow = next(line for line in program.splitlines(True) if line.startswith("def top_names"))
    assert first.count("\n") == 1 and first != slow
    return program.replace(slow, first)


def test_the_readme_shows_what_two_words_change(folder: Path):
    file = folder / "users.crn"
    file.write_text(faster_users(), encoding="utf-8")

    _, shown = [block for block in readme_blocks("rust") if "fn top_names" in block]
    assert shown.strip()
    assert shown in laid_out(file)


def test_the_rust_guide_shows_what_traits_and_open_types_become(folder: Path):
    file = folder / "prices.crn"
    guide = "docs/rust/types.md"
    program = block_with("trait Discount", path=guide)
    file.write_text(program, encoding="utf-8")

    rust = laid_out(file)
    shown = block_with("trait Discount", "rust", guide)
    heads = re.split(r"^(?=pub )", shown, flags=re.MULTILINE)[1:]
    assert len(heads) == 3 and "".join(heads) == shown
    assert all(head in rust for head in heads)


GUIDE = f"""
[package]
name = "guide"
version = "0.0.0"
edition = "2021"
[workspace]
[dependencies]
carnelian-std = {{ path = "{LIBRARY}", features = ["hashlib", "own", "random"] }}
clap = {{ version = "4", features = ["derive"] }}
csv = "1"
regex = "1"
rusqlite = {{ version = "0.44", features = ["bundled"] }}
serde = {{ version = "1", features = ["derive"] }}
serde_json = "1"
tokio = {{ version = "1", features = ["rt-multi-thread", "fs"] }}
"""


LANGUAGE = """
def run():
    main()
    assert cost(3, price=200) == 600
    assert compare([7, 2], [4]) == 5
    assert total(1, 2, 3, scale=2, extra=4) == 20
    assert ordered() == ["tea"]
    assert SECONDS_PER_HOUR == 3600 and "o" in VOWELS
    assert receipt("tea", 1000.0) == "tea          1,000.00"
    assert first_discount([101, 23]) == 23
    assert ends([1, 2, 3]) == (1, 3)
    assert positions(["tea", "milk", "tea"]) == {"tea": [0, 2], "milk": [1]}
    assert biggest([[1, 4], [2, 3]]) == [4, 3, 2]
    show_squares()
    tea = Item("tea")
    tea.add(3)
    assert tea.label() == "tea: 3"
    items: list[Item] = []
    remember(items, tea)
    restock(items, 4)
    stock = Stock(items)
    assert stock.first() is not None and len(stock.available()) == 1
    assert display(0) == "0" and Node(1, Node(2)).total() == 3
    assert destination(Delivery.Pickup) == "counter" and label("a") == "A"
    assert port_or_default("port") == 8080
    shouted("port", "shout") or stop
    assert two_rows() == [["free", "free"], ["free", "taken"]]
    counts = [1, 2]
    fill(counts, 7)
    assert counts == [7, 7] and in_stock(items) == 7
    made = restocked(["tea", "milk"])
    assert [item.count for item in made] == [5, 0]
"""


ABSTRACTIONS = """
def main():
    assert qualifying([User("Ann", 4.5)], 2.0) == ["Ann"]
    assert increment(41) == 42 and advance(5) == 7
    event = EventResult()
    apply_rules(event)
    assert event.score == 3
    assert Seat("3-A").row == 3
    assert Ticket.standard("Ann").line() == "Ann: 500"
    assert receipt(Reduced("Ann", 500)) == "Ann: 250"
    assert "tea" in Basket(["tea"])
    assert pieces()[Tile(1, 4)] == "king"
    assert visit("front") == 5
    tx = Transaction()
    with tx:
        assert tx.state == "open"
    assert tx.state == "committed"
    assert largest([3, 8]) == 8 and largest(["a", "b"]) == "b"
    assert Square(2.0).about() == "square: 4.0"
    assert Circle(3.0).width() == 6.0
    assert (4).is_even()
    print(following(EventNo(5)))
    assert Point(3, 4).x == 3
"""


USERS = """

def main():
    assert top_names([User("Ann", 1.0)]) == ["Ann"]
"""


GUIDE_MAIN = r"""
pub mod art { pub mod imports; pub mod shapes; }
pub mod text { pub mod boxes; }
fn main() {
    if std::env::args().nth(1).as_deref() == Some("Ann") {
        greeting::main().unwrap();
        return;
    }
    language::run();
    art::imports::main();
    abstractions::main();
    users::main();
    faster::main();
    stuck::main();
    discount::main();
    let db = rusqlite::Connection::open_in_memory().unwrap();
    db.execute_batch("CREATE TABLE users(n); CREATE TABLE people(n);").unwrap();
    db.execute_batch("INSERT INTO people VALUES(1);").unwrap();
    assert_eq!(database::people(&db).unwrap(), 1);
    assert!(empty::is_empty(&std::rc::Rc::new(db.into())).unwrap());
    assert_eq!(clock::elapsed_sum(&[3, 4]).0, 7);
    assert_eq!(numbers::numbers("3a5").unwrap(), [3, 5]);
    copying::copied("port", "copy").unwrap();
    assert_eq!(inline::energy(&[2.0, 3.0]), 13.0);
    let reading = |place: &str, degrees| readings::Reading::new(place.to_owned(), degrees);
    assert_eq!(readings::warmest(&[reading("a", 1.0), reading("b", 2.0)]), ["b", "a"]);
    let mut builder = tokio::runtime::Builder::new_multi_thread();
    workers::name_workers(&mut builder, "tea");
    let rt = builder.worker_threads(1).build().unwrap();
    let (port, shout) = rt.block_on(pair::read_pair("port", "shout")).unwrap();
    assert_eq!((port.as_str(), shout.as_str()), ("8080\n", "8080\n"));
    let name = rt.spawn(async { std::thread::current().name().unwrap().to_owned() });
    assert_eq!(rt.block_on(name).unwrap(), "tea-io");
    csv_writer::main();
    arguments::main();
    println!("{}", weather::means("town,degrees\nTea,3\nTea,5\n").unwrap());
    assert!(!digest::check("port", b"key", b"bad").unwrap());
    println!("{}", digest::joined(b"a", b"b"));
    assert!(command::status(".").unwrap());
    handoff::main();
}
"""


def rust_demos() -> list[str]:
    """The complete programs that run outside the guide's Cargo project."""
    return readme_blocks("python", "docs/rust/crates.md", section="Five standalone examples")


def test_standalone_rust_guide(folder: Path, monkeypatch: pytest.MonkeyPatch):
    """Run each demo as written, with a local endpoint for the HTTP client."""
    catalog, client, lines, dates, orders = rust_demos()

    def demo(program: str, *args: str) -> str:
        """The output of a fresh demo.crn in the current folder."""
        (folder / "demo.crn").write_text(program, encoding="utf-8")
        ran = carnelian("run", "demo.crn", *args, folder=folder)
        assert ran.returncode == 0, ran.stderr
        return ran.stdout

    assert demo(catalog) == "tea\nmilk\n"
    assert demo(lines) == (
        "from rust.tokio.fs import File\nfrom rust.tokio.io import AsyncBufReadExt, BufReader\n"
    )
    assert demo(dates) == "2027-01-04\n"
    assert demo(orders) == "5\n"

    monkeypatch.setenv("NO_PROXY", "*")
    monkeypatch.setenv("no_proxy", "*")
    (folder / "ip.json").write_text('{"origin":"127.0.0.1"}', encoding="utf-8")
    handler = partial(SimpleHTTPRequestHandler, directory=folder)
    with ThreadingHTTPServer(("127.0.0.1", 0), handler) as http:
        thread = Thread(target=http.serve_forever, daemon=True)
        thread.start()
        try:
            assert demo(client, f"http://127.0.0.1:{http.server_port}/ip.json") == "127.0.0.1\n"
        finally:
            http.shutdown()
            thread.join()


def chapter(folder: str, *names: str) -> list[str]:
    """The programs of these pages, one after the other."""
    return [
        block for name in names for block in readme_blocks("python", f"docs/{folder}/{name}.md")
    ]


# The pages whose programs make one file together.
LANGUAGE_PAGES = [
    *["README", "functions", "async", "values", "texts", "control-flow", "iterators"],
    *["collections", "classes", "sharing", "matching", "errors", "files"],
]
ABSTRACTION_PAGES = ["objects", "abstractions"]
RUST_PAGES = ["README", "crates", "cargo-project", "types", "async"]
PYTHON_PAGES = ["README", "compile", "arrays", "values", "objects", "pickle", "wheels", "threads"]
LIBRARY_PAGES = ["README", "data", "text", "numbers", "system", "time"]


def test_every_page_is_in_a_chapter():
    """A page that no chapter names would have programs that nobody runs."""
    for folder, names in [
        ("language", [*LANGUAGE_PAGES, *ABSTRACTION_PAGES, "grammar"]),
        ("rust", [*RUST_PAGES, "when-stuck", "other-languages"]),
        ("python", PYTHON_PAGES),
        ("library", LIBRARY_PAGES),
    ]:
        assert {page.stem for page in (ROOT / "docs" / folder).glob("*.md")} == set(names)


def guide_programs() -> dict[str, str]:
    """Group dependent snippets in document order, with separate files for each main."""
    assert not chapter("language", "grammar")
    blocks = chapter("language", *LANGUAGE_PAGES)
    statements = next(b for b in blocks if b.startswith("orders ="))
    blocks.remove(statements)
    blocks.append(
        "def ordered() -> list[str]:\n" + indent(statements, "    ") + "    return orders\n"
    )
    imports = next(b for b in blocks if b.startswith("from .shapes"))
    blocks.remove(imports)
    pair = next(b for b in blocks if b.startswith("from rust.tokio.fs import read_to_string"))
    blocks.remove(pair)
    *classes, derive = chapter("language", *ABSTRACTION_PAGES)
    weather, digest, greeting = chapter("library", *LIBRARY_PAGES)
    empty, users = block_with("def scalar"), block_with("class User")
    stuck = block_with("rust:", path="docs/rust/when-stuck.md")
    programs = {
        "language": "\n\n".join([*blocks, LANGUAGE]),
        "pair": pair,
        "abstractions": "\n\n".join([derive, *classes, ABSTRACTIONS]),
        "art/imports": imports
        + '\n\ndef main():\n    assert framed(str(sqrt(size_of(Circle(2.0))))) == "[2.0]"\n',
        "art/shapes": (
            "class Circle:\n    radius: float\n\n\n"
            "def area(c: Circle) -> float:\n    return c.radius * c.radius\n"
        ),
        "text/boxes": 'def framed(s: str) -> str:\n    return "[" + s + "]"\n',
        "weather": weather,
        "digest": digest,
        "greeting": greeting,
        "empty": empty,
        "users": users + USERS,
        "faster": faster_users() + USERS,
        "stuck": stuck
        + '\n\ndef main():\n    assert distinct_words(["b", "a", "b"]) == ["a", "b"]\n',
        "discount": block_with("trait Discount", path="docs/rust/types.md")
        + "\n\ndef main():\n    assert best_price(10.0, [Percent(0.5), Voucher(3.0)]) == 5.0\n",
    }
    # test_new.py runs these three examples in a new Cargo program and libraries.
    *rust, shop, freight, energy, team, readings, _, handoff = chapter("rust", *RUST_PAGES)
    rust += [energy, readings, handoff]
    for demo in rust_demos():
        rust.remove(demo)
    assert shop.startswith("from rust.crate.catalog") and team.startswith("class Player")
    assert freight.startswith("from rust.crate.model")
    names = [
        "clock",
        "numbers",
        "command",
        "copying",
        "original",
        "database",
        "csv_writer",
        "arguments",
        "workers",
        "inline",
        "readings",
        "handoff",
    ]
    programs.update(zip(names, rust, strict=True))
    programs["shop"], programs["index"] = chapter("python", *PYTHON_PAGES)
    return programs


def test_the_documentation_runs(folder: Path):
    """Run the language and library chapters, including the Python and Rust callers."""
    project = TARGET / "guide"
    src = project / "src"
    renew(project / "Cargo.toml", GUIDE)
    renew(src / "lib.rs", "pub mod language;\n")
    programs = guide_programs()
    for name, program in programs.items():
        renew(src / f"{name}.crn", program)
    for name in programs:
        renew(src / f"{name}.rs", to_rust(src / f"{name}.crn"))

    shop = build_extension(
        "guide_shop",
        (src / "shop.rs").read_text(encoding="utf-8"),
        index=(src / "index.rs").read_text(encoding="utf-8"),
    )
    tea = shop.Item("tea")
    shop.restock(tea, count=3)
    assert tea.count == 3
    assert shop.Index(["a", "a"]).count("a") == 2 and shop.total([1, 2]) == 3

    heads = [
        f"pub mod {name};" for name in programs if "/" not in name and name not in {"shop", "index"}
    ]
    renew(src / "main.rs", "\n".join(heads) + GUIDE_MAIN)
    binary = cargo_build(project, "--bin", "guide") / "guide"
    subprocess.run(
        into_target(["cargo", "test", "--quiet", "--lib"]),
        cwd=project,
        env=environment(),
        check=True,
    )
    subprocess.run(["git", "init", "-q"], cwd=folder, check=True)
    (folder / "port").write_bytes(b"8080\n")
    ran = subprocess.run([binary, "tea", "3"], cwd=folder, capture_output=True, encoding="utf-8")
    assert ran.returncode == 0, ran.stderr
    assert ran.stdout.startswith(
        "3 teas: 450 cents\n0\n[1, 4, 9]\n[]\nchecked port\nopen front\nshut front\n6\n14\n"
        '{"item":"tea","count":3}\n{\n  "Tea": 4.0\n}\n'
        + hashlib.sha3_256(b"ab").hexdigest()
        + "\n"
    )
    assert ran.stdout.endswith("3 [2, 3, 7]\n")
    for target in ("shout", "copy"):
        assert (folder / target).read_bytes() == b"8080\n"
    ran = subprocess.run(
        [binary, "Ann", "--loud", "--times", "2"], cwd=folder, capture_output=True, encoding="utf-8"
    )
    assert ran.stdout == "HELLO ANN\nHELLO ANN\n", ran.stderr


def refused_programs():
    """Each rejected example and its diagnostic as printed beside it."""
    for path, count in [("README.md", 1), ("docs/start/from-python.md", 2)]:
        blocks = readme_blocks("python", path)
        refused = [block for block in blocks if block.startswith("# Refused")]
        assert len(refused) == count
        for program, message in zip(refused, readme_blocks("text", path), strict=True):
            name = program.splitlines()[0].removeprefix("# Refused: ")
            yield pytest.param(program, message, id=name)


@pytest.mark.parametrize("program, message", list(refused_programs()))
def test_the_documents_show_real_messages(folder: Path, program: str, message: str):
    (folder / "refused.crn").write_text(program, encoding="utf-8")
    ran = carnelian("check", "refused.crn", folder=folder)
    assert ran.returncode == 1
    assert (ran.stdout + ran.stderr).strip() == message.strip()


@pytest.mark.parametrize("path", ["README.md", "docs/start/first-program.md"])
def test_the_first_program_prints_what_is_shown(folder: Path, path: str):
    first, _, output = block_with("carnelian run", "console", path).partition("\n")
    command = first.removeprefix("$ carnelian ").split()
    (folder / command[-1]).write_text(readme_blocks("python", path)[0], encoding="utf-8")
    ran = carnelian(*command, folder=folder)
    assert (ran.returncode, ran.stdout) == (0, output), ran.stderr


# What the programs of the page for AI agents print, in its order.
FOR_AGENTS = [
    "tea        10.00\nmilk        1.20\nbest: tea\n",
    "['short', 'x'] 1\nTrue True ['cy']\nkey [' a ', ' b'] ----- b = a\n"
    "1 [3, 2] [2] [3, 2, 9] {'ann': 30, 'cy': 41, 'zed': 1} False\n000000ff 2.7 255 a+b-c\n",
    "55 55\n55\n",
    "end number 2.0\n0.25\n",
    "7.14 area 4.0\n8\n1 None [0, 2, 4, 6]\n",
    "550\n",
    "['green', 'tea', 'cups']\n",
    "True\n",
]


@pytest.mark.parametrize("number", range(len(FOR_AGENTS)))
def test_the_page_for_agents_runs_and_is_laid_out(folder: Path, number: int):
    programs = readme_blocks("python", "docs/agents.md")
    assert len(programs) == len(FOR_AGENTS)
    (folder / "page.crn").write_text(programs[number], encoding="utf-8")

    laid = carnelian("format", "--check", "page.crn", folder=folder)
    assert laid.returncode == 0, laid.stdout + laid.stderr
    ran = carnelian("run", "page.crn", folder=folder)
    assert (ran.returncode, ran.stdout) == (0, FOR_AGENTS[number]), ran.stderr


def test_the_call_that_can_fail(folder: Path):
    """The second program of the first steps, without its file and with two contents."""
    program = block_with("read_count", path="docs/start/first-program.md")
    (folder / "count.crn").write_text(program, encoding="utf-8")
    said = [carnelian("run", "count.crn", folder=folder).stdout]
    for text in ["12\n", "twelve"]:
        (folder / "count.txt").write_text(text, encoding="utf-8")
        said.append(carnelian("run", "count.crn", folder=folder).stdout)
    assert said[:2] == ["there is no count.txt\n", "12\n"]
    assert said[2].startswith("count.txt holds no number: ")


def test_python_compiles_the_calculation_in_the_guide(folder: Path):
    (example,) = readme_blocks("py", "docs/python/compile.md")
    script = folder / "squares.py"
    check = """
from carnelian.compiling import background
(job,) = background._jobs.values()
job.result(timeout=180)
assert squares(5) == 30
assert squares.compile_info()["native_calls"] == 1
"""
    script.write_text(example + check, encoding="utf-8")
    subprocess.run([sys.executable, "-B", str(script)], check=True, timeout=240)


def test_python_uses_the_shop_of_the_readme(folder: Path, monkeypatch: pytest.MonkeyPatch):
    (folder / "shop.crn").write_text(block_with("def read_log"), encoding="utf-8")
    use, log = readme_blocks("py")[0], readme_blocks("log")[0]
    monkeypatch.setitem(sys.modules, "shop", build_extension("shop", to_rust(folder / "shop.crn")))
    monkeypatch.chdir(folder)

    said = []
    for more in ["", "09:20 paid bo much\n", "09:20 left bo\n"]:
        (folder / "shop.log").write_text(log + more, encoding="utf-8")
        with contextlib.redirect_stdout(io.StringIO()) as out:
            exec(use, {})
        said.append(out.getvalue().strip())
    shown = re.search(r"  # (.*)", use)[1]
    assert said == [shown, "line 7 makes no sense", "line 7 makes no sense"]


@pytest.fixture
def shop_rust(folder: Path) -> str:
    """The shop of the README without its optional Python binding."""
    program = re.sub(r"^export .*\n", "", block_with("def read_log"), flags=re.MULTILINE)
    (folder / "shop.crn").write_text(program, encoding="utf-8")
    (folder / "shop.log").write_text(readme_blocks("log")[0], encoding="utf-8")

    return laid_out(folder / "shop.crn")


@NICER
def test_the_rust_of_the_shop_stays_short(shop_rust: str):
    """The Rust of the shop is one that a person can read."""
    assert 130 <= len(shop_rust.partition("\nmod crn")[0].splitlines()) <= 150


def test_the_shop_runs_from_rust(folder: Path, shop_rust: str):
    """Rust uses the shop exactly as shown in the README."""
    use = next(block for block in readme_blocks("rust") if "use shop" in block)
    built = build("readme", {"shop_user": f"pub mod shop {{\n{shop_rust}}}\n{use}"})
    ran = subprocess.run([built["shop_user"]], cwd=folder, capture_output=True, encoding="utf-8")
    assert ran.returncode == 0, ran.stderr
    assert ran.stdout == '2 logins, ["bo spent 30.00", "ann spent 17.50"]\n', ran.stderr
