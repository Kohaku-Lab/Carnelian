# Carnelian

A statically typed language that reads like Python and compiles to Rust. A module written in it
is used from Rust and from Python alike, beside the `.rs` files that are already there.

**Status: early.** `carnelian build` turns one file with functions, classes and errors into Rust, and
`carnelian check` says what is wrong with it. Using a module from Python, and Rust crates from a module,
is not there yet. [The language](docs/language/README.md)
lists what works today.

This is how it reads:

```python
class User:
    name: str
    score: float
    active: bool = True

class ConfigError(Exception):
    pass

def top_names(users: list[User], limit: int = 10) -> list[str]:
    active = [u for u in users if u.active]
    active.sort(key=lambda u: u.score, reverse=True)
    return [u.name for u in active[:limit]]

def load_port(path: str) -> int raises ConfigError, ParseError:
    text = read_text(path) or raise ConfigError("cannot read the config")
    return int(text.strip()) or raise
```

## Layout

| Folder | What is there |
|---|---|
| `src/carnelian-rust/` | the compiler, one crate with a module for each stage |
| `src/carnelian-binding/` | the extension module, which lets Python call the compiler |
| `src/carnelian/` | the Python package |
| `tests/compiler/`, `tests/python/` | tests of the crate and of the package |
| `tests/corpus/` | programs with what they must become, or the message they must give |
| `tests/projects/` | whole projects that use Carnelian from Rust and from Python |
| `docs/language/` | what a program can say, and the grammar |
| `docs/internals/` | how the compiler works, and why |
| `examples/`, `editors/`, `scripts/` | as they say |

## Development

```
uv venv
uv pip install -e ".[dev]"
cargo test
pytest
```

The install builds the extension module, so run it again after a change of the Rust source.

## License

Apache-2.0
