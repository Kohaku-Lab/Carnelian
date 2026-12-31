"""Run a compiled WebAssembly module and compare it with the native program."""

import shutil
import subprocess
import sys
from pathlib import Path

import pytest

COMMAND = [sys.executable, "-m", "carnelian"]
WASI = """
const { WASI } = require('node:wasi');
const wasi = new WASI({version: 'preview1', returnOnExit: true});
const program = new WebAssembly.Module(require('node:fs').readFileSync(process.argv[1]));
const instance = new WebAssembly.Instance(program, {wasi_snapshot_preview1: wasi.wasiImport});
process.exitCode = wasi.start(instance);
"""


def require_target(target: str):
    """Skip only when the toolchain lacks the selected standard library."""
    rustc = shutil.which("rustc")
    if not rustc:
        pytest.skip("rustc is not installed")
    lib = subprocess.run(
        [rustc, "--print", "target-libdir", "--target", target],
        capture_output=True,
        encoding="utf-8",
    )
    assert lib.returncode == 0, lib.stderr
    if not any(Path(lib.stdout.strip()).glob("libstd-*.rlib")):
        pytest.skip(f"Rust target {target} is not installed")


def test_default_wasm(tmp_path: Path):
    """The default target produces a binary beside the input without running it."""
    require_target("wasm32-unknown-unknown")
    source = tmp_path / "hello.crn"
    source.write_text('def main():\n    print("hello")\n', encoding="utf-8")
    built = subprocess.run(
        [*COMMAND, "wasm", source], check=True, capture_output=True, encoding="utf-8"
    )
    output = source.with_suffix(".wasm")
    assert Path(built.stdout.strip()) == output
    assert output.read_bytes()[:8] == b"\0asm\x01\0\0\0"


@pytest.mark.parametrize(
    ("body", "expected", "options"),
    [
        ("print(square(6) + 6)", b"42\n", ["--release"]),
        ('print("Hello, 世界!")', "Hello, 世界!\n".encode(), []),
        ('print("before")\n    assert False, "stop here"', b"before\n", []),
    ],
)
def test_wasi_runs_like_native(tmp_path: Path, body: str, expected: bytes, options: list[str]):
    """Local imports, output and explicit stops have the same meaning under WASI."""
    require_target("wasm32-wasip1")
    node = shutil.which("node")
    if not node:
        pytest.skip("Node.js is not installed")
    (tmp_path / "maths.crn").write_text("def square(x: int) -> int:\n    return x * x\n")
    source = tmp_path / "main.crn"
    source.write_text(f"from .maths import square\n\ndef main():\n    {body}\n", encoding="utf-8")
    output = tmp_path / "test output.wasm"
    build = [*COMMAND, "wasm", source, "--target", "wasm32-wasip1", "-o", output, *options]
    built = subprocess.run(build, capture_output=True, encoding="utf-8")
    assert built.returncode == 0, built.stderr
    assert Path(built.stdout.strip()) == output

    native = subprocess.run([*COMMAND, "run", *options, source], capture_output=True)
    wasm = subprocess.run(
        [node, "--no-warnings", "-e", WASI, output.name],
        cwd=tmp_path,
        capture_output=True,
        timeout=30,
    )
    assert wasm.stdout == native.stdout == expected
    assert wasm.stderr == native.stderr
    assert wasm.returncode == native.returncode
    if "assert False" in body:
        assert wasm.returncode != 0 and b"main.crn:5: stop here" in wasm.stderr
    else:
        assert wasm.returncode == 0
