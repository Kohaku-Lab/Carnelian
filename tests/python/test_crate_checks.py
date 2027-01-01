"""Crate imports in a Cargo source tree and in a standalone script beside it."""

import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from crates import LIBRARY, environment

SOURCE = "from rust.my_tools import size\n\ndef main():\n    print(size())\n"
PACKAGE = '[package]\nname = "shop"\nversion = "0.1.0"\nedition = "2021"\n'


def check(folder: Path, *sources: str, **extra: str) -> subprocess.CompletedProcess:
    """Check without going online."""
    return subprocess.run(
        [sys.executable, "-m", "carnelian", "check", *sources],
        cwd=folder,
        capture_output=True,
        encoding="utf-8",
        env=environment() | {"CARGO_NET_OFFLINE": "true"} | extra,
    )


def online(folder: Path, extra: dict[str, str]) -> subprocess.CompletedProcess:
    """Check a script whose crate may have to be fetched."""
    return check(folder, "script.crn", CARGO_NET_OFFLINE="false", **extra)


def shop(folder: Path) -> Path:
    """A Cargo binary with its Carnelian files in app, not src."""
    (folder / "app").mkdir(parents=True)
    (folder / "src").mkdir()
    (folder / "src/main.rs").write_text("fn main() {}")
    (folder / "app/shop.crn").write_text(SOURCE)
    (folder / "build.rs").write_text('fn main() { carnelian::build("app"); }')
    manifest = folder / "Cargo.toml"
    manifest.write_text(PACKAGE)
    return manifest


def test_a_missing_dependency_is_not_a_standalone_import(tmp_path: Path):
    """Only files under the build call use project dependencies."""
    manifest = shop(tmp_path)
    manifest.write_text(PACKAGE + '[dependencies]\nother = { path = "missing" }\n')
    text = 'from rust.regex import Regex\n\ndef main():\n    pattern = Regex("a") or stop\n'
    (tmp_path / "app/shop.crn").write_text(text)
    (tmp_path / "script.crn").write_text(text)
    checked = check(tmp_path, "app/shop.crn")
    assert checked.returncode == 1, checked.stderr
    assert checked.stderr.count("this project does not use the crate `regex`") == 1
    assert "cargo add regex" in checked.stderr and "no function" not in checked.stderr
    other = check(tmp_path, "script.crn")
    assert other.returncode == 0, other.stderr

    (tmp_path / "build.rs").write_text('fn main() { let dir = "app"; carnelian::build(dir); }')
    assert "cargo add regex" in check(tmp_path, "script.crn").stderr


def test_cargo_may_write_in_colors(tmp_path: Path):
    """What cargo says is read, also where the environment asks for colors."""
    text = 'from rust.regex import Regex\n\ndef main():\n    pattern = Regex("a") or stop\n'
    (tmp_path / "script.crn").write_text(text + '    print(pattern.is_match("a"))\n')
    checked = check(tmp_path, "script.crn", CARGO_TERM_COLOR="always")
    assert (checked.returncode, checked.stderr) == (0, "")


def test_several_processes_look_into_a_new_crate_at_once(tmp_path: Path):
    """Nobody reads what another one has not finished, and no draft is left."""
    (tmp_path / "script.crn").write_text(
        'from rust.either import Either\n\ndef main():\n    print("ok")\n'
    )
    here = dict.fromkeys(("TMPDIR", "TEMP", "TMP"), str(tmp_path))
    with ThreadPoolExecutor(4) as workers:
        done = list(workers.map(lambda _: online(tmp_path, here), range(4)))

    assert [(one.returncode, one.stderr) for one in done] == [(0, "")] * 4
    kept = [path.name for path in (tmp_path / "carnelian-crates").glob("either-*/either.json*")]
    assert kept == ["either.json"]


def test_check_names_missing_features_only_for_project_sources(tmp_path: Path):
    """The same file can be a project module or an independent script."""
    manifest = shop(tmp_path)
    line = f'carnelian-std = {{ path = "{LIBRARY}" }}'
    manifest.write_text(f"{PACKAGE}\n[dependencies]\n{line}\n", encoding="utf-8")
    source = """def rows(mutable items: list[own list[int]]):
    first = items[0]
    first.append(1)
    print(items[0][0])
"""
    (tmp_path / "app/grid.crn").write_text(source)
    (tmp_path / "app/shop.crn").write_text("from .grid import rows\n")
    (tmp_path / "script.crn").write_text(source)
    subprocess.run(
        ["cargo", "generate-lockfile", "--offline"], cwd=tmp_path, env=environment(), check=True
    )

    missing = check(tmp_path, "app/shop.crn")
    assert missing.returncode == 1
    assert missing.stderr == (
        'carnelian: in Cargo.toml, give `carnelian-std` these features: features = ["own"]\n'
    )
    for left_over in ["", "not-a-real-target"]:
        same = check(tmp_path, "app/shop.crn", TARGET=left_over)
        assert (same.returncode, same.stderr) == (1, missing.stderr)
    both = check(tmp_path, "app/shop.crn", "app/grid.crn")
    assert (both.returncode, both.stderr) == (1, missing.stderr)
    script = check(tmp_path, "script.crn")
    assert script.returncode == 0, script.stderr

    enabled = line[:-2] + ', features = ["own"] }'
    manifest.write_text(f"{PACKAGE}\n[dependencies]\n{enabled}\n", encoding="utf-8")
    repaired = check(tmp_path, "app/shop.crn")
    assert repaired.returncode == 0, repaired.stderr


def test_path_dependency_without_build_script(tmp_path: Path):
    """A standalone file uses the local library even with an empty Cargo registry."""
    manifest = shop(tmp_path)
    (tmp_path / "build.rs").unlink()
    manifest.write_text(PACKAGE + '[dependencies]\nmy_tools = { path = "tools" }\n')
    tools = tmp_path / "tools"
    (tools / "src").mkdir(parents=True)
    (tools / "Cargo.toml").write_text(PACKAGE.replace('"shop"', '"my_tools"'))
    (tools / "src/lib.rs").write_text("pub fn size() -> i64 { 5 }")

    checked = check(tmp_path, "app/shop.crn", CARGO_HOME=str(tmp_path / "empty"))
    assert checked.returncode == 0, checked.stderr


def test_workspace_alias_and_target_dependency(tmp_path: Path):
    """A renamed dependency uses its Rust name and the chosen local version."""
    manifest = shop(tmp_path / "shop")
    tools = tmp_path / "tools"
    (tools / "src").mkdir(parents=True)
    (tools / "Cargo.toml").write_text(PACKAGE.replace('"shop"', '"products"'))
    code = tools / "src/lib.rs"
    code.write_text("pub fn size() -> i64 { 5 }")
    (tmp_path / "Cargo.toml").write_text(
        '[workspace]\nmembers = ["shop", "tools"]\nresolver = "2"\n'
        '[workspace.dependencies]\nmy-tools = { package = "products", path = "tools" }\n'
    )
    manifest.write_text(
        PACKAGE + "[target.'cfg(any(unix, windows))'.dependencies]\nmy-tools.workspace = true\n"
    )
    source = manifest.parent / "app/shop.crn"
    source.write_text(SOURCE.replace("my_tools", "products"))
    old = check(manifest.parent, "app/shop.crn")
    assert old.returncode == 1 and "from rust.my_tools import" in old.stderr
    assert "cargo add" not in old.stderr

    source.write_text(SOURCE)
    checked = check(manifest.parent, "app/shop.crn")
    assert checked.returncode == 0, checked.stderr
    code.write_text("pub fn size() -> UnknownType { todo!() }")
    broken = check(manifest.parent, "app/shop.crn")
    assert broken.returncode == 1 and "UnknownType" in broken.stderr, broken.stderr
    assert "could not check the crate" in broken.stderr and "no function" not in broken.stderr


def test_a_failed_manifest_or_resolution_is_not_success(tmp_path: Path):
    """Cargo's reason survives invalid TOML and an unavailable package offline."""
    manifest = shop(tmp_path)
    manifest.write_text(PACKAGE + "[dependencies\n")
    invalid = check(tmp_path, "app/shop.crn")
    assert invalid.returncode == 1 and "Cargo.toml" in invalid.stderr, invalid.stderr
    manifest.write_text(PACKAGE + '[dependencies]\nmy_tools = "0.1"\n')
    offline = check(tmp_path, "app/shop.crn", CARGO_HOME=str(tmp_path / "empty"))
    assert offline.returncode == 1 and "offline" in offline.stderr, offline.stderr
    assert "could not check the crate `my_tools`" in offline.stderr
