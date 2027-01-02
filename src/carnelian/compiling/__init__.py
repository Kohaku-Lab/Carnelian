"""Internal entry selection for a Python function and its verified specializations."""

import functools
import inspect
import threading
import warnings
import weakref
from concurrent.futures import Future
from dataclasses import dataclass
from types import FunctionType

from carnelian._rs import Dispatch

from .source import ForwardReference, Guard, Source
from .values import Reason, Shape, Unsupported, shape


@dataclass(frozen=True)
class Request:
    """Only source text and immutable evidence cross the build boundary."""

    source: Source
    arguments: tuple[Shape, ...]
    result: Shape


# Only the verified, closed extension can produce this private return value.
STOP = object()


@dataclass
class Route:
    """One specialization. A published target must have independently proved the request."""

    state: str = "cold"
    python: int = 0
    native: int = 0
    replays: int = 0
    target: object = None
    pending: Future | None = None
    request: Request | None = None
    fast: Dispatch | None = None
    reason: Reason | None = None

    @property
    def hits(self):
        return self.native + (self.fast.calls if self.fast is not None else 0) - self.replays

    def report(self):
        return {
            "state": self.state,
            "python_calls": self.python,
            "native_calls": self.hits,
            "replays": self.replays,
            "reason": self.reason.message if self.reason else None,
            "line": self.reason.line if self.reason else None,
        }


class BrokenLibrary(Exception):
    """The file that failed to load, identified before opening it."""


_entries = weakref.WeakSet()


def reset_entries():
    """No parent thread can complete an observation, build or load in this child."""
    for entry in list(_entries):
        entry.lock = threading.RLock()
        entry.routes = {}
        entry.fast = None
        entry.fallback = 0
        entry.reasons = {}


class CompileWarning(RuntimeWarning):
    """A function or signature left in Python."""


def select(fn: FunctionType, submit, *, load=None):
    """Wrap one Python function. The builder returns a future, never runs the call itself."""
    if type(fn) is not FunctionType:
        raise TypeError("compile expects a Python function")
    entry = Entry(fn, submit, load)
    # Python 3.14's __annotations__ may execute the source of an annotation.
    assigned = tuple(k for k in functools.WRAPPER_ASSIGNMENTS if k != "__annotations__")

    @functools.wraps(fn, assigned=assigned)
    def wrapper(*args, **kwargs):
        fast = entry.fast
        if not kwargs and fast is not None:
            value = fast(args, entry)
            if value is STOP:
                with entry.lock:
                    route = next(r for r in entry.routes.values() if r.fast is fast)
                return entry.retry(route, args, kwargs)
            return value
        return entry.call(args, kwargs)

    wrapper.compile_info = entry.info
    entry.prepare(wrapper, loading=True)
    if load is not None:
        _entries.add(entry)
    return wrapper


class Entry:
    """Select a route before execution. Neither route catches exceptions from the other."""

    def __init__(self, fn, submit, load):
        self.fn = fn
        self.submit = submit
        self.load = load
        self.lock = threading.RLock()
        self.routes = {}
        self.reasons = {}
        self.fallback = 0
        self.fast = None
        self.filename = fn.__code__.co_filename
        self.line = fn.__code__.co_firstlineno
        self.guard = None
        self.deferred = None

    def prepare(self, wrapper, *, loading=False):
        self.deferred = None
        try:
            guard = Guard(self.fn, wrapper, loading=loading)
            # Construct the binder without consulting function attributes like __signature__.
            code = self.fn.__code__
            binder = FunctionType(code, {}, code.co_name, self.fn.__defaults__)
            binder.__kwdefaults__ = self.fn.__kwdefaults__
            self.signature = inspect.signature(binder)
            self.arity = code.co_argcount if not code.co_kwonlyargcount else -1
            self.guard = guard
        except ForwardReference:
            self.deferred = wrapper
        except Unsupported as error:
            self.note(error.reason)
        except (
            OSError,
            SyntaxError,
            UnicodeError,
            ValueError,
            TypeError,
            RecursionError,
            LookupError,
        ):
            self.note(Reason(self.line, "save the original function in a readable Python file"))

    def note(self, reason):
        line = reason.line or self.line
        key = Reason(line, reason.message)
        if key not in self.reasons:
            self.reasons[key] = None
            message = f"{self.fn.__name__} stays in Python: {reason.message}"
            warnings.warn_explicit(message, CompileWarning, self.filename, line)

    def info(self):
        """Return a detached snapshot, without argument values or references to builders."""
        with self.lock:
            for key, route in tuple(self.routes.items()):
                self.finish(route, key)
            return {
                "filename": self.filename,
                "python_calls": self.fallback + sum(r.python for r in self.routes.values()),
                "native_calls": sum(r.hits for r in self.routes.values()),
                "replays": sum(r.replays for r in self.routes.values()),
                "reasons": tuple((r.line, r.message) for r in self.reasons),
                "signatures": {
                    str(tuple(map(str, key))): route.report() for key, route in self.routes.items()
                },
            }

    def arguments(self, args, kwargs):
        if not kwargs and len(args) == self.arity:
            return args
        bound = self.signature.bind(*args, **kwargs)
        bound.apply_defaults()
        return tuple(bound.arguments.values())

    def choose(self, args, kwargs):
        """None leaves argument binding and all errors to the original callable."""
        if self.deferred is not None:
            self.prepare(self.deferred)
        if self.guard is None:
            return None
        if kwargs and any(type(key) is not str for key in kwargs):
            self.note(Reason(self.line, "pass plain strings as keyword names"))
            return None
        if not self.guard.valid():
            self.note(
                Reason(self.line, "restore the original function, defaults and global bindings")
            )
            return None
        try:
            values = self.arguments(args, kwargs)
            seen = set()
            hints = self.guard.hints
            key = tuple(shape(v, hint, seen) for v, hint in zip(values, hints, strict=True))
        except Unsupported as error:
            self.note(error.reason)
            return None
        except TypeError:
            return None
        except (RecursionError, RuntimeError):
            self.note(Reason(self.line, "pass a stable, shallow container"))
            return None
        route = self.routes.get(key)
        if route is None:
            route = self.routes[key] = Route()
        elif self.finish(route, key):
            # Loading an extension can run Python hooks. Recheck bindings and all arguments.
            return self.choose(args, kwargs)
        # A cold call is already Python. Its types still let us prepare the ASCII route.
        if (
            route.state == "ready"
            and self.guard.ascii_only
            and any(type(v) is str and not v.isascii() for v in values)
        ):
            self.note(Reason(self.line, "use Python for Unicode classification of non-ASCII text"))
            return None
        return route, key, values

    def call(self, args, kwargs):
        with self.lock:
            choice = self.choose(args, kwargs)
            if choice is None:
                self.fallback += 1
            else:
                route, key, values = choice
                if route.state == "ready":
                    route.native += 1
                    target = route.target
                else:
                    target = None
                    route.python += 1
                    cold = route.state == "cold"
                    if cold:
                        route.state = "observing"

        if choice is None:
            return self.fn(*args, **kwargs)
        if target is not None:
            result = target(*values)
            return self.retry(route, args, kwargs) if result is STOP else result
        if not cold:
            return self.fn(*args, **kwargs)
        try:
            result = self.fn(*args, **kwargs)
        except BaseException:
            with self.lock:
                route.state = "cold"
            raise
        self.observe(route, key, result)
        return result

    def retry(self, route, args, kwargs):
        """Count only native attempts. Retry outside both the lock and the stop handler."""
        with self.lock:
            route.replays += 1
            route.python += 1
            attempts = route.hits + route.replays
            if route.state == "ready" and route.replays > 3 and 4 * route.replays > attempts:
                if self.fast is route.fast:
                    self.fast = None
                route.target = None
                route.state = "python"
                route.reason = Reason(
                    self.line, "more than a quarter of native calls needed Python"
                )
                # A warning here could hide the original exception under -W error.
                self.reasons[route.reason] = None
        return self.fn(*args, **kwargs)

    def observe(self, route, key, result):
        """One successful observation can request a proof, never replace one."""
        try:
            hint = self.guard.result
            if (
                hint is None
                and (type(result) is list or type(result) is dict or type(result) is set)
                and not result
            ):
                # Only the outer shape is observed. Translation must prove every item type.
                result_type = Shape(type(result).__name__)
            else:
                result_type = shape(result, hint, set())
            request = Request(self.guard.source, key, result_type)
            with self.lock:
                route.state = "building"
            pending = self.submit(request)
        except Unsupported as error:
            self.refuse(route, error.reason)
        except Exception:
            self.refuse(
                route, Reason(self.line, "check the compiler installation and build settings")
            )
        else:
            if self.load is None:
                pending.add_done_callback(lambda future: self.publish(route, key, future))
            else:
                # The background worker never gets this function, its namespace or its arguments.
                with self.lock:
                    route.pending = pending
                    route.request = request

    def finish(self, route, key):
        """Only a caller holding the entry lock may load a completed background build."""
        pending = route.pending
        if pending is None or not pending.done() or not self.guard.valid():
            return False
        route.pending = None
        self.publish(route, key, pending)
        return True

    def publish(self, route, key, future: Future):
        try:
            target = future.result()
            if self.load is not None:
                if type(target) is Reason:
                    self.refuse(route, target)
                    return
                try:
                    target = self.load(target)
                except BrokenLibrary as error:
                    if target.repaired:
                        raise Unsupported(
                            "cannot load the rebuilt extension; check the Python installation"
                        ) from None
                    route.pending = self.submit(
                        route.request, failed=future, rejected=error.args[0]
                    )
                    return
                if not self.guard.valid():
                    route.pending = future
                    return
            if not callable(target):
                raise Unsupported("provide a callable compiled entry point")
        except Unsupported as error:
            self.refuse(route, error.reason)
        except Exception:
            self.refuse(
                route, Reason(self.line, "check the compiler installation and build settings")
            )
        else:
            with self.lock:
                if self.routes.get(key) is not route:
                    return
                route.request = None
                route.target = target
                route.state = "ready"
                route.fast = self.dispatch(key, target)
                if route.fast is not None:
                    self.fast = route.fast

    def dispatch(self, key, target):
        """Only the exact scalar types need no deep validation or Unicode checks."""
        types = {"int": int, "float": float, "bool": bool}
        if len(key) != self.arity or any(t.name not in types for t in key):
            return None
        guard = self.guard
        if guard.attributes or guard.containers or any(named for _, _, _, named in guard.functions):
            return None
        definitions = [(fn, code, defaults) for fn, code, defaults, _ in guard.functions]
        bindings = [(guard.namespace, k, v, False) for k, v in guard.names.items()]
        for namespace, name, value in guard.builtins:
            bindings.append((guard.namespace, name, None, True))
            bindings.append((namespace, name, value, False))
        return Dispatch([types[t.name] for t in key], definitions, bindings, target)

    def refuse(self, route, reason):
        with self.lock:
            route.request = None
            route.state = "python"
            route.reason = Reason(reason.line or self.line, reason.message)
            self.note(route.reason)
