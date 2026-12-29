"""Runs one `fractal.crn` in plain Python and as a native program, and compares the two."""

import argparse
import subprocess
import sys
import tempfile
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
SOURCE = HERE / "fractal.crn"
MANIFEST = HERE.parents[2] / "Cargo.toml"

# All that Python needs: read the file as it is, and call its `main`.
IN_PYTHON = "import runpy, sys; runpy.run_path(sys.argv[1])['main']()"

# The function of the generated Rust that the time goes into.
SHOWN = "pub fn steps_inside"


def run(*command: str | Path) -> bytes:
    """What a command prints. One that fails ends the benchmark with what it says."""
    ran = subprocess.run(command, capture_output=True, check=False)
    if ran.returncode != 0:
        said = ran.stderr.decode("utf-8", "replace")
        raise SystemExit(f"{Path(command[0]).name} failed:\n{said}")
    return ran.stdout


def timed(*command: str | Path) -> tuple[float, bytes]:
    """The seconds that a command takes from its start to its end, and what it prints."""
    started = time.perf_counter()
    printed = run(*command)
    return time.perf_counter() - started, printed


def fastest(times: int, *command: str | Path) -> tuple[float, bytes]:
    """The shortest of several runs, which other work on the machine disturbed least."""
    runs = [timed(*command) for _ in range(times)]
    if len({printed for _, printed in runs}) != 1:
        raise SystemExit("two runs of the same program print different things")
    return min(runs)


def build(folder: Path) -> tuple[float, float, Path, str]:
    """The seconds for Carnelian and for rustc, the native program, and its Rust."""
    carnelian = ["cargo", "run", "--quiet", "--manifest-path", MANIFEST, "--"]
    rust, program = folder / "fractal.rs", folder / "fractal.exe"

    # The compiler itself is built first, so that this is not counted.
    run(*carnelian, "--version")

    to_rust, _ = timed(*carnelian, "build", SOURCE, "-o", rust)
    to_native, _ = timed("rustc", "--edition", "2021", "-O", rust, "-o", program)
    return to_rust, to_native, program, rust.read_text(encoding="utf-8")


def excerpt(rust: str) -> str:
    """The function `SHOWN` of the generated Rust."""
    start = rust.index(SHOWN)
    return rust[start : rust.index("\n}\n", start) + 2]


def table(rows: list[tuple[str, float]]) -> str:
    """Names and seconds in a box."""
    width = max(len(name) for name, _ in rows)
    lines = [f"│ {name:<{width}} │ {seconds:7.3f} s │" for name, seconds in rows]
    rule = "─" * (width + 2)
    return "\n".join([f"┌{rule}┬───────────┐", *lines, f"└{rule}┴───────────┘"])


def main() -> None:
    """Builds, runs both, and prints the pictures, the times and a part of the Rust."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--times", type=int, default=3, help="runs of each; the fastest counts")
    times = max(1, parser.parse_args().times)

    with tempfile.TemporaryDirectory(prefix="dual-fractal-") as folder:
        to_rust, to_native, program, rust = build(Path(folder))
        native, from_native = fastest(times, program)
    python, from_python = fastest(times, sys.executable, "-X", "utf8", "-c", IN_PYTHON, SOURCE)

    # Windows ends a line that Python prints in another way.
    if from_python.replace(b"\r\n", b"\n") != from_native:
        raise SystemExit("FAIL: Python and the native program print different things")

    version = ".".join(str(part) for part in sys.version_info[:3])
    print(from_native.decode("utf-8"))
    print(f"Both printed the same {len(from_native):,} bytes. The fastest of {times}:\n")
    print(table([(f"Python {version}", python), ("Carnelian, native", native)]))
    print(f"\nThe same file, {python / native:.0f}× faster.")
    print(f"Built once: {to_rust:.2f} s for the Rust, {to_native:.2f} s for rustc -O.\n")
    print(f"The Rust where the time goes:\n\n{excerpt(rust)}")


if __name__ == "__main__":
    main()
