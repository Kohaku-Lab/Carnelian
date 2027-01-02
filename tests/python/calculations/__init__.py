"""Attach an ordinary input to each Python calculation without replacing the function."""


def case(*args):
    def keep(fn):
        fn.sample_args = args
        return fn

    return keep
