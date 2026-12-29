"""Time the same program in Python and as optimized Rust, checking the output first."""

import subprocess
import sys
import tempfile
import time
from pathlib import Path

SOURCE = Path(__file__).with_name("fractal.crn")
IN_PYTHON = "import runpy, sys; runpy.run_path(sys.argv[1])['main']()"


def compare(program: Path) -> None:
    """Compare the pictures and checksums, then report elapsed times including startup."""
    commands = {
        "Python": [sys.executable, "-X", "utf8", "-c", IN_PYTHON, SOURCE],
        "Carnelian": [program],
    }
    reference = None
    times = {}
    for name, command in commands.items():
        runs = []
        for _ in range(3):
            start = time.perf_counter()
            output = subprocess.check_output(command)
            runs.append(time.perf_counter() - start)

            lines = output.replace(b"\r\n", b"\n")
            if reference is None:
                reference = lines
            elif lines != reference:
                raise SystemExit(f"{name} output differs from the first Python run")
        times[name] = min(runs)

    print("Pictures and checksums agree. Best of three:")
    for name, seconds in times.items():
        print(f"{name}: {seconds:.3f} s")


def main() -> None:
    """Build the optimized program in a temporary directory and time both versions."""
    with tempfile.TemporaryDirectory() as folder:
        rust = Path(folder) / "fractal.rs"
        program = Path(folder) / "fractal.exe"
        subprocess.run([sys.executable, "-m", "carnelian", "build", SOURCE, "-o", rust], check=True)
        subprocess.run(["rustc", "--edition", "2021", "-O", rust, "-o", program], check=True)
        compare(program)


if __name__ == "__main__":
    main()
