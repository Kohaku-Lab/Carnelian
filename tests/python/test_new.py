"""End-to-end checks for `carnelian new` across all three project templates."""

import os
import re
import shutil
import subprocess
import sys
import tempfile
import venv
from pathlib import Path

from crates import TARGET, environment, into_target

ROOT = Path(__file__).resolve().parents[2]


def run(
    *command: str | Path, at: Path, extra_env: dict[str, str | None] | None = None
) -> subprocess.CompletedProcess:
    """Runs a command in a folder with the shared Cargo environment."""
    env = dict(environment())
    for key, value in (extra_env or {}).items():
        if value is None:
            env.pop(key, None)
        else:
            env[key] = value
    return subprocess.run(
        into_target([str(part) for part in command]),
        cwd=at,
        env=env,
        capture_output=True,
        encoding="utf-8",
        check=False,
    )


def use_this_source(project: Path) -> None:
    """Has a new project take the crates from this folder, and not from the web."""
    manifest = project / "Cargo.toml"
    text = manifest.read_text(encoding="utf-8")
    source = '{ git = "https://github.com/Kohaku-Lab/Carnelian" }'
    folders = {"carnelian": ROOT, "carnelian-std": ROOT / "src/carnelian-std"}

    for name, folder in folders.items():
        line = f"{name} = {source}"
        assert line in text, text
        text = text.replace(line, f'{name} = {{ path = "{folder.as_posix()}" }}')
    manifest.write_text(text, encoding="utf-8")


def venv_python(venv_dir: Path) -> Path:
    """The Python executable inside a freshly created virtual environment."""
    if os.name == "nt":
        return venv_dir / "Scripts" / "python.exe"
    return venv_dir / "bin" / "python"


def test_new_projects_build_and_run():
    """Creates program, library, and Python projects and runs their tools end to end."""
    base = TARGET / "projects" / "carnelian_new"
    shutil.rmtree(base, ignore_errors=True)
    base.mkdir(parents=True)

    # 1. Runnable program (default)
    made = run(sys.executable, "-m", "carnelian", "new", "demo-app", at=base)
    assert made.returncode == 0, made.stderr
    assert "carnelian run src/demo_app.crn" in made.stdout
    app = base / "demo-app"
    assert not (app / ".git").exists() and (app / ".gitignore").exists()
    use_this_source(app)

    ran = run(sys.executable, "-m", "carnelian", "run", "src/demo_app.crn", at=app)
    assert ran.returncode == 0 and ran.stdout == "Hello, demo-app!\n", ran.stderr

    tested = run("cargo", "test", "--quiet", at=app)
    assert tested.returncode == 0 and "1 passed" in tested.stdout, tested.stdout + tested.stderr

    cargo_ran = run("cargo", "run", "--quiet", at=app)
    assert cargo_ran.returncode == 0 and cargo_ran.stdout == "Hello, demo-app!\n", cargo_ran.stderr

    # 2. Rust library (--lib)
    made = run(sys.executable, "-m", "carnelian", "new", "demo-lib", "--lib", at=base)
    assert made.returncode == 0, made.stderr
    lib = base / "demo-lib"
    use_this_source(lib)

    tested = run("cargo", "test", "--quiet", at=lib)
    assert tested.returncode == 0 and "1 passed" in tested.stdout, tested.stdout + tested.stderr

    ejected = run(sys.executable, "-m", "carnelian", "eject", at=lib)
    assert ejected.returncode == 0 and not (lib / "build.rs").exists(), ejected.stderr
    assert (lib / "src/demo_lib.rs").exists()
    tested = run("cargo", "test", "--quiet", at=lib)
    assert tested.returncode == 0 and "1 passed" in tested.stdout, tested.stdout + tested.stderr

    # 3. Rust + Python package (--python)
    made = run(sys.executable, "-m", "carnelian", "new", "demo-py", "--python", at=base)
    assert made.returncode == 0, made.stderr
    py = base / "demo-py"
    use_this_source(py)

    tested = run("cargo", "test", "--quiet", at=py)
    assert tested.returncode == 0 and "1 passed" in tested.stdout, tested.stdout + tested.stderr

    # Verify generated Python & stub files match Black and Ruff.
    py_files = [py / "src/demo_py/__init__.py", py / "src/demo_py/_rs.pyi"]
    for tool in [["black", "--check", "--quiet"], ["ruff", "check"]]:
        checked = run(sys.executable, "-m", *tool, *py_files, at=ROOT)
        assert checked.returncode == 0, checked.stdout + checked.stderr

    # Build and install once with `maturin develop` into an isolated virtual environment.
    env_dir = base / "venv"
    use_uv = shutil.which("uv") is not None
    venv.EnvBuilder(with_pip=not use_uv).create(env_dir)
    command = [sys.executable, "-m", "maturin", "develop"]
    if use_uv:
        command.append("--uv")
    developed = run(
        *command,
        at=py,
        extra_env={"VIRTUAL_ENV": str(env_dir), "CONDA_PREFIX": None},
    )
    assert developed.returncode == 0, developed.stdout + developed.stderr

    imported = run(
        venv_python(env_dir),
        "-c",
        "import demo_py; print(demo_py.greet('python'))",
        at=base,
    )
    assert imported.returncode == 0 and imported.stdout == "Hello, python!\n", imported.stderr


def test_shop_from_the_rust_guide(fixed_folder: Path):
    """The guide's Carnelian entry point calls a Rust module beside it."""
    guide = (ROOT / "docs/rust/cargo-project.md").read_text(encoding="utf-8")
    section = guide.split("## Your own Rust in a program")[1].split("\n## ")[0]
    catalog, declaration, program = re.findall(r"```(?:rust|python)\n(.*?)```", section, re.S)
    made = run(sys.executable, "-m", "carnelian", "new", "shop", at=fixed_folder)
    assert made.returncode == 0, made.stderr
    project = fixed_folder / "shop"
    use_this_source(project)

    src = project / "src"
    main = src / "main.rs"
    text = main.read_text(encoding="utf-8").replace("include!", declaration + "\ninclude!")
    main.write_text(text, encoding="utf-8")
    (src / "catalog.rs").write_text(catalog, encoding="utf-8")
    (src / "shop.crn").write_text(program, encoding="utf-8")
    ran = run("cargo", "run", "--quiet", at=project)
    assert ran.returncode == 0 and ran.stdout == "greentea\n", ran.stderr


def test_carnelian_and_rust_module_names(fixed_folder: Path):
    """Rust and Carnelian in one directory share one module namespace."""
    cli = [sys.executable, "-m", "carnelian"]
    made = run(*cli, "new", "parts", at=fixed_folder)
    assert made.returncode == 0, made.stderr
    project = fixed_folder / "parts"
    use_this_source(project)
    src = project / "src"
    main = src / "main.rs"
    start = main.read_text(encoding="utf-8").replace("//!", "//", 1)
    (src / "x.crn").write_text("def root() -> int:\n    return 20\n")
    (src / "x").mkdir()
    main.write_text("pub mod x;\n" + start)
    for rust in ("x.rs", "x/mod.rs"):
        other = src / rust
        other.write_text("")
        wrong = f"src/x.crn:1:1: name: `src/x.crn` and `src/{rust}` both define module `x`"
        for command in ([*cli, "check", "src/x.crn"], ["cargo", "check"]):
            failed = run(*command, at=project)
            assert failed.returncode != 0 and wrong in failed.stderr, failed.stderr
            assert "rename one file" in failed.stderr and "E0428" not in failed.stderr
        other.unlink()

    main.write_text('// mod x;\n/* pub mod x; */\nconst _: &str = r#"mod x;"#;\n' + start)
    unused = src / "x.rs"
    unused.write_text("")
    checked = run(*cli, "check", "src/x.crn", at=project)
    assert checked.returncode == 0, checked.stderr
    unused.unlink()

    (src / "x/y.crn").write_text("def leaf() -> int:\n    return 22\n")
    (src / "parts.crn").write_text(
        "from .x import root\nfrom .x.y import leaf\n\ndef main():\n    print(root() + leaf())\n"
    )
    for command in ([*cli, "run", "src/parts.crn"], ["cargo", "run", "--quiet"]):
        ran = run(*command, at=project)
        assert ran.returncode == 0 and ran.stdout == "42\n", ran.stderr

    (src / "model").mkdir()
    (src / "model/x.crn").write_text("def answer() -> int:\n    return 7\n")
    model = src / "model/mod.rs"
    model.write_text("")
    main.write_text(
        "pub mod model;\n"
        + start.replace("parts::main();", "parts::main(); assert_eq!(model::x::answer(), 7);")
    )
    missing = run("cargo", "check", at=project)
    include = 'include!(concat!(env!("OUT_DIR"), "/model/carnelian.rs"));'
    assert missing.returncode != 0 and include in missing.stderr, missing.stderr
    model.write_text(include + "\n")
    ran = run("cargo", "run", at=project)
    assert ran.returncode == 0 and ran.stdout == "42\n", ran.stderr
    assert include not in ran.stderr
    ejected = run(*cli, "eject", at=project)
    assert ejected.returncode == 0, ejected.stderr
    ran = run("cargo", "run", at=project)
    assert ran.returncode == 0 and ran.stdout == "42\n", ran.stderr


def test_freight_from_the_rust_guide(fixed_folder: Path):
    """The guide's Rust caller passes its own Ticket to a crate-level Carnelian function."""
    guide = (ROOT / "docs/rust/cargo-project.md").read_text(encoding="utf-8")
    section = guide.split("## Types from the Rust beside it")[1].split("\n## ")[0]
    model, declaration, program, main = re.findall(r"```(?:rust|python)\n(.*?)```", section, re.S)
    made = run(sys.executable, "-m", "carnelian", "new", "freight", "--lib", at=fixed_folder)
    assert made.returncode == 0, made.stderr
    project = fixed_folder / "freight"
    use_this_source(project)

    src = project / "src"
    lib = src / "lib.rs"
    text = lib.read_text(encoding="utf-8").replace("include!", declaration + "\ninclude!")
    lib.write_text(text, encoding="utf-8")
    (src / "model.rs").write_text(model, encoding="utf-8")
    (src / "freight.crn").write_text(program, encoding="utf-8")
    (src / "main.rs").write_text(main, encoding="utf-8")
    ran = run("cargo", "run", "--quiet", at=project)
    assert ran.returncode == 0 and ran.stdout == "Shipment 42\n", ran.stderr

    # An explicit Rust export wins over a Carnelian type of the same name.
    lib.write_text(text + "\npub use model::Ticket;\n", encoding="utf-8")
    for source in ["", "class Ticket:\n    number: int\n"]:
        (src / "freight.crn").write_text(source, encoding="utf-8")
        checked = run("cargo", "check", "--lib", "--quiet", at=project)
        assert checked.returncode == 0, checked.stderr


def test_new_program_tracebacks_and_eject():
    """`cargo run` prints Carnelian tracebacks on stops, keeps Rust panics, and survives eject."""
    with tempfile.TemporaryDirectory() as made_dir:
        tmp_path = Path(made_dir)
        made = run(sys.executable, "-m", "carnelian", "new", "demo-app", at=tmp_path)
        assert made.returncode == 0, made.stderr
        app = tmp_path / "demo-app"
        use_this_source(app)
        main_rs = app / "src/main.rs"
        assert "carnelian_tracebacks::install();" in main_rs.read_text(encoding="utf-8")

        (app / "src/demo_app.crn").write_text(
            "def pick(xs: list[int]) -> int:\n    return xs[3]\n\n"
            "def main():\n    print(pick([1]))\n",
            encoding="utf-8",
        )
        stopped = run("cargo", "run", "--quiet", at=app)
        assert stopped.returncode != 0
        assert stopped.stderr == (
            "Traceback (most recent call last):\n"
            "  src/demo_app.crn:5, in main\n"
            "  src/demo_app.crn:2, in pick\n"
            "src/demo_app.crn:2: there is no item 3 in a list of 1\n"
        ), stopped.stderr

        (app / "src/demo_app.crn").write_text(
            "def main():\n    print([3, 4, 5][::2])\n", encoding="utf-8"
        )
        ejected = run(sys.executable, "-m", "carnelian", "eject", at=app)
        assert ejected.returncode == 0, ejected.stderr
        assert "carnelian_tracebacks" not in main_rs.read_text(encoding="utf-8")
        cargo_after = run("cargo", "run", "--quiet", at=app)
        assert cargo_after.returncode == 0 and cargo_after.stdout == "[3, 5]\n", cargo_after.stderr

        rust_panic = tmp_path / "demo-rust-panic"
        made_rp = run(sys.executable, "-m", "carnelian", "new", "demo-rust-panic", at=tmp_path)
        assert made_rp.returncode == 0, made_rp.stderr
        use_this_source(rust_panic)
        rp_main = rust_panic / "src/main.rs"
        rp_main.write_text(
            rp_main.read_text(encoding="utf-8").replace(
                "demo_rust_panic::main();", 'panic!("rust only");'
            ),
            encoding="utf-8",
        )
        rp_ran = run("cargo", "run", "--quiet", at=rust_panic)
        assert rp_ran.returncode != 0
        assert "panicked at src" in rp_ran.stderr and "rust only" in rp_ran.stderr, rp_ran.stderr


def test_a_class_from_the_rust_guide(fixed_folder: Path):
    """The guide's Rust caller shares a player with a list and changes it."""
    guide = (ROOT / "docs/rust/types.md").read_text(encoding="utf-8")
    section = guide.split("## Calling a class from Rust")[1].split("\n## ")[0]
    program, main = re.findall(r"```(?:rust|python)\n(.*?)```", section, re.S)
    made = run(sys.executable, "-m", "carnelian", "new", "team", "--lib", at=fixed_folder)
    assert made.returncode == 0, made.stderr
    project = fixed_folder / "team"
    use_this_source(project)

    (project / "src/team.crn").write_text(program, encoding="utf-8")
    (project / "src/main.rs").write_text(main, encoding="utf-8")
    ran = run("cargo", "run", "--quiet", at=project)
    assert ran.returncode == 0 and ran.stdout == "70\n", ran.stderr
