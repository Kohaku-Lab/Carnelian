"""`carnelian serve`, spoken to as an editor does."""

import json
import subprocess
import sys
import tempfile
from collections.abc import Iterator
from pathlib import Path

import pytest


class Editor:
    """An editor with a server of its own."""

    def __init__(self, folder: Path):
        self.folder = folder
        self.count = 0
        command = [sys.executable, "-m", "carnelian", "serve"]
        self.server = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE)

    def say(self, method: str, params: dict, **more: int):
        """Sends a message."""
        message = {"jsonrpc": "2.0", "method": method, "params": params, **more}
        body = json.dumps(message).encode()
        self.server.stdin.write(b"Content-Length: %d\r\n\r\n%s" % (len(body), body))
        self.server.stdin.flush()

    def hear(self) -> dict:
        """The next message of the server."""
        length = 0
        while line := self.server.stdout.readline().strip():
            name, _, value = line.partition(b":")
            if name.lower() == b"content-length":
                length = int(value)
        return json.loads(self.server.stdout.read(length))

    def ask(self, method: str, **params: object) -> dict:
        """The answer to a request."""
        self.count += 1
        self.say(method, params, id=self.count)
        answer = self.hear()
        assert answer["id"] == self.count
        return answer

    def at(self, method: str, row: int, column: int, name: str = "main.crn", **params):
        """Send a query at one UTF-16 position."""
        point = {"line": row, "character": column}
        file = {"uri": self.address(name)}
        return self.ask("textDocument/" + method, textDocument=file, position=point, **params)[
            "result"
        ]

    def refused(self, row: int, column: int, new: str | None = None) -> str:
        """The reason for a refused rename or preparation request."""
        method = "prepareRename" if new is None else "rename"
        answer = self.ask(
            "textDocument/" + method,
            textDocument={"uri": self.address("main.crn")},
            position={"line": row, "character": column},
            newName=new,
        )
        assert answer["error"]["code"] == -32803 and "result" not in answer
        return answer["error"]["message"]

    def address(self, name: str) -> str:
        """The address of a file."""
        return (self.folder / name).as_uri()

    def open(self, name: str, text: str):
        """Opens a file that has this text."""
        document = {
            "uri": self.address(name),
            "languageId": "carnelian",
            "version": 1,
            "text": text,
        }
        self.say("textDocument/didOpen", {"textDocument": document})

    def write(self, name: str, text: str):
        """Writes in an open file, and saves nothing."""
        document = {"uri": self.address(name), "version": 2}
        changes = [{"text": text}]
        self.say("textDocument/didChange", {"textDocument": document, "contentChanges": changes})

    def wrong(self, *names: str) -> list[list[dict]]:
        """What the server says is wrong with these files, in this order."""
        said = [self.hear() for _ in names]
        assert {one["method"] for one in said} == {"textDocument/publishDiagnostics"}
        found = {one["params"]["uri"]: one["params"]["diagnostics"] for one in said}
        return [found[self.address(name)] for name in names]


@pytest.fixture
def editor() -> Iterator[Editor]:
    """An editor in an empty folder, whose server ends well."""
    with tempfile.TemporaryDirectory() as folder:
        one = Editor(Path(folder).resolve())
        abilities = one.ask("initialize", capabilities={}, rootUri=one.folder.as_uri())["result"][
            "capabilities"
        ]
        assert abilities["textDocumentSync"]["change"] == 1
        one.say("initialized", {})
        yield one

        assert one.ask("shutdown")["result"] is None
        one.say("exit", {})
        assert one.server.wait(10) == 0


def test_a_mistake_shows_where_it_is_and_goes_when_it_is_repaired(editor: Editor):
    editor.open("main.crn", 'def main():\n    print("😀", nmae)\n')
    [[one]] = editor.wrong("main.crn")
    assert one["range"]["start"] == {"line": 1, "character": 16}
    assert one["range"]["end"] == {"line": 1, "character": 20}
    assert (one["severity"], one["code"], one["source"]) == (1, "name", "carnelian")
    assert "nmae" in one["message"]

    editor.write("main.crn", 'def main():\n    name = "Ann"\n    print("😀", name)\n')
    assert editor.wrong("main.crn") == [[]]


def test_duplicate_rust_module_points_to_the_first_line(editor: Editor):
    """A Rust module declaration collides with a generated one, not just with a filename."""
    (editor.folder / "Cargo.toml").write_text('[package]\nname="shop"\nversion="0.1.0"\n')
    (editor.folder / "build.rs").write_text('fn main() { carnelian::build("src"); }')
    src = editor.folder / "src"
    src.mkdir()
    (src / "x.rs").write_text("")
    (src / "main.rs").write_text(
        'pub(crate) mod x;\ninclude!(concat!(env!("OUT_DIR"), "/carnelian.rs"));'
    )
    editor.open("src/x.crn", "def value() -> int:\n    return 2\n")
    [[error]] = editor.wrong("src/x.crn")
    assert error["range"]["start"] == {"line": 0, "character": 0}
    assert "`src/x.crn` and `src/x.rs` both define module `x`" in error["message"]
    assert "rename one file" in error["message"]


def test_project_imports_follow_the_manifest(editor: Editor):
    """An unavailable crate gets one message while unrelated code is still checked."""
    (editor.folder / "build.rs").write_text('fn main() { carnelian::build("app"); }')
    (editor.folder / "app").mkdir()
    (editor.folder / "src").mkdir()
    (editor.folder / "src/main.rs").write_text("fn main() {}")
    manifest = editor.folder / "Cargo.toml"
    package = '[package]\nname = "store"\nversion = "0.1.0"\n'
    manifest.write_text(package)
    text = "from rust.strsim import levenshtein\n\ndef main():\n"
    text += '    print(levenshtein("a", "b"), typo)\n'
    name = "app/shop.crn"
    editor.open(name, text)
    [[first, other]] = editor.wrong(name)
    assert first["range"]["start"] == {"line": 0, "character": 10}
    assert "cargo add strsim" in first["message"] and "typo" in other["message"]

    manifest.write_text(package + '[dependencies]\nstrsim = "0.11"\n')
    editor.write(name, text + "\n")
    [[remaining]] = editor.wrong(name)
    assert "typo" in remaining["message"]
    manifest.write_text(package + "[dependencies\n")
    editor.write(name, text)
    [[invalid, other]] = editor.wrong(name)
    assert "Cargo.toml" in invalid["message"] and "typo" in other["message"]


def test_the_message_has_the_repairs(editor: Editor):
    editor.open("main.crn", "def first(path: str) -> str:\n    return read_text(path)\n")
    [[one]] = editor.wrong("main.crn")
    assert one["message"].split("\n")[1] == "pass it on to the caller: read_text(path) or raise"


def test_whole_file_error_edits_reach_the_handler(editor: Editor):
    """Apply one preferred action at a time, including a raise on the very last line."""
    text = """class Problem(Exception):
    pass


def main():
    try:
        middle()
    except Problem:
        print("caught")


def middle() -> None:
    Worker(3).leaf()


class Worker:
    n: int

    def leaf(self) -> None:
        raise Problem("🌲")"""
    editor.open("main.crn", text)
    uri = editor.address("main.crn")
    for header in ("def leaf(self)", "def middle()"):
        [errors] = editor.wrong("main.crn")
        lines = text.split("\n")
        end = {"line": len(lines) - 1, "character": len(lines[-1].encode("utf-16-le")) // 2}
        result = editor.ask(
            "textDocument/codeAction",
            textDocument={"uri": uri},
            range={"start": {"line": 0, "character": 0}, "end": end},
            context={"diagnostics": errors},
        )["result"]
        [fix] = [action for action in result if action["isPreferred"]]
        changes = fix["edit"]["changes"][uri]
        for edit in reversed(changes):
            start, stop = (edit["range"][k] for k in ("start", "end"))
            assert start == stop
            row, column = start["line"], start["character"]
            lines[row] = lines[row][:column] + edit["newText"] + lines[row][column:]
        text = "\n".join(lines)
        assert f"{header} -> None raise Problem:" in text
        editor.write("main.crn", text)
    assert "    Worker(3).leaf() or raise" in text and "def main():" in text
    assert editor.wrong("main.crn") == [[]]


def test_missing_type_is_not_an_edit(editor: Editor):
    """Unknown parameter types cannot be filled by guessing int."""
    editor.open("main.crn", "def area(box):\n    pass\n")
    [[error]] = editor.wrong("main.crn")
    assert "say what it is: box: ..." in error["message"]
    result = editor.ask(
        "textDocument/codeAction",
        textDocument={"uri": editor.address("main.crn")},
        range=error["range"],
        context={"diagnostics": [error]},
    )
    assert not result["result"]


def repaired(editor: Editor, program: str) -> dict[str, tuple[str, bool]]:
    """What the file is after each edit for its only mistake, and whether it is the one to take."""
    uri = editor.address("main.crn")
    editor.open("main.crn", program)
    [[error]] = editor.wrong("main.crn")
    request = {"textDocument": {"uri": uri}, "range": error["range"]}
    offered = editor.ask("textDocument/codeAction", context={"diagnostics": [error]}, **request)

    def offset(point: dict) -> int:
        """Offset of a position in an ASCII example."""
        return sum(map(len, program.splitlines(True)[: point["line"]])) + point["character"]

    made = {}
    for one in offered["result"]:
        text = program
        edits = one["edit"]["changes"][uri]
        for edit in sorted(edits, key=lambda edit: offset(edit["range"]["start"]), reverse=True):
            start, end = [offset(edit["range"][key]) for key in ("start", "end")]
            text = text[:start] + edit["newText"] + text[end:]
        made[one["title"].split(":")[0]] = (text, one["isPreferred"])
    return made


PASSED, STOPPED = "pass it on to the caller", "end the program there"
REPLACED, IGNORED = "use another value instead", "go on without it"
OTHER, NEAREST = "say what happens in every other case", "the nearest name"
DROPPED = "or drop it on purpose"
KINDS = """class A(Exception):
    n: int


class B(A):
    k: int


def g() raise A:
    raise A(1)


"""


WAITS = """async def g() -> int raise IoError:
    return len(read_text("a") or raise)


"""


@pytest.mark.parametrize(
    ("means", "program", "expected", "keeps"),
    [
        (
            "say so in its first line",
            "def pick() -> yield (str) -> bool:\n"
            "    raise ValueError('bad')\n    yield lambda s: s == 'a'\n",
            "def pick() -> yield ((str) -> bool) raise ValueError:\n"
            "    raise ValueError('bad')\n    yield lambda s: s == 'a'\n",
            True,
        ),
        (
            "say so in its first line",
            "def pick() -> (str) -> bool:\n    raise ValueError('unknown')\n",
            "def pick() -> ((str) -> bool) raise ValueError:\n    raise ValueError('unknown')\n",
            True,
        ),
        (
            "say so in the first line",
            "def sort(xs: list[int]):\n    xs.sort()\n",
            "def sort(mutable xs: list[int]):\n    xs.sort()\n",
            True,
        ),
        (
            "say so in the first line",
            "def f(xs: list[int] | None = None):\n    if xs is not None:\n        xs.append(1)\n",
            "def f(mutable xs: list[int] | None = None):\n    if xs is not None:\n"
            "        xs.append(1)\n",
            True,
        ),
        (
            PASSED,
            "def read(path: str):\n    with open(path) as f:\n        pass\n",
            "def read(path: str) raise IoError:\n"
            "    with (open(path) or raise) as f:\n        pass\n",
            True,
        ),
        (
            STOPPED,
            "def read(path: str):\n    with open(path) as f:\n        pass\n",
            "def read(path: str):\n    with (open(path) or stop) as f:\n        pass\n",
            False,
        ),
        (
            PASSED,
            "def load(p: str) -> str:\n    return read_text(p).strip()\n",
            "def load(p: str) -> str raise IoError:\n    return (read_text(p) or raise).strip()\n",
            True,
        ),
        (
            STOPPED,
            "def load(p: str) -> str:\n    return read_text(p)\n",
            "def load(p: str) -> str:\n    return read_text(p) or stop\n",
            False,
        ),
        (
            REPLACED,
            "def f(p: str) -> int:\n    return 1 + int(p)\n",
            "def f(p: str) -> int:\n    return 1 + (int(p) fallback 0)\n",
            False,
        ),
        (
            REPLACED,
            "def f(ps: list[str]) -> list[int]:\n    return [len(read_text(p)) for p in ps]\n",
            "def f(ps: list[str]) -> list[int]:\n"
            '    return [len(read_text(p) fallback "") for p in ps]\n',
            False,
        ),
        (
            # What is waited for is one value with its `await`.
            REPLACED,
            WAITS + "async def f() -> int:\n    return 1 + await g()\n",
            WAITS + "async def f() -> int:\n    return 1 + (await g() fallback 0)\n",
            False,
        ),
        (
            PASSED,
            WAITS + "async def f() -> int:\n    return 1 + await g()\n",
            WAITS + "async def f() -> int raise IoError:\n    return 1 + (await g() or raise)\n",
            True,
        ),
        (
            STOPPED,
            WAITS + "async def f() -> int:\n    return 1 + await g()\n",
            WAITS + "async def f() -> int:\n    return 1 + (await g() or stop)\n",
            False,
        ),
        (
            IGNORED,
            WAITS + "async def f():\n    await g()\n",
            WAITS + "async def f():\n    await g() fallback pass\n",
            False,
        ),
        (
            IGNORED,
            KINDS + "def f():\n    g()\n",
            KINDS + "def f():\n    g() fallback pass\n",
            False,
        ),
        (
            PASSED,
            "def load(p: str) -> int raise IoError:\n    text = read_text(p) or raise\n"
            "    return 1 + int(text)\n",
            "def load(p: str) -> int raise IoError, ParseError:\n"
            "    text = read_text(p) or raise\n    return 1 + (int(text) or raise)\n",
            True,
        ),
        (
            OTHER,
            "def f(n: int):\n    match n:\n        case 1:\n            print(n)  # one\n",
            "def f(n: int):\n    match n:\n        case 1:\n            print(n)  # one\n"
            "        case _:\n            pass\n",
            True,
        ),
        (
            "test the bool",
            "def f(ok: bool) -> bool:\n    return ok is not True\n",
            "def f(ok: bool) -> bool:\n    return not (ok)\n",
            True,
        ),
        (
            # Python says that `1.0 is 1` is false.
            "compare the values",
            "def f(x: float) -> bool:\n    return x is 1\n",
            "def f(x: float) -> bool:\n    return x == 1\n",
            False,
        ),
        (
            DROPPED,
            "def f(s: str):\n    len(s)\n",
            "def f(s: str):\n    _ = len(s)\n",
            True,
        ),
        (
            # Somebody reads the `_` that this would change.
            DROPPED,
            "def f(s: str):\n    for _ in range(2):\n        len(s)\n        print(_)\n",
            "def f(s: str):\n    for _ in range(2):\n        _ = len(s)\n        print(_)\n",
            False,
        ),
        (
            "say so in the first line",
            "class N:\n    n: int\n\n    def up(self):\n        self.n += 1\n",
            "class N:\n    n: int\n\n    def up(mutable self):\n        self.n += 1\n",
            True,
        ),
        (
            OTHER,
            "def f(n: int):\n    match n:\n        case 1:\n            if n > 0:\n"
            "                print(n)\n",
            "def f(n: int):\n    match n:\n        case 1:\n            if n > 0:\n"
            "                print(n)\n        case _:\n            pass\n",
            True,
        ),
        (
            PASSED,
            "def f(p: str) -> int raise ParseError:\n    return (\n"
            "        int(p)\n        + 1\n    )\n",
            "def f(p: str) -> int raise ParseError:\n    return (\n        (int(p) or raise)\n"
            "        + 1\n    )\n",
            True,
        ),
        (
            PASSED,
            "def f(p: str) -> int raise ParseError:\n    return (\n"
            "        1 +\n        int(p)\n    )\n",
            "def f(p: str) -> int raise ParseError:\n    return (\n        1 +\n"
            "        (int(p) or raise)\n    )\n",
            True,
        ),
        (
            # `A` stands for `B`, too.
            PASSED,
            KINDS + "def f() raise ParseError, B:\n    g()\n",
            KINDS + "def f() raise ParseError, A:\n    g() or raise\n",
            True,
        ),
        (
            "compare the values",
            "def f(a: str, b: str) -> bool:\n    return a is b\n",
            "def f(a: str, b: str) -> bool:\n    return a == b\n",
            False,
        ),
        (
            NEAREST,
            "def f(amount: int) -> int:\n    return amuont\n",
            "def f(amount: int) -> int:\n    return amount\n",
            False,
        ),
    ],
)
def test_an_edit_repairs_the_file(
    editor: Editor, means: str, program: str, expected: str, keeps: bool
):
    """Each is a whole repair, and only one that keeps what Python does is the one to take."""
    made = repaired(editor, program)
    assert made[means] == (expected, keeps)
    assert all("..." not in text for text, _ in made.values())
    editor.write("main.crn", expected)
    assert editor.wrong("main.crn") == [[]]


@pytest.mark.parametrize(
    "program",
    [
        # The first line of this one cannot say that it fails.
        "class A:\n    n: int\n\n    def __str__(self) -> str:\n        return read_text('a')\n",
        # Nor can that of a `lambda`.
        "def f(p: str) -> int:\n    k = lambda: int(p)\n    return k()\n",
    ],
)
def test_no_edit_where_the_first_line_cannot_say_it(editor: Editor, program: str):
    """The program can go on with another value, or end."""
    assert list(repaired(editor, program)) == [REPLACED, STOPPED]


@pytest.mark.parametrize(
    "line", ["print(g().n)", "for n in each():\n        print(n)", "with open('a'):\n        pass"]
)
def test_no_edit_where_no_value_is_known(editor: Editor, line: str):
    """Somebody has to write the value, or none can stand there."""
    program = "class P:\n    n: int\n\n\ndef g() -> P raise IoError:\n"
    program += "    return P(len(read_text('a') or raise))\n\n\n"
    program += (
        "def each() -> yield int raise IoError:\n    yield len(read_text('a') or raise)\n\n\n"
    )
    program += f"def f():\n    {line}\n"
    assert list(repaired(editor, program)) == [PASSED, STOPPED]


READER = """class Reader:
    text: str

    async def read(self) -> str:
        return self.text


def get_reader(path: str) -> Reader raise IoError:
    return Reader(read_text(path) or raise)


async def path_name() -> str:
    return "p"


"""


@pytest.mark.parametrize("path", ["path", "await path_name()"])
def test_wait_is_for_the_method(editor: Editor, path: str):
    """Only the receiver can fail, even if its argument and the method both suspend."""
    head = "async def f(path: str) -> str"
    call = f"get_reader({path})"
    program = f"{READER}{head}:\n    return await {call}.read()\n"
    edits = repaired(editor, program)
    assert set(edits) == {PASSED, STOPPED}
    for action, suffix, how in [(PASSED, " raise IoError", "raise"), (STOPPED, "", "stop")]:
        expected = f"{READER}{head}{suffix}:\n    return await ({call} or {how}).read()\n"
        assert edits[action] == (expected, action == PASSED)
        editor.write("main.crn", expected)
        assert editor.wrong("main.crn") == [[]]


def test_wait_in_suggestions(editor: Editor):
    """The suggestion mentions await only when the call itself is asynchronous."""
    program = READER + "async def f(path: str) -> str:\n    return await get_reader(path).read()\n"
    editor.open("main.crn", program)
    [[error]] = editor.wrong("main.crn")
    assert "await get_reader" not in error["message"]
    assert "get_reader(path) fallback ..." in error["message"]
    editor.write("main.crn", WAITS + "async def f() -> int:\n    return await g() or 5\n")
    [[error]] = editor.wrong("main.crn")
    assert "await g() fallback 5" in error["message"]
    assert "fallback 0" not in error["message"]


def test_no_edit_for_what_cannot_be_mutable(editor: Editor):
    """An iterator that may be None cannot, so `mutable` would be the next mistake."""
    program = "def f(it: Iterator[int] | None) -> int | None:\n    if it is None:\n"
    assert repaired(editor, program + "        return 0\n    return next(it, None)\n") == {}


def test_an_except_can_name_the_family(editor: Editor):
    """Catching ValueError includes ParseError and needs no repair."""
    program = "def f(s: str) -> int:\n    try:\n        return int(s)\n    except ValueError:\n"
    editor.open("main.crn", program + "        return 0\n")
    assert editor.wrong("main.crn") == [[]]


def test_no_edit_where_the_name_gets_another_value(editor: Editor):
    """A `mutable` name cannot get one, so it needs another name first."""
    program = "def f(p: list[int] | None = None):\n    if p is None:\n        p = []\n"
    assert repaired(editor, program + "    p.append(1)\n") == {}


def test_what_is_wrong_in_another_file_is_not_edited_here(editor: Editor):
    """A method from there has its places in that file."""
    above = "class A:\n    n: int\n\n    def much(self, p: str) -> int:\n        return read(p)\n"
    above += "\n\ndef read(p: str) -> int raise ParseError:\n    return int(p) or raise\n"
    (editor.folder / "above.crn").write_text(above)
    editor.open("main.crn", "from .above import A\n\n\nclass B(A):\n    k: int\n")
    [found] = editor.wrong("main.crn")

    for one in found:
        file = {"uri": editor.address("main.crn")}
        request = {"textDocument": file, "range": one["range"]}
        offered = editor.ask("textDocument/codeAction", context={"diagnostics": [one]}, **request)
        assert offered["result"] == []


def test_a_file_sees_what_is_not_saved_in_another(editor: Editor):
    (editor.folder / "shop.crn").write_text("def price() -> int:\n    return 3\n")
    use = "from .shop import price\n\n\ndef main():\n    total: int = price()\n    print(total)\n"
    editor.open("main.crn", use)
    assert editor.wrong("main.crn") == [[]]

    editor.open("shop.crn", 'def price() -> str:\n    return "3"\n')
    [[one], other] = editor.wrong("main.crn", "shop.crn")
    assert one["range"]["start"]["line"] == 4 and other == []

    # What is closed is what stands on the disk again.
    editor.say("textDocument/didClose", {"textDocument": {"uri": editor.address("shop.crn")}})
    assert editor.wrong("shop.crn") == [[]]
    assert editor.wrong("main.crn") == [[]]


def test_much_typing_is_checked_once(editor: Editor):
    editor.open("main.crn", "def main():\n    pass\n")
    for count in range(20):
        editor.write("main.crn", "def main():\n    " + "x" * count)
    editor.write("main.crn", "def main():\n    print(1)\n")
    assert editor.wrong("main.crn") == [[]]
    assert editor.ask("carnelian/nothing")["error"]["code"] == -32601


def test_what_is_no_file_is_left_alone(editor: Editor):
    document = {"uri": "untitled:Untitled-1", "languageId": "carnelian", "version": 1, "text": "x"}
    editor.say("textDocument/didOpen", {"textDocument": document})
    editor.open("main.crn", "def main(:\n")
    [[one]] = editor.wrong("main.crn")
    assert one["code"] == "syntax"


def test_hover_and_definition_use_checked_types(editor: Editor):
    """Report narrowed types and resolve locals following a surrogate pair."""
    program = """def price(amount: int | None) -> int:
    if amount is None:
        return 0
    total = amount + 1
    print("😀", total)
    return total
"""
    editor.open("main.crn", program)
    assert editor.wrong("main.crn") == [[]]
    assert editor.at("hover", 0, 12)["contents"][0]["value"] == "amount: int | None"
    assert editor.at("hover", 3, 15)["contents"][0]["value"] == "amount: int"
    info = editor.at("hover", 4, 17)
    assert info["contents"][0]["value"] == "total: int"
    assert info["range"]["start"] == {"line": 4, "character": 16}
    found = editor.at("definition", 4, 17)
    assert found["range"]["start"] == {"line": 3, "character": 4}
    assert editor.at("hover", 4, 12) is None


def test_hover_knows_a_local_collections_inferred_type(editor: Editor):
    """Hover on the empty declaration shows the type of its later items."""
    editor.open("main.crn", 'def f():\n    found = []\n    found.append("tea")\n')
    assert editor.wrong("main.crn") == [[]]
    assert editor.at("hover", 1, 6)["contents"][0]["value"] == "found: list[str]"


def test_unfinished_function_does_not_hide_the_next(editor: Editor):
    """An unfinished call does not hide the declarations below it."""
    editor.open(
        "main.crn",
        """def broken():
    print(

def good(price: int) -> int:
    result = price + 1
    return result
""",
    )
    [errors] = editor.wrong("main.crn")
    assert errors and errors[0]["code"] == "syntax"
    assert editor.at("hover", 5, 12)["contents"][0]["value"] == "result: int"
    assert editor.at("definition", 5, 12)["range"]["start"]["line"] == 4


def test_outline_and_imported_method(editor: Editor):
    """Find declarations in another unsaved file and preserve source-level signatures."""
    editor.open(
        "model.crn",
        '''class Item:
    name: str

    def labels(self) -> list[view str]:
        """The name of this item."""
        return [self.name]
''',
    )
    editor.open(
        "main.crn",
        """from .model import Item as Product

def main():
    item = Product("tea")
    print(item.labels())
""",
    )
    assert editor.wrong("main.crn", "model.crn") == [[], []]
    [item] = editor.at("documentSymbol", 0, 0, "model.crn")
    assert item["name"] == "Item"
    assert [child["name"] for child in item["children"]] == ["name", "labels"]
    assert editor.at("definition", 3, 13)["uri"] == editor.address("model.crn")
    method = editor.at("definition", 4, 17)
    assert method["uri"] == editor.address("model.crn")
    assert method["range"]["start"] == {"line": 3, "character": 8}
    code, doc = editor.at("hover", 4, 17)["contents"]
    assert code["value"] == "def labels(self) -> list[view str]"
    assert doc == "The name of this item."


def test_completion_on_unfinished_lines(editor: Editor):
    """Use visible names, receiver types and the embedded library while typing."""
    source = "class Item:\n    price: int\n\ndef total(item: Item, xs: list[int]):\n    "
    editor.open("main.crn", source + "item.")
    editor.wrong("main.crn")
    assert [one["label"] for one in editor.at("completion", 4, 9)] == ["price"]

    for line, wanted in [("xs.app", "append"), ("it", "item")]:
        editor.write("main.crn", source + line)
        editor.wrong("main.crn")
        matches = editor.at("completion", 4, 4 + len(line))
        assert wanted in {one["label"] for one in matches}
    for line, wanted in [("from std.en", "encoding"), ("from std.math import sq", "sqrt")]:
        editor.write("main.crn", line)
        editor.wrong("main.crn")
        assert wanted in {one["label"] for one in editor.at("completion", 0, len(line))}


def test_library_completions_use_current_names(editor: Editor):
    """The editor reads public functions, constants and methods from the embedded library."""
    editor.open("main.crn", "def main():\n    pass\n")
    editor.wrong("main.crn")
    for module, wanted, absent in [
        ("math", {"inf", "nan"}, {"infinity"}),
        ("path", {"suffix", "with_suffix"}, {"extension", "with_extension"}),
        ("fs", {"create_dir", "create_dir_all", "list_dir"}, {"mkdir", "mkdir_all"}),
        ("seq", {"windowed", "partition", "reduce"}, {"takewhile", "dropwhile", "fold", "_reduce"}),
        ("itertools", {"takewhile", "dropwhile", "islice", "groupby"}, {"_walk", "_filled"}),
        ("text", {"wrap_words", "position"}, {"center", "pad_right", "trim_end"}),
        ("regex", {"find_iter"}, {"find_all"}),
    ]:
        line = f"from std.{module} import "
        editor.write("main.crn", line)
        editor.wrong("main.crn")
        labels = {one["label"] for one in editor.at("completion", 0, len(line))}
        assert wanted <= labels and absent.isdisjoint(labels)

    source = "from std.collections import Deque\n\ndef show(q: Deque[int]):\n    q."
    editor.write("main.crn", source)
    editor.wrong("main.crn")
    methods = {one["label"] for one in editor.at("completion", 3, 6)}
    assert {"append", "appendleft", "pop", "popleft"} <= methods
    assert {"push_back", "pop_front", "front", "get"}.isdisjoint(methods)


def test_signature_tracks_nested_and_named_arguments(editor: Editor):
    """A nested comma does not move the active argument of the outer call."""
    source = """def show(items: list[int], width: int = 3, sep: str = ","):
    print(items)

def main():
    show([1, 2], sep=";")
"""
    editor.open("main.crn", source)
    editor.wrong("main.crn")
    assert editor.at("signatureHelp", 4, 11)["activeParameter"] == 0
    sig = editor.at("signatureHelp", 4, 21)
    assert sig["activeParameter"] == 2
    assert sig["signatures"][0]["parameters"][2]["label"] == 'sep: str = ","'
    editor.write("main.crn", source.split('sep="')[0])
    editor.wrong("main.crn")
    assert editor.at("signatureHelp", 4, 17)["activeParameter"] == 1


def test_references_follow_imports_and_live_buffers(editor: Editor):
    """Resolve aliases in closed workspace files without reading stale files under buffers."""
    used = "from .main import price as cost\n\ndef total() -> int:\n    return cost()\n"
    (editor.folder / "orders.crn").write_text(used, encoding="utf-8")
    (editor.folder / "draft.crn").write_text(used, encoding="utf-8")
    editor.open("draft.crn", "def price() -> int:\n    return 9\n")
    editor.open("main.crn", "def price() -> int:\n    return 3\n")
    assert editor.wrong("main.crn", "draft.crn") == [[], []]

    refs = editor.at("references", 0, 5, context={"includeDeclaration": False})
    assert {one["uri"] for one in refs} == {editor.address("orders.crn")}
    assert {one["range"]["start"]["line"] for one in refs} == {0, 3}
    assert editor.at("prepareRename", 0, 5)["start"] == {"line": 0, "character": 4}


def test_each_aliased_import_keeps_its_own_identity(editor: Editor):
    """Two modules can export the same spelling and a parameter can shadow its local alias."""
    used = """from .main import price as cost
from .other import price as charge


def total() -> int:
    return cost() + charge()


def echo(cost: int) -> int:
    return cost
"""
    (editor.folder / "orders.crn").write_text(used, encoding="utf-8")
    editor.open("main.crn", "def price() -> int:\n    return 1\n")
    editor.open("other.crn", "def price() -> int:\n    return 2\n")
    assert editor.wrong("main.crn", "other.crn") == [[], []]
    for line, filename in enumerate(("main.crn", "other.crn")):
        refs = editor.at("references", 0, 5, filename, context={"includeDeclaration": False})
        assert [r["range"]["start"]["line"] for r in refs] == [line, line, 5]


def test_rename_uses_the_binding_not_the_spelling(editor: Editor):
    """Rename a local in one function, leaving comments, text and other scopes alone."""
    source = """def one(n: int) -> int:
    result = n + 1
    print("result", result)  # result
    return result

def two() -> int:
    result = 2
    return result
"""
    editor.open("main.crn", source)
    assert editor.wrong("main.crn") == [[]]
    refs = editor.at("references", 2, 21, context={"includeDeclaration": False})
    assert [r["range"]["start"]["line"] for r in refs] == [2, 3]
    assert len(editor.at("documentHighlight", 1, 6)) == 3
    assert editor.at("prepareRename", 1, 6)["start"] == {"line": 1, "character": 4}
    for invalid in ("n", "one", "return", "two words", "1x"):
        assert invalid in editor.refused(1, 6, invalid)
    assert editor.at("prepareRename", 0, 8)["start"] == {"line": 0, "character": 8}

    changes = editor.at("rename", 3, 12, newName="answer")["changes"]
    changed = renamed_sources(editor, {"main.crn": source}, changes)["main.crn"]
    assert changed.count("answer") == 3 and changed.count("result") == 4
    editor.write("main.crn", changed)
    assert editor.wrong("main.crn") == [[]]


def test_rename_refuses_an_unchecked_use(editor: Editor):
    """Decline a partial rename if the same function still contains an error."""
    editor.open("main.crn", "def main():\n    price = 1\n    print(price + unknown)\n")
    assert editor.wrong("main.crn")[0]
    assert "errors" in editor.refused(1, 5)
    assert "errors" in editor.refused(1, 5, "cost")

    editor.write(
        "main.crn", "def main():\n    price = 1\n    print(price + unknown)\n\ndef bad(:\n"
    )
    assert editor.wrong("main.crn")[0]
    assert "errors" in editor.refused(1, 5)


def renamed_sources(editor: Editor, sources: dict[str, str], changes: dict) -> dict[str, str]:
    """Apply a workspace edit to the ASCII examples in reverse source order."""
    result = {}
    for name, source in sources.items():
        lines = source.splitlines(True)
        edits = changes.get(editor.address(name), [])
        for edit in reversed(edits):
            start, end = edit["range"]["start"], edit["range"]["end"]
            row, col = start["line"], start["character"]
            lines[row] = lines[row][:col] + edit["newText"] + lines[row][end["character"] :]
        result[name] = "".join(lines)
    return result


def generated(folder: Path, sources: dict[str, str]) -> dict[str, str]:
    """Check every changed source and collect the Rust of the entire project."""
    for name, source in sources.items():
        (folder / name).write_text(source, encoding="utf-8")
    cli = [sys.executable, "-m", "carnelian"]
    result = {}
    for name in sources:
        subprocess.run([*cli, "check", name], cwd=folder, check=True)
        result[name] = subprocess.check_output([*cli, "build", name], cwd=folder, encoding="utf-8")
    return result


@pytest.mark.parametrize(
    ("old", "new"),
    [
        ("invoice", "bill"),
        ("units", "quantity"),
        ("Cart", "Basket"),
        ("subtotal", "amount"),
        ("charged", "payable"),
    ],
)
def test_workspace_rename_changes_only_the_selected_name(editor: Editor, old: str, new: str):
    """Rename definitions, keyword arguments, fields and overriding methods in three files."""
    source = """class Cart:
    subtotal: int

    def charged(self) -> int:
        return self.subtotal


def invoice(units: int) -> int:
    return Cart(subtotal=units).charged()


def single() -> int:
    return invoice(units=1)
"""
    caller = """from .main import Cart, invoice


class Discounted(Cart):
    def charged(self) -> int:
        return super().charged() - 1


def price() -> int:
    order = Discounted(subtotal=5)
    return order.charged() + invoice(units=order.subtotal)
"""
    alias = """from .main import invoice as order


def checkout() -> int:
    return order(units=3)
"""
    sources = {"main.crn": source, "caller.crn": caller, "alias.crn": alias}
    before = generated(editor.folder, sources)
    editor.open("main.crn", source)
    assert editor.wrong("main.crn") == [[]]
    row, col = next(
        (i, line.index(old)) for i, line in enumerate(source.splitlines()) if old in line
    )
    assert editor.at("prepareRename", row, col)["start"]["line"] == row
    edit = editor.at("rename", row, col, newName=new)
    changed = renamed_sources(editor, sources, edit["changes"])
    assert changed == {name: body.replace(old, new) for name, body in sources.items()}
    after = generated(editor.folder, changed)
    # Class names also appear in lower case in the generated dispatch methods.
    for name, rust in before.items():
        expected = rust.replace(old, new).replace(old.lower(), new.lower())
        assert after[name] == expected


@pytest.mark.parametrize(
    ("filename", "other", "reason"),
    [
        ("client.rs", "fn main() { crate::main::invoice(1); }", "Rust"),
        (
            "client.crn",
            "from .main import invoice\n\ndef price() -> int:\n    return missing\n",
            "check",
        ),
    ],
)
def test_external_rename_blockers(editor: Editor, filename: str, other: str, reason: str):
    """Report unchecked callers or hand-written Rust rather than returning partial edits."""
    (editor.folder / filename).write_text(other, encoding="utf-8")
    editor.open("main.crn", "def invoice(units: int) -> int:\n    return units\n")
    assert editor.wrong("main.crn") == [[]]
    assert reason in editor.refused(0, 5)
    assert reason in editor.refused(0, 5, "bill")


def test_export_and_inline_rust_block_renames(editor: Editor):
    """Do not change a Python API or a name used inside a Rust body."""
    source = "def invoice(units: int) -> int:\n    return units\n"
    editor.open("main.crn", "export invoice to python\n\n" + source)
    assert editor.wrong("main.crn") == [[]]
    assert "Python" in editor.refused(2, 5, "bill")
    assert "Python" in editor.refused(2, 14, "amount")
    editor.write("main.crn", source + "\ndef call() -> int:\n    rust:\n        invoice(1)\n")
    assert editor.wrong("main.crn") == [[]]
    assert "rust:" in editor.refused(0, 5, "bill")

    editor.write("main.crn", 'def show(units: int):\n    rust:\n        println!("{units}");\n')
    assert editor.wrong("main.crn") == [[]]
    assert "rust:" in editor.refused(0, 11, "amount")


def test_rust_spellings_block_method_rename(editor: Editor):
    """Rust sees clone_ rather than clone, and can already be using the proposed name."""
    client = editor.folder / "client.rs"
    client.write_text("fn read(c: &Cart) { c.clone_(); }", encoding="utf-8")
    editor.open("main.crn", "class Cart:\n    def clone(self) -> int:\n        return 1\n")
    assert editor.wrong("main.crn") == [[]]
    assert "clone_" in editor.refused(1, 10)
    client.write_text("fn read(c: &Cart) { c.count(); }", encoding="utf-8")
    assert "count" in editor.refused(1, 10, "count")


def test_a_file_is_laid_out(editor: Editor):
    editor.open("shop.crn", "x=1\n")
    assert editor.wrong("shop.crn") == [[]]
    document = {"uri": editor.address("shop.crn")}
    options = {"tabSize": 4, "insertSpaces": True}
    answer = editor.ask("textDocument/formatting", textDocument=document, options=options)
    [edit] = answer["result"]
    assert edit["newText"] == "x = 1\n"
    assert edit["range"] == {
        "start": {"line": 0, "character": 0},
        "end": {"line": 2, "character": 0},
    }

    # A file with a mistake is left alone.
    editor.write("shop.crn", "def f(:\n")
    editor.wrong("shop.crn")
    answer = editor.ask("textDocument/formatting", textDocument=document, options=options)
    assert answer["result"] is None
