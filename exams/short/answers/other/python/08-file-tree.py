import re
import sys
from collections.abc import Iterator
from dataclasses import dataclass, field


ARITY: dict[str, int] = {
    "MKDIR": 1,
    "CREATE": 2,
    "RESIZE": 2,
    "RM": 1,
    "MV": 2,
    "RENAME": 2,
    "TREE": 1,
    "FIND": 2,
}


class TreeError(Exception):
    pass


@dataclass(slots=True, eq=False)
class File:
    size: int


@dataclass(slots=True, eq=False)
class Directory:
    children: dict[str, "Node"] = field(default_factory=dict)


type Node = File | Directory


def valid_name(name: str) -> bool:
    return name not in ("", ".", "..") and not re.search(r"[/\s]", name)


def check_path(path: str) -> None:
    if path == "/":
        return
    if not path.startswith("/") or not all(map(valid_name, path[1:].split("/"))):
        raise TreeError(f"invalid path {path}")


def join(parent: str, name: str) -> str:
    return parent.rstrip("/") + "/" + name


def directory(node: Node, path: str) -> Directory:
    if not isinstance(node, Directory):
        raise TreeError(f"not a directory {path}")
    return node


def lookup(root: Directory, path: str) -> Node:
    node: Node = root
    if path == "/":
        return node
    prefix = "/"
    for part in path[1:].split("/"):
        parent = directory(node, prefix)
        prefix = join(prefix, part)
        if part not in parent.children:
            raise TreeError(f"not found {prefix}")
        node = parent.children[part]
    return node


def walk(node: Node, path: str) -> Iterator[tuple[Node, str, int]]:
    stack = [(node, path, 0)]
    while stack:
        current, full_path, depth = stack.pop()
        yield current, full_path, depth
        if isinstance(current, Directory):
            for name in sorted(current.children, reverse=True):
                stack.append((current.children[name], join(full_path, name), depth + 1))


def show_tree(node: Node, path: str) -> None:
    entries = list(walk(node, path))
    totals: dict[Node, int] = {}
    for entry, _, _ in reversed(entries):
        if isinstance(entry, File):
            totals[entry] = entry.size
        else:
            totals[entry] = sum(totals[child] for child in entry.children.values())
    for entry, full_path, depth in entries:
        name = full_path.rpartition("/")[2]
        if isinstance(entry, Directory):
            name += "/"
        print(f"{'  ' * depth}{name} ({totals[entry]})")


def find(node: Node, path: str, needle: str) -> None:
    found = False
    for _, full_path, _ in walk(node, path):
        if full_path != "/" and needle in full_path.rpartition("/")[2]:
            print(full_path)
            found = True
    if not found:
        print("FIND NONE")


def execute(root: Directory, command: str, args: list[str]) -> None:
    if command not in ARITY:
        raise TreeError(f"unknown command {command}")
    if len(args) != ARITY[command]:
        raise TreeError("invalid arguments")
    path = args[0]
    check_path(path)
    if command == "MV":
        check_path(args[1])
    if command == "RENAME" and not valid_name(args[1]):
        raise TreeError(f"invalid name {args[1]}")
    size = 0
    if command in ("RESIZE", "CREATE"):
        if not re.fullmatch(r"[+-]?[0-9]+", args[1]):
            raise TreeError("invalid size")
        size = int(args[1])
        if size < 0:
            raise TreeError("invalid size")
    if path == "/" and command in ("MKDIR", "CREATE", "RM", "MV", "RENAME"):
        raise TreeError("cannot modify root")

    parent_path, _, name = path.rpartition("/")
    parent_path = parent_path or "/"
    parent = directory(lookup(root, parent_path), parent_path)
    if command in ("MKDIR", "CREATE"):
        if name in parent.children:
            raise TreeError(f"already exists {path}")
        parent.children[name] = Directory() if command == "MKDIR" else File(size)
        return

    node = root if path == "/" else parent.children.get(name)
    if node is None:
        raise TreeError(f"not found {path}")
    match command:
        case "TREE":
            show_tree(node, path)
        case "FIND":
            find(node, path, args[1])
        case "RESIZE":
            if not isinstance(node, File):
                raise TreeError(f"not a file {path}")
            node.size = size
        case "RM":
            del parent.children[name]
        case "MV" | "RENAME":
            if command == "MV":
                dst = args[1]
                target = directory(lookup(root, dst), dst)
                if dst == path or dst.startswith(path + "/"):
                    raise TreeError("cannot move into self")
                new_name = name
            else:
                dst, target, new_name = parent_path, parent, args[1]
            if new_name in target.children:
                raise TreeError(f"already exists {join(dst, new_name)}")
            target.children[new_name] = parent.children.pop(name)


def main() -> None:
    sys.stdin.reconfigure(encoding="utf-8")
    sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    root = Directory()
    for number, line in enumerate(sys.stdin, 1):
        words = re.findall(r"\S+", line, re.ASCII)
        if not words or words[0].startswith("#"):
            continue
        try:
            execute(root, words[0], words[1:])
        except TreeError as error:
            print(f"ERROR line {number}: {error}")


if __name__ == "__main__":
    main()
