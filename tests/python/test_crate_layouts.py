"""Rust callers use the values, loans, and closure results of crate calls."""

import os
import subprocess
from pathlib import Path

from crates import LIBRARY, cargo_build, to_rust

MANIFEST = f"""[package]
name = "crate-layouts"
version = "0.0.0"
edition = "2021"

[workspace]

[dependencies]
carnelian-std = {{ path = "{LIBRARY}", features = ["own"] }}
chrono = "0.4"
clap = "4"
rayon = "1"
tokio = {{ version = "1", features = ["io-util"] }}
"""

PROGRAM = """from rust.clap import ArgGroup, Command
from rust.clap.error import Error
from rust.chrono import Days, NaiveDate
from rust.tokio.io import ReadBuf
from rust.rayon.slice import ChunksExact


def advance(mutable buffer: ReadBuf):
    buffer.advance(2)


def forward(mutable buffer: ReadBuf):
    advance(buffer)
    advance(buffer)


def remaining(chunks: ChunksExact[int]) -> list[int]:
    _ = chunks.remainder()
    return chunks.remainder()


def options():
    command = Command("tools").group(ArgGroup("files"))
    renamed = command.mut_group("files", lambda item: item)
    print(renamed.get_name())
    date = NaiveDate.from_ymd_opt(2024, 2, 28)
    assert date is not None
    _ = date.checked_add_days(Days(1))


def fail(error: Error):
    error.exit()
    print("still here")
"""

CALLER = """mod observed;

use rayon::slice::ParallelSlice;

fn main() {
    let mut data = [0; 5];
    let mut buffer = tokio::io::ReadBuf::new(&mut data);
    observed::forward(&mut buffer);
    assert_eq!(buffer.filled().len(), 4);
    let saved = {
        let values = [1, 2, 3, 4, 5];
        observed::remaining(&values.par_chunks_exact(3))
    };
    assert_eq!(&**saved.borrow(), &[4, 5]);
    observed::options();

    let error = clap::Error::raw(clap::error::ErrorKind::InvalidValue, "wrong tools");
    observed::fail(&std::rc::Rc::new(std::cell::RefCell::new(error)));
    println!("still here");
}
"""


def test_direct_rust_results_and_borrowed_arguments(tmp_path: Path):
    """The buffer changes twice, the returned slice survives its owner, and an exit ends it all."""
    src = tmp_path / "src"
    src.mkdir()
    (tmp_path / "Cargo.toml").write_text(MANIFEST, encoding="utf-8")
    (src / "main.rs").write_text(CALLER, encoding="utf-8")
    source = src / "observed.crn"
    source.write_text(PROGRAM, encoding="utf-8")
    (src / "observed.rs").write_text(to_rust(source), encoding="utf-8")
    binary = cargo_build(tmp_path) / ("crate-layouts.exe" if os.name == "nt" else "crate-layouts")

    result = subprocess.run([binary], capture_output=True, encoding="utf-8")
    assert (result.returncode, result.stdout.strip()) == (2, "tools")
    assert "wrong tools" in result.stderr
