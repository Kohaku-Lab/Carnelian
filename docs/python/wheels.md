# Build a wheel

Start a package with `carnelian new shop --python`. In the new directory, with an active virtual environment:

```sh
maturin develop
maturin build --release
```

The first command installs a development build. The second makes a wheel for distribution.
`carnelian stubs users.crn -o _rs.pyi` writes the declarations for editors and type checkers.

For an [existing Cargo project](../rust/cargo-project.md), enable the `python` feature in `[tool.maturin]`.
`carnelian build` generates a `python` submodule for each module with exports. In a PyO3 `#[pymodule]` function,
call `users::python::add_to(module)` to register the exports of `users.crn`. See the
[complete package](../../tests/projects/rust_python/).

---

[For Python: all pages](README.md)
