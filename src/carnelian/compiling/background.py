"""Compile from frozen requests and let only the caller inspect live Python bindings."""

import hashlib
import os
import shutil
import sys
import sysconfig
import threading
from collections import deque
from collections.abc import Callable
from concurrent.futures import Future
from typing import ParamSpec, TypeVar, cast

from carnelian._rs import VERSION

from . import Request, reset_entries, select
from .native import Artifact, load, prepare
from .values import Reason, Unsupported

P = ParamSpec("P")
R = TypeVar("R")

# No callbacks referring to the original Python function or its arguments go on these futures.
_lock = threading.Lock()
_jobs: dict[str, Future] = {}
_queue: deque[tuple[Request, str, Future, tuple[int, int] | None]] = deque()


def after_fork():
    """Only the forking thread survives. Never enter inherited locks or futures."""
    global _lock, _jobs, _queue
    _lock = threading.Lock()
    _jobs = {}
    _queue = deque()
    reset_entries()


if hasattr(os, "register_at_fork"):
    os.register_at_fork(
        before=lambda: _lock.acquire(),
        after_in_parent=lambda: _lock.release(),
        after_in_child=after_fork,
    )


def key(request):
    """The extension cache additionally stamps generated Rust, manifest and runtime sources."""
    target = (
        sys.implementation.cache_tag,
        sysconfig.get_config_var("SOABI"),
        sysconfig.get_platform(),
        sys.byteorder,
        sys.maxsize,
        os.environ.get("RUSTFLAGS"),
        os.environ.get("CARGO_ENCODED_RUSTFLAGS"),
    )
    values = ("compile-v1", VERSION, "bigint", "f64", target, request)
    return hashlib.sha256(repr(values).encode("utf8", "surrogatepass")).hexdigest()


def build(request, stamp, rejected=None) -> Artifact | Reason:
    try:
        # The exported name is part of the generated Rust that identifies the cached library.
        return prepare(request, "run_entry_" + stamp, rejected)
    except Unsupported as error:
        return error.reason
    except Exception:
        return Reason(0, "check the compiler installation and build settings")


def drain():
    """One daemon per active queue. The process owning the build lock can outlive this thread."""
    while True:
        with _lock:
            request, stamp, future, rejected = _queue[0]
        future.set_result(build(request, stamp, rejected))
        with _lock:
            _queue.popleft()
            if not _queue:
                return


def submit(request, *, failed=None, rejected=None):
    if not shutil.which("cargo"):
        raise Unsupported(
            "cannot find cargo; install Rust from https://rustup.rs or put cargo on PATH"
        )
    stamp = key(request)
    with _lock:
        # Wrappers that observed the same broken file share one replacement job.
        if stamp not in _jobs or _jobs[stamp] is failed:
            if not _queue:
                threading.Thread(target=drain, daemon=True, name="carnelian").start()
            _jobs[stamp] = Future()
            _queue.append((request, stamp, _jobs[stamp], rejected))
        return _jobs[stamp]


def compile(fn: Callable[P, R]) -> Callable[P, R]:
    """Compile a top-level calculation in the background after its first successful call.

    Calls use Python until a specialization is ready and all guards pass. Inspect
    ``fn.compile_info()`` for per-signature status, fallback reasons and call counts.
    """
    return cast(Callable[P, R], select(fn, submit, load=load))
