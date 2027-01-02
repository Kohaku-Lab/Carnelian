"""Time the README example, an equivalent Python program and handwritten Rust.

python tests/speed/orbits.py [ROUNDS]
"""

import contextlib
import io
import os
import platform
import re
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tests" / "python"))

from as_python import as_python  # noqa: E402

WARMUPS = 2
OPTIONS = ["--edition=2021", "-C", "opt-level=3", "-C", "codegen-units=1"]
TIMER = """fn main() {
    let start = std::time::Instant::now();
    example();
    eprintln!("{}", start.elapsed().as_nanos());
}
"""


def compile_rust(folder: Path, name: str, source: str) -> Path:
    """Time main itself, not compilation, loading the executable or shutting down."""
    if source.count("fn main() {") != 1:
        raise ValueError(f"expected one main in {name}")
    program = folder / f"{name}.rs"
    program.write_text(
        source.replace("fn main() {", "fn example() {") + "\n" + TIMER, encoding="utf8"
    )
    exe = folder / (name + (".exe" if os.name == "nt" else ""))
    subprocess.run(["rustc", *OPTIONS, program, "-o", exe], check=True, cwd=folder)
    return exe


def timed(exe: Path) -> tuple[str, int]:
    """The printed positions and the program's own elapsed time."""
    run = subprocess.run([exe], capture_output=True, check=True, encoding="utf8")
    return run.stdout, int(run.stderr.strip())


def main():
    """Rotate the order and reverse it every other round. Check every output."""
    rounds = int(sys.argv[1]) if len(sys.argv) > 1 else 12
    if rounds < 1:
        raise ValueError("ROUNDS must be positive")
    readme = (ROOT / "README.md").read_text(encoding="utf8")
    samples = re.findall(r"^```python\n(.*?)^```$", readme, re.MULTILINE | re.DOTALL)
    source = next(block for block in samples if "def advance(" in block and "class Body:" in block)
    python = as_python(source.replace("from std.math import", "from math import"))
    hand = Path(__file__).with_suffix(".rs").read_text(encoding="utf8")

    def interpreted() -> tuple[str, int]:
        with contextlib.redirect_stdout(io.StringIO()) as stream:
            start = time.perf_counter_ns()
            python.main()
            elapsed = time.perf_counter_ns() - start
        return stream.getvalue(), elapsed

    print(
        platform.platform(),
        platform.machine(),
        platform.processor(),
        os.cpu_count(),
        "logical CPUs",
    )
    print(platform.python_implementation(), platform.python_version())
    print(subprocess.check_output(["rustc", "--version"], encoding="utf8").strip(), *OPTIONS)
    print(f"3 bodies, 365,000 steps; {WARMUPS} warmups, {rounds} interleaved rounds per program")
    print("Timing main including five lines of output; no compilation or process startup")
    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp)
        file = folder / "orbits.crn"
        file.write_text(source, encoding="utf8")
        command = [sys.executable, "-m", "carnelian", "build", file.name]
        rust = subprocess.check_output(command, cwd=folder, encoding="utf8")
        compiled = compile_rust(folder, "generated", rust)
        native = compile_rust(folder, "hand", hand)
        runs = {
            "Carnelian": lambda: timed(compiled),
            "Rust": lambda: timed(native),
            "Python": interpreted,
        }
        samples_ms: dict[str, list[float]] = {key: [] for key in runs}
        expected = None
        for i in range(-WARMUPS, rounds):
            start = (i // 2) % len(runs)
            order = list(runs)[start:] + list(runs)[:start]
            for key in reversed(order) if i % 2 else order:
                output, ns = runs[key]()
                if expected is None:
                    expected = output
                if output != expected or len(output.splitlines()) != 5:
                    raise ValueError(f"{key} printed {output!r}; expected {expected!r}")
                if i >= 0:
                    samples_ms[key].append(ns / 1_000_000)

    print(expected, end="")
    for name, values in samples_ms.items():
        samples = ", ".join(f"{ms:.3f}" for ms in values)
        print(f"{name:9} median {statistics.median(values):9.3f} ms [{samples}]")


if __name__ == "__main__":
    main()
