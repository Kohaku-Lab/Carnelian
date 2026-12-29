"""Interrupt a compiled program and observe its cleanup and exit status."""

import os
import signal
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from programs import ROOT

PROGRAM = """
from std.signal import interrupted
from std.time import sleep


def main():
    assert not interrupted()
    print("ready")
    try:
        while not interrupted():
            sleep(0.01)
    finally:
        print("cleanup")
    while interrupted():
        sleep(0.01)
"""


def test_first_interrupt_allows_cleanup_and_second_exits(folder: Path):
    """Send interrupts to an isolated child, not the launcher or the test runner."""
    source = folder / "main.crn"
    source.write_text(PROGRAM, encoding="utf-8")
    rust = folder / "main.rs"
    subprocess.run([sys.executable, "-m", "carnelian", "build", source, "-o", rust], check=True)
    library = (ROOT / "src/carnelian-std").as_posix()
    manifest = f"""[package]
name = "interrupts"
version = "0.0.0"
edition = "2021"

[[bin]]
name = "interrupts"
path = "main.rs"

[dependencies]
carnelian-std = {{ path = "{library}", features = ["signal"] }}
"""
    (folder / "Cargo.toml").write_text(manifest, encoding="utf-8")
    target = folder / "target"
    subprocess.run(["cargo", "build", "--quiet", "--target-dir", target], cwd=folder, check=True)

    windows = os.name == "nt"
    event = signal.CTRL_BREAK_EVENT if windows else signal.SIGINT
    flags = subprocess.CREATE_NEW_PROCESS_GROUP if windows else 0
    program = target / "debug" / ("interrupts.exe" if windows else "interrupts")
    with (
        ThreadPoolExecutor(1) as reader,
        subprocess.Popen(
            [program], stdout=subprocess.PIPE, text=True, creationflags=flags
        ) as child,
    ):
        try:
            assert reader.submit(child.stdout.readline).result(timeout=10) == "ready\n"
            child.send_signal(event)
            assert reader.submit(child.stdout.readline).result(timeout=10) == "cleanup\n"
            child.send_signal(event)
            assert child.wait(timeout=10) == 130
        finally:
            if child.poll() is None:
                child.kill()
