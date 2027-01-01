# Contributing

Carnelian is early. Reports of programs that go wrong help most.

## Report a problem

Open an [issue](https://github.com/Kohaku-Lab/Carnelian/issues/new/choose). These are the ones we want to hear about first:

1. A program prints something wrong. What does it print, and what did you expect?
2. `carnelian check` is happy, and the Rust does not compile.
3. The compiler itself crashes.
4. A message is hard to understand, or its repair does not work.

Please add the smallest `.crn` file that shows it, the whole output, your system, and what `carnelian --version` and
`rustc --version` print.

Something that could harm a user goes to a [private report](SECURITY.md), not into an issue.

## Propose something

Open an issue before you write code for a new feature. Show a program that you want to write, and what you have to write today.
The [principles](docs/internals/design.md) say how we decide.

## Change something

```sh
git clone https://github.com/Kohaku-Lab/Carnelian
cd Carnelian
python -m venv .venv           # or python3
source .venv/bin/activate      # on Windows: .venv\Scripts\activate
pip install -e ".[dev]"
```

You need Rust, Python and Git, as [Install](docs/start/install.md#what-you-need) says. On Linux, the tests also need a C
compiler and the development files of OpenSSL and Python. On Debian and Ubuntu that is
`sudo apt install build-essential pkg-config libssl-dev python3-dev python3-venv`.

The install builds the compiler for Python. Run it again after a change of the Rust source.

Before you open a pull request:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --all-features
black --check src tests
ruff check src tests
pytest
```

`pytest` takes long, as it builds many programs and extension modules. In a new clone on a workstation with Windows, `cargo test`
took about 5 minutes and `pytest` about 41. While you work, run only the tests that your change touches, such as
`pytest tests/python/test_both.py`.
`pytest -n 4 --dist loadgroup` runs four tests at a time. Each process builds in a folder of its own, so it needs more disk.

- A rule needs a program that keeps it and one that breaks it.
- What you add to the language also goes into the [grammar](docs/language/grammar.md) and the page of the [language guide](docs/language/README.md).
- Comments say what the code does. Why it does so stands in [`docs/internals/`](docs/internals/README.md).
- Code, comments and documents are in English.

[Inside the compiler](docs/internals/README.md) explains the stages, and which files a new method or a new syntax touches.

| Folder | What is there |
|---|---|
| `src/carnelian-rust/` | the compiler |
| `src/carnelian-rust/stdlib/` | the standard library, written in Carnelian |
| `src/carnelian-std/` | a small crate that compiled programs use |
| `src/carnelian-binding/`, `src/carnelian/` | the Python package |
| `editors/vscode/` | the extension for VS Code |
| `tests/` | tests of the compiler and the package, and programs with their expected results |

Contributions are under the [Apache License 2.0](LICENSE), like the rest.
