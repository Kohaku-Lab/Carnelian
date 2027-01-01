"""Call the same Carnelian library through its Node, WebAssembly and C interfaces."""

import os
import shutil
import subprocess
import sys
import tomllib
from pathlib import Path

import pytest
from crates import cargo_build
from test_wasm import require_target

ROOT = Path(__file__).resolve().parents[2]
EXAMPLE = ROOT / "examples" / "other_languages"
WASM = "wasm32-unknown-unknown"
EXPECTED = "Tea x2: 300\nCafé x1: 95\nTotal: 395 cents\nInvalid order on line 2\n"


@pytest.fixture(scope="module")
def projects(tmp_path_factory: pytest.TempPathFactory) -> Path:
    """Build the example with its own lockfiles outside the checkout."""
    folder = tmp_path_factory.mktemp("bindings")
    skip = shutil.ignore_patterns("target", "Cargo.lock", "shop.node", "node", "web", "__pycache__")
    shutil.copytree(EXAMPLE, folder, ignore=skip, dirs_exist_ok=True)

    manifest = folder / "shop/Cargo.toml"
    text = manifest.read_text(encoding="utf-8").replace("../../..", ROOT.as_posix())
    manifest.write_text(text, encoding="utf-8")
    return folder


def test_other_languages_page():
    """Each complete file on the page matches the source used in the builds below."""
    page = (ROOT / "docs/rust/other-languages.md").read_text(encoding="utf-8")
    for folder in ("shop", "native", "wasm", "ffi"):
        project = EXAMPLE / folder
        files = [project / "Cargo.toml"]
        if folder != "ffi":
            files.extend(project.glob("*.rs"))
            files.extend((project / "src").glob("*.*"))
        for file in files:
            assert file.read_text(encoding="utf-8") in page, file
    for file in ("use.cjs", "wasm/index.html"):
        assert (EXAMPLE / file).read_text(encoding="utf-8") in page
    assert EXPECTED in page


def run(*args: str | Path):
    """The caller prints both the receipt and the error from the second call."""
    result = subprocess.run(
        args, cwd=EXAMPLE, capture_output=True, encoding="utf-8", timeout=30, check=False
    )
    assert result.returncode == 0, result.stderr
    assert result.stdout == EXPECTED


def library(name: str) -> str:
    """The filename of a cdylib on this platform."""
    if os.name == "nt":
        return f"{name}.dll"
    return f"lib{name}.dylib" if sys.platform == "darwin" else f"lib{name}.so"


def test_c_receipt(projects: Path):
    """ctypes reads and releases both the successful and the failed reply."""
    target = cargo_build(projects / "ffi")
    run(sys.executable, "-X", "utf8", "ffi/use.py", target / library("shop_c"))


@pytest.fixture
def node() -> str:
    """Node.js for the native and WebAssembly callers."""
    executable = shutil.which("node")
    if not executable:
        pytest.skip("Node.js is not installed")
    return executable


def test_node_receipt(node: str, projects: Path, tmp_path: Path):
    """Node loads a native addon and catches a JavaScript Error."""
    target = cargo_build(projects / "native")
    addon = tmp_path / "shop.node"
    shutil.copyfile(target / library("shop_node"), addon)
    run(node, "use.cjs", addon)


def test_wasm_receipt(node: str, projects: Path, tmp_path: Path):
    """Node loads the wasm-bindgen package and catches the same Error."""
    tool = shutil.which("wasm-bindgen")
    if not tool:
        pytest.skip("wasm-bindgen is not installed")
    require_target(WASM)
    project = projects / "wasm"
    manifest = tomllib.loads((project / "Cargo.toml").read_text(encoding="utf-8"))
    version = manifest["dependencies"]["wasm-bindgen"].removeprefix("=")
    if subprocess.check_output([tool, "--version"], text=True).strip() != f"wasm-bindgen {version}":
        pytest.skip(f"wasm-bindgen {version} is not installed")

    target = cargo_build(project, "--target", WASM)
    binary = target.parent / WASM / target.name / "shop_web.wasm"
    subprocess.run(
        [tool, "--target", "nodejs", "--out-dir", tmp_path, "--out-name", "shop", binary],
        check=True,
    )
    run(node, "use.cjs", tmp_path / "shop.js")
