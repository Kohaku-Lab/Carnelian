"""Synchronous builder for isolated, checked Python functions."""

import importlib.util
import sys
from concurrent.futures import Future

from carnelian._rs import specialization

from .. import Conditional
from ..values import Unsupported
from .errors import boundary
from .translate import translate


def build(request):
    """Build from syntax and types only, without executing or importing the source module."""
    text, failures, checks = translate(request)
    try:
        path, name = specialization(text, sys.executable)
    except ImportError as error:
        raise Unsupported("check the translated function and compiler: " + str(error)) from None
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    target = boundary(module.part0, request.source.filename, failures)
    return Conditional(target, checks) if checks else target


def submit(request):
    """The synchronous equivalent of a build job. It never receives the arguments."""
    future = Future()
    try:
        future.set_result(build(request))
    except Exception as error:
        future.set_exception(error)
    return future
