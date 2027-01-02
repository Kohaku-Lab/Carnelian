"""Marks the answers in one folder: `python mark.py answers/round-3/astra3`."""

import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).parent
KINDS = [".crn", ".rs", ".py"]
MANIFEST = """[package]
name = "exam"
version = "0.1.0"
edition = "2021"

[[bin]]
name = "exam"
path = "main.rs"

[dependencies]
serde = { version = "1", features = ["derive"] }
serde_json = "1"
rusqlite = { version = "*", features = ["bundled"] }
"""


def command(answer: Path, folder: Path) -> list[str]:
    """What runs an answer. For one in Rust, a project is written into the folder."""
    if answer.suffix == ".py":
        return [sys.executable, "-X", "utf8", str(answer)]
    if answer.suffix == ".crn":
        return [sys.executable, "-m", "carnelian", "run", "--release", str(answer)]

    (folder / "Cargo.toml").write_text(MANIFEST, encoding="utf-8")
    (folder / "main.rs").write_bytes(answer.read_bytes())
    return ["cargo", "run", "--release", "-q", "--manifest-path", str(folder / "Cargo.toml")]


def main():
    answers = Path(sys.argv[1])
    solved = 0
    tasks = sorted((HERE / "tasks").iterdir())

    with tempfile.TemporaryDirectory() as folder:
        for task in tasks:
            found = [path for path in answers.glob(f"{task.name}.*") if path.suffix in KINDS]
            wrong = [] if found else ["no answer"]
            for case in sorted((task / "cases").glob("*.in")) if found else []:
                done = subprocess.run(
                    command(found[0], Path(folder)), input=case.read_bytes(), capture_output=True
                )
                given = done.stdout.decode(errors="replace").replace("\r\n", "\n")
                if given != case.with_suffix(".out").read_text("utf-8"):
                    wrong.append(case.stem)

            solved += not wrong
            print(f"{task.name:20} {'wrong: ' + ', '.join(wrong) if wrong else 'right'}")
    print(f"{solved} of {len(tasks)}")


main()
