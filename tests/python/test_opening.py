"""Files that a `with` opens: Python and the Rust of a program read and write the same."""

import contextlib
import io
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory

from as_python import as_python
from crates import build, to_rust

PROGRAM = """
def save(path: str, words: list[str]) raise IoError:
    with (open(path, "w", encoding="utf-8") or raise) as file:
        for word in words:
            file.write(word + "\\n") or raise


def more(path: str, word: str) raise IoError:
    with (open(path, mode="a", encoding="utf-8") or raise) as file:
        file.write(word) or raise


def lines(path: str) -> list[str] raise IoError:
    found: list[str] = []
    with (open(path, encoding="utf-8") or raise) as file:
        for at, line in enumerate(file or raise):
            found.append(f"{at} {line}")
    return found


def parts(path: str) -> str raise IoError:
    with (open(path, "r", encoding="utf-8") or raise) as file:
        first = [line for line in file or raise if "a" in line]
        return f"{first} {file.read() or raise}."


def read(path: str) -> str:
    try:
        with open(path, encoding="utf-8") as file:
            return file.read()
    except IoError:
        return "nothing"


def main():
    try:
        save("PATH", ["fig", "", "banana", "gr\u00fcn"])
        more("PATH", "end")
        print(lines("PATH"))
        print(parts("PATH"))
        print(read("PATH"))
        save("PATH", [])
        print(lines("PATH"), read("PATH"), read("PATH/no"))
        save("PATH/no", ["a"])
    except IoError:
        print("not there")
"""


def test_python_and_rust_use_a_file_in_the_same_way():
    with TemporaryDirectory() as folder:
        text = PROGRAM.replace("PATH", (Path(folder) / "words.txt").as_posix())
        program = Path(folder) / "opening.crn"
        program.write_text(text, encoding="utf-8")

        rust = f"mod made {{\n{to_rust(program)}}}\n\nfn main() {{\n    made::main()\n}}\n"
        binary = build("opening", {"opening": rust})["opening"]
        ran = subprocess.run([binary], capture_output=True, encoding="utf-8")
        assert ran.returncode == 0, ran.stderr

        said = io.StringIO()
        with contextlib.redirect_stdout(said):
            as_python(text).main()
    assert ran.stdout.splitlines() == said.getvalue().splitlines()
    assert "banana" in ran.stdout and ran.stdout.endswith("not there\n")


def test_one_cleanup_for_loop_exits_and_errors(tmp_path: Path, monkeypatch):
    """A writer closes before continuing or returning, and failed opens go to the handler."""
    case = tmp_path / "writer.crn"
    case.write_text(
        """def write(path: str) -> str:
    for n in range(2):
        try:
            with open(path, "a") as file:
                file.write(f"{n}")
                if n == 0:
                    continue
                file.write("!")
                return "done"
        except IoError:
            return "not open"
    return "missed"
""",
        encoding="utf-8",
    )
    host = """
fn main() {
    assert_eq!(made::write("out"), "done");
    assert_eq!(std::fs::read_to_string("out").unwrap(), "01!");
    assert_eq!(made::write("out/no"), "not open");
    std::fs::remove_file("out").unwrap();
}
"""
    for plain in ("", "questions"):
        monkeypatch.setenv("CARNELIAN_PLAIN", plain)
        generated = to_rust(case)
        assert (generated.count("crn::close(") == 1) == (not plain)
        rust = f"pub mod made {{\n{generated}\n}}\n{host}"
        binary = build("closing", {"closing": rust})["closing"]
        subprocess.run([binary], check=True, cwd=tmp_path)


def test_break_leaves_the_next_line_for_the_file(tmp_path: Path):
    """Read again after a break, including when CR and LF span two buffers."""
    source = Path(__file__).resolve().parents[1] / "corpus/steps/line_breaks.crn"
    program = as_python(source.read_text(encoding="utf-8"))
    main = 'fn main() { made::parts("lines").unwrap(); }'
    rust = f"pub mod made {{\n{to_rust(source)}}}\n{main}\n"
    binary = build("line_breaks", {"line_breaks": rust})["line_breaks"]
    path = tmp_path / "lines"
    for data in [
        b"",
        b"a\rb\r",
        b"a\r\nb\r\n",
        b"a\rb\rc\nz\n",
        b"\n\n\r\r\nlast",
        b"a" * 8191 + b"\r\nb\rc",
        b"a" * 8191 + b"\rb\nc",
        b"a" * 8191 + "字\r\nb".encode(),
    ]:
        path.write_bytes(data)
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            program.parts(str(path))
        ran = subprocess.run([binary], cwd=tmp_path, capture_output=True, encoding="utf-8")
        assert ran.returncode == 0, ran.stderr
        assert ran.stdout == out.getvalue()
