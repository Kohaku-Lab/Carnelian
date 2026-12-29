"""Present five compiler catches and check the repairs against live runs."""

import argparse
import os
import shutil
import subprocess
import sys
from dataclasses import dataclass
from difflib import unified_diff
from pathlib import Path

HERE = Path(__file__).resolve().parent


@dataclass(frozen=True)
class Scene:
    """One Python surprise and the evidence for its repair."""

    folder: str
    title: str
    surprise: str
    diagnostic: str
    hint: str
    output: str


SCENES = (
    Scene(
        "01_missing_variant",
        "The disappearing receipt",
        "A refund falls through the match. The customer gets None.",
        "there is no case for `Payment.Refunded`",
        "case Payment.Refunded:",
        "Refund on its way.\n",
    ),
    Scene(
        "02_accidental_mutation",
        "The leaderboard rewrites history",
        "Sorting for the podium changes round one from 17 to 42.",
        "`scores` belongs to the caller, who would see the change",
        "mutable scores: list[int]",
        "Podium: [42, 31, 17]\nRound history: [17, 42, 8, 31]\n",
    ),
    Scene(
        "03_ignored_failure",
        "The 3 AM deploy",
        "Parsing the JSON setting can raise JsonError, and the failure is ignored.",
        "this may raise `JsonError`, and nothing says what happens then",
        "parse(setting) or raise",
        "Night shift workers: 2\n",
    ),
    Scene(
        "04_aliasing_trap",
        "One guest, two booths",
        "Both rows point to the same list. Ada gets two booths.",
        "`row` is also in `rows`, and both would change",
        "rows = clone(rows)",
        "Front booths: ['open', 'open']\nBack booths: ['open', 'Ada']\n",
    ),
    Scene(
        "05_unchecked_none",
        "The walk-in who broke check-in",
        "std.seq.find returns None for B2, then `.upper()` would fail",
        "this may be None, which has no `upper`",
        "if name is not None:",
        "A1 ADA\nGUEST\n",
    ),
)


def command() -> list[str]:
    """Find the active environment's CLI, the checkout's CLI, or fall back to module execution."""
    active = Path(sys.executable).parent
    local = HERE.parents[2] / ".venv" / ("Scripts" if os.name == "nt" else "bin")
    executable = (
        shutil.which("carnelian", path=str(active))
        or shutil.which("carnelian")
        or shutil.which("carnelian", path=str(local))
    )
    return [executable] if executable else [sys.executable, "-m", "carnelian"]


def invoke(
    cli: list[str], folder: Path, action: str, file: str | list[str], status: int = 0
) -> str:
    """Run one command and check its exit status."""
    arguments = [file] if isinstance(file, str) else file
    result = subprocess.run(
        [*cli, action, *arguments], cwd=folder, capture_output=True, encoding="utf-8"
    )
    if result.returncode != status:
        raise RuntimeError(
            f"{folder.name}: carnelian {action} {file} returned {result.returncode}, "
            f"expected {status}\n{result.stdout}{result.stderr}"
        )
    return result.stdout + result.stderr if status else result.stdout


def present(cli: list[str], scene: Scene, number: int, verify: bool, color: bool) -> None:
    """Show the source, compiler response, patch and repaired program's output."""
    folder = HERE / scene.folder
    interactive = not verify and sys.stdin.isatty() and sys.stdout.isatty()

    def show(text: str, style: str = "") -> None:
        """Print one part of the card during a presentation."""
        if not verify:
            print(f"\033[{style}m{text}\033[0m" if color and style else text, flush=True)

    before = (folder / "buggy.crn").read_text(encoding="utf-8")
    after = (folder / "fixed.crn").read_text(encoding="utf-8")

    progress = "◆" * number + "◇" * (len(SCENES) - number)
    show(f"\n  {progress}   {number:02} / {len(SCENES):02}   {scene.title}  ", "1;97;41")
    show("━" * 70, "31")
    show(before.rstrip())

    if interactive:
        input("\n  Spot the bug? Press Enter to reveal ▸ ")
    show(f"\n  PYTHON  →  {scene.surprise}", "1;33")

    show("\n  ✕  carnelian check buggy.crn", "1;91")
    message = invoke(cli, folder, "check", "buggy.crn", 1)
    for expected in (scene.diagnostic, scene.hint):
        if expected not in message:
            raise RuntimeError(f"{scene.folder}: missing {expected!r}\n{message}")
    show(message.rstrip())

    show("\n  Δ  buggy.crn → fixed.crn", "1;96")
    patch = unified_diff(before.splitlines(), after.splitlines(), n=1, lineterm="")
    for line in list(patch)[2:]:
        show(line, {"+": "92", "-": "91", "@": "2"}.get(line[:1], ""))

    invoke(cli, folder, "format", ["--check", "fixed.crn"], status=0)
    show("\n  ✓  carnelian format --check fixed.crn", "1;92")
    invoke(cli, folder, "check", "fixed.crn")
    show("  ✓  carnelian check fixed.crn", "1;92")

    show("  ▶  carnelian run fixed.crn", "1;96")
    output = invoke(cli, folder, "run", "fixed.crn")
    if output != scene.output:
        raise RuntimeError(f"{scene.folder}: expected {scene.output!r}, got {output!r}")
    show(output.rstrip(), "1;92")

    if interactive and number < len(SCENES):
        input("\n  Press Enter for the next bug ▸ ")


def main() -> None:
    """Step through the reel on a terminal or verify all five scenes unattended."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--no-color", action="store_true", help="omit ANSI styles")
    parser.add_argument("--verify", action="store_true", help="check all scenes quietly")
    args = parser.parse_args()
    color = not args.no_color and not os.environ.get("NO_COLOR") and sys.stdout.isatty()
    cli = command()

    if not args.verify:
        print("  CARNELIAN  /  5 Python Bugs Caught Before Runtime")
    for number, scene in enumerate(SCENES, 1):
        present(cli, scene, number, args.verify, color)
        if args.verify:
            print(f"PASS  {scene.folder}")

    if not args.verify:
        print()
    print("5/5 caught before runtime  ·  5/5 repairs verified")


if __name__ == "__main__":
    try:
        main()
    except EOFError:
        print()
    except KeyboardInterrupt:
        print()
        sys.exit(130)
    except (OSError, RuntimeError) as error:
        sys.exit(f"Showreel failed: {error}")
