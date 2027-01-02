"""Supply observed types at the entry. Function bodies remain the original source."""

import ast

from ..values import NONE, Unsupported


def module(request, entry):
    source = request.source
    lines = source.text.split("\n")
    kept = [""] * len(lines)
    imports = []
    for name, member in source.standard:
        if member == "math":
            imports.append(f"import math as {name}")
        else:
            imports.append(f"from std.math import {member} as {name}")
    for node in ast.parse(source.text).body:
        if isinstance(node, ast.FunctionDef) and node.name in source.functions:
            if node.name == source.name:
                header(node, lines, request, entry)
            elif (
                not node.returns
                and not node.args.defaults
                and not node.args.kwonlyargs
                and len(node.args.args) == len(request.arguments)
                and not node.args.posonlyargs
                and all(arg.annotation is None for arg in node.args.args)
            ):
                # Try the observed signature for untyped peers; the checker verifies every call.
                header(node, lines, request, node.name)
        elif isinstance(node, (ast.Assign, ast.AnnAssign)):
            target = node.targets[0] if isinstance(node, ast.Assign) else node.target
            if not isinstance(target, ast.Name) or target.id not in source.constants:
                continue
        else:
            continue
        kept[node.lineno - 1 : node.end_lineno] = lines[node.lineno - 1 : node.end_lineno]
    return "\n".join([*imports, f"export {entry} to python", *kept]) + "\n"


def header(node, lines, request, entry):
    """The wrapper has already bound defaults and positional/keyword arguments."""
    args = node.args
    names = args.posonlyargs + args.args + args.kwonlyargs
    params = ", ".join(f"{p.arg}: {t}" for p, t in zip(names, request.arguments, strict=True))
    result = request.result
    if NONE in request.arguments or result.name in ("list", "set", "dict") and not result.items:
        raise Unsupported("annotate the item type for an empty value", node.lineno)
    suffix = "" if result == NONE else f" -> {result}"
    first = node.body[0]
    start, end = node.lineno - 1, first.lineno - 1
    body = lines[end].encode("utf8")[first.col_offset :].decode("utf8")
    lines[start] = f"def {entry}({params}){suffix}:"
    if start == end:
        lines[start] += " " + body
    else:
        lines[start + 1 : end] = [""] * (end - start - 1)
