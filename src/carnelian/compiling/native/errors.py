"""A closed, effect-checked calculation may be discarded on a native stop."""

from .. import STOP


def boundary(target):
    """Leave Python interrupts alone. The caller retries outside the exception handler."""

    def invoke(*args):
        try:
            return target(*args)
        except Exception:
            return STOP

    return invoke
