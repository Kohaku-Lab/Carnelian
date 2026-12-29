"""The examples and the README: they run, and they say what the compiler does today."""

import contextlib
import io
import re
import runpy
import shutil
import subprocess
import sys
import tempfile
from collections.abc import Callable, Iterator
from pathlib import Path
from types import SimpleNamespace

import pytest
from as_python import as_python
from crates import build, build_extension, to_rust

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


# These end with an error on purpose, or add methods to `int`, which Python does not allow.
NOT_IN_PYTHON = ["errors", "extending"]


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
def binaries() -> dict[str, Path]:
    """Each example as a program: a topic with its own `main`, the others with their `main.rs`."""
    programs = {}
    for topic in TOPICS:
        module = f"mod made {{\n{to_rust(source(topic))}}}\n"
        programs[topic.name] = module + "fn main() {\n    made::main()\n}\n"

    for program in PROGRAMS:
        line = f"mod {program.name};\n"
        main = (program / "main.rs").read_text(encoding="utf-8")
        assert line in main
        module = f"mod {program.name} {{\n{to_rust(source(program))}}}\n"
        programs[program.name] = main.replace(line, module)
    return build("examples", programs)


@pytest.mark.parametrize("example", TOPICS + PROGRAMS, ids=name_of)
def test_an_example_prints_what_it_should(example: Path, binaries: dict[str, Path]):
    ran = subprocess.run(
        [binaries[example.name]], capture_output=True, encoding="utf-8", check=False
    )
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
    can_run = " raises " not in text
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
        ran = carnelian("check", "refused.crn", folder=topic)
        assert ran.returncode == 1
        assert ran.stdout + ran.stderr == (topic / "refused.txt").read_text(encoding="utf-8")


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

    for readme, start in [(EXAMPLES / "README.md", ""), (ROOT / "README.md", "examples/")]:
        text = readme.read_text(encoding="utf-8")
        found = re.findall(rf"\]\({start}language/(\w+)/\1\.crn\)", text)
        assert sorted(found) == topics
        listed = sorted(re.findall(rf"\]\({start}programs/(\w+)/\)", text))
        assert listed == sorted([*programs, *(main.parent.name for main in SEVERAL[1:])])
    folders = [*PROGRAMS, *(main.parent for main in SEVERAL[1:])]
    assert all((program / "README.md").is_file() for program in folders)


def readme_blocks(language: str, path: str = "README.md") -> list[str]:
    """The blocks of a document in a language."""
    text = (ROOT / path).read_text(encoding="utf-8")
    return re.findall(rf"^```{language}\n(.*?)^```$", text, re.MULTILINE | re.DOTALL)


@pytest.fixture
def folder() -> Iterator[Path]:
    """An empty folder that is gone after the test."""
    with tempfile.TemporaryDirectory() as made:
        yield Path(made)


def test_the_readme_shows_the_rust_it_becomes(folder: Path):
    file = folder / "users.crn"
    program = next(block for block in readme_blocks("python") if "def top_names" in block)
    file.write_text(program, encoding="utf-8")

    shown = next(block for block in readme_blocks("rust") if "fn top_names" in block)
    assert shown.strip()
    assert shown in to_rust(file)


def test_the_readme_shows_what_traits_and_open_types_become(folder: Path):
    file = folder / "prices.crn"
    program = next(block for block in readme_blocks("python") if "trait Discount" in block)
    file.write_text(program, encoding="utf-8")

    rust = to_rust(file)
    shown = next(block for block in readme_blocks("rust") if "trait Discount" in block)
    heads = shown.strip().splitlines()
    assert len(heads) == 3
    assert all(head.removesuffix(";") in rust for head in heads)


def test_the_document_about_abstractions_is_compiled(folder: Path):
    blocks = readme_blocks("python", "docs/language/abstractions.md")
    near = [block for block in blocks if "from rust." not in block]
    assert len(near) == len(blocks) - 1

    # They belong together, and later ones use what the first ones say.
    (folder / "all.crn").write_text("\n\n".join(near), encoding="utf-8")
    ran = carnelian("check", "all.crn", folder=folder)
    assert ran.returncode == 0, ran.stdout + ran.stderr


def test_the_document_about_the_library_is_compiled(folder: Path):
    blocks = readme_blocks("python", "docs/library/README.md")
    assert len(blocks) == 3
    for at, block in enumerate(blocks):
        (folder / f"block{at}.crn").write_text(block, encoding="utf-8")
        ran = carnelian("check", f"block{at}.crn", folder=folder)
        assert ran.returncode == 0, ran.stdout + ran.stderr


def test_the_readme_shows_real_messages(folder: Path):
    refused = [block for block in readme_blocks("python") if block.startswith("# Refused")]
    messages = readme_blocks("text")
    assert refused

    for program, message in zip(refused, messages, strict=True):
        (folder / "refused.crn").write_text(program, encoding="utf-8")
        ran = carnelian("check", "refused.crn", folder=folder)
        assert ran.returncode == 1
        assert (ran.stdout + ran.stderr).strip() == message.strip()


def test_the_readme_shows_what_a_run_prints():
    (run,) = [block for block in readme_blocks("console") if block.startswith("$ carnelian run")]
    first, _, output = run.partition("\n")
    ran = carnelian(*first.removeprefix("$ carnelian ").split(), folder=ROOT)
    assert (ran.returncode, ran.stdout) == (0, output), ran.stderr


def test_python_uses_the_first_program_of_the_readme(folder: Path, monkeypatch: pytest.MonkeyPatch):
    (folder / "shop.crn").write_text(readme_blocks("python")[0], encoding="utf-8")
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


def test_rust_uses_the_first_program_of_the_readme(folder: Path):
    # The binding is for a project that has the feature for it.
    program = re.sub(r"^export .*\n", "", readme_blocks("python")[0], flags=re.MULTILINE)
    (folder / "shop.crn").write_text(program, encoding="utf-8")
    (folder / "shop.log").write_text(readme_blocks("log")[0], encoding="utf-8")

    rust = to_rust(folder / "shop.crn")
    assert 130 <= len(rust.partition("\nmod crn")[0].splitlines()) <= 150
    use = next(block for block in readme_blocks("rust") if "use shop" in block)
    built = build("readme", {"shop_user": f"pub mod shop {{\n{rust}}}\n{use}"})
    ran = subprocess.run([built["shop_user"]], cwd=folder, capture_output=True, encoding="utf-8")
    assert ran.stdout == '2 logins, ["bo spent 30.00", "ann spent 17.50"]\n', ran.stderr


def test_the_other_programs_of_the_readme_compile(folder: Path):
    for program in readme_blocks("python"):
        if not program.startswith("# Refused"):
            # The versions and features of the crates come from the project around a file.
            if "rust.rusqlite" in program:
                shutil.copy(ROOT / "tests" / "projects" / "database" / "Cargo.toml", folder)
            file = folder / "program.crn"
            file.write_text(program, encoding="utf-8")
            to_rust(file)
