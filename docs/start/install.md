# Install

Carnelian is not on PyPI or crates.io yet. You build it from source.

## What you need

- [Rust](https://rustup.rs) 1.97 or later, with `cargo`. On Windows its installer also asks for the C++ build tools of Visual Studio.
  Carnelian needs Rust each time it compiles a program, not only now.
- Python 3.11 or later. The command `carnelian` is a Python package.
- Git.

## Build it

```sh
git clone https://github.com/Kohaku-Lab/Carnelian
cd Carnelian
python -m venv .venv           # or python3
source .venv/bin/activate      # on Windows: .venv\Scripts\activate
pip install .
```

On many Linux systems the command is `python3`, until the environment is active. With [uv](https://docs.astral.sh/uv/), `uv venv` and `uv pip install .` do the same.

Check that it works:

```sh
carnelian --version
carnelian run examples/language/enums/enums.crn
```

The command is there while the environment is active. To use it from another folder, activate the same environment first.

## Update it

```sh
git pull
pip install .
```

## In an editor

The [extension for VS Code](../../editors/vscode/README.md) is built from source, too. Other editors can start `carnelian serve`.

Next: [your first program](first-program.md).
