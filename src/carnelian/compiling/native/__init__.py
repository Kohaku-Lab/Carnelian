"""Build from immutable evidence. Loading stays on the caller's side of the boundary."""

import importlib.util
import json
import os
import subprocess
import sys
from concurrent.futures import Future
from dataclasses import dataclass
from pathlib import Path
from tempfile import TemporaryFile

from carnelian._rs import specialization

from .. import BrokenLibrary, Conditional
from ..values import Unsupported
from .errors import boundary
from .translate import translate


@dataclass(frozen=True)
class Artifact:
    path: str
    module: str
    entry: str
    filename: str
    failures: tuple
    checks: tuple
    repaired: bool


def compile_module(text, rejected):
    """The child owns the project lock until atomic publication, even if its parent exits."""
    path, name = specialization(text, None, rejected)
    if os.path.isfile(path):
        return path, name
    # Each handle stays valid until its last owner closes it, even if the caller exits.
    root = Path(path).parents[2]
    with (
        TemporaryFile(dir=root) as request,
        TemporaryFile(dir=root) as reply,
        TemporaryFile(dir=root) as log,
    ):
        request.write(json.dumps(text).encode("ascii"))
        request.seek(0)
        result = subprocess.run(
            [sys.executable, "-B", "-P", "-m", "carnelian.compiling.worker"],
            stdin=request,
            stdout=reply,
            stderr=log,
        )
        if result.returncode:
            log.seek(0)
            detail = log.read().decode("utf8", "replace").strip().splitlines()
            why = detail[-1][:240] if detail else "the compiler exited early"
            raise Unsupported("check Rust and Cargo dependencies: " + why)
        reply.seek(0)
        return json.load(reply)


def prepare(request, entry_name="run_entry", rejected=None):
    """Build from syntax and types only, without executing or importing the source module."""
    text, failures, checks = translate(request, entry_name)
    try:
        if entry_name == "run_entry":
            path, name = specialization(text, sys.executable)
        else:
            path, name = compile_module(text, rejected)
    except ImportError as error:
        raise Unsupported("check the translated function and compiler: " + str(error)) from None
    return Artifact(
        path, name, entry_name, request.source.filename, failures, checks, rejected is not None
    )


def load(artifact):
    stamp = (0, 0)
    try:
        stat = os.stat(artifact.path)
        stamp = (stat.st_size, max(0, stat.st_mtime_ns))
        spec = importlib.util.spec_from_file_location(artifact.module, artifact.path)
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        target = boundary(module.part0, artifact.filename, artifact.failures, artifact.entry)
    except (ImportError, OSError, AttributeError) as error:
        raise BrokenLibrary(stamp) from error
    return Conditional(target, artifact.checks) if artifact.checks else target


def submit(request):
    """The synchronous equivalent of a build job. It never receives the arguments."""
    future = Future()
    try:
        future.set_result(load(prepare(request)))
    except Exception as error:
        future.set_exception(error)
    return future
