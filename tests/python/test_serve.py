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
        abilities = one.ask("initialize", capabilities={})["result"]["capabilities"]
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


def test_the_message_has_the_repairs(editor: Editor):
    editor.open("main.crn", "def first(path: str) -> str:\n    return read_text(path)\n")
    [[one]] = editor.wrong("main.crn")
    assert one["message"].split("\n")[1] == "pass it on to the caller: read_text(path) or raise"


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
