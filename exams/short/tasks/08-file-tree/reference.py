import sys


class Node:
    def __init__(self, name: str, is_dir: bool, size: int = 0) -> None:
        self.name, self.is_dir, self.size = name, is_dir, size
        self.children: dict[str, Node] = {}

    def total_size(self) -> int:
        return sum(c.total_size() for c in self.children.values()) if self.is_dir else self.size


def valid_name(name: str) -> bool:
    return bool(name) and "/" not in name and name not in (".", "..")


def split_path(path: str) -> list[str] | None:
    if path == "/":
        return []
    if not path.startswith("/") or path.endswith("/"):
        return None
    parts = path[1:].split("/")
    return None if any(not valid_name(p) for p in parts) else parts


def join_path(parts: list[str]) -> str:
    return "/" if not parts else "/" + "/".join(parts)


class FileTree:
    def __init__(self) -> None:
        self.root = Node("", True)

    def resolve(self, parts: list[str]) -> tuple[Node | None, str | None]:
        cur = self.root
        for i, seg in enumerate(parts):
            if not cur.is_dir:
                return None, f"not a directory {join_path(parts[:i])}"
            nxt = cur.children.get(seg)
            if nxt is None:
                return None, f"not found {join_path(parts[: i + 1])}"
            cur = nxt
        return cur, None

    def resolve_parent(self, parts: list[str]) -> tuple[Node | None, str | None]:
        parent, err = self.resolve(parts[:-1])
        if err:
            return None, err
        assert parent is not None
        return (parent, None) if parent.is_dir else (None, f"not a directory {join_path(parts[:-1])}")

    def render_tree(self, node: Node, depth: int, out: list[str]) -> None:
        indent = "  " * depth
        if depth == 0 and node is self.root:
            out.append(f"/ ({node.total_size()})")
        elif node.is_dir:
            out.append(f"{indent}{node.name}/ ({node.total_size()})")
        else:
            out.append(f"{indent}{node.name} ({node.size})")
        if node.is_dir:
            for name in sorted(node.children):
                self.render_tree(node.children[name], depth + 1, out)

    def find_matches(self, node: Node, parts: list[str], substr: str, out: list[str]) -> None:
        if parts and substr in node.name:
            out.append(join_path(parts))
        if node.is_dir:
            for name in sorted(node.children):
                self.find_matches(node.children[name], parts + [name], substr, out)


ARITY = {"MKDIR": 1, "CREATE": 2, "RESIZE": 2, "RM": 1, "MV": 2, "RENAME": 2, "TREE": 1, "FIND": 2}


def handle(tree: FileTree, line_no: int, raw: str) -> list[str]:
    stripped = raw.strip()
    if not stripped or stripped.startswith("#"):
        return []
    toks = stripped.split()
    cmd, args = toks[0], toks[1:]
    err_pfx = f"ERROR line {line_no}: "
    if cmd not in ARITY:
        return [f"{err_pfx}unknown command {cmd}"]
    if len(args) != ARITY[cmd]:
        return [f"{err_pfx}invalid arguments"]
    p1 = split_path(args[0])
    if p1 is None:
        return [f"{err_pfx}invalid path {args[0]}"]
    p2 = split_path(args[1]) if cmd == "MV" else None
    if cmd == "MV" and p2 is None:
        return [f"{err_pfx}invalid path {args[1]}"]
    if cmd == "RENAME" and not valid_name(args[1]):
        return [f"{err_pfx}invalid name {args[1]}"]
    size = 0
    if cmd in ("CREATE", "RESIZE"):
        if not args[1].isascii() or not args[1].isdigit():
            return [f"{err_pfx}invalid size"]
        size = int(args[1])
    if cmd in ("MKDIR", "CREATE", "RM", "MV", "RENAME") and not p1:
        return [f"{err_pfx}cannot modify root"]

    if cmd in ("MKDIR", "CREATE"):
        parent, err = tree.resolve_parent(p1)
        if err:
            return [f"{err_pfx}{err}"]
        assert parent is not None
        if p1[-1] in parent.children:
            return [f"{err_pfx}already exists {args[0]}"]
        parent.children[p1[-1]] = Node(p1[-1], cmd == "MKDIR", 0 if cmd == "MKDIR" else size)
        return []
    if cmd == "RESIZE":
        node, err = tree.resolve(p1)
        if err:
            return [f"{err_pfx}{err}"]
        assert node is not None
        if node.is_dir:
            return [f"{err_pfx}not a file {args[0]}"]
        node.size = size
        return []
    if cmd in ("RM", "RENAME", "MV"):
        parent, err = tree.resolve_parent(p1)
        if err:
            return [f"{err_pfx}{err}"]
        assert parent is not None
        if p1[-1] not in parent.children:
            return [f"{err_pfx}not found {args[0]}"]
        if cmd == "RM":
            del parent.children[p1[-1]]
            return []
        if cmd == "RENAME":
            if args[1] in parent.children:
                return [f"{err_pfx}already exists {join_path(p1[:-1] + [args[1]])}"]
            node = parent.children.pop(p1[-1])
            node.name = args[1]
            parent.children[args[1]] = node
            return []
        assert p2 is not None
        dst, err = tree.resolve(p2)
        if err:
            return [f"{err_pfx}{err}"]
        assert dst is not None
        if not dst.is_dir:
            return [f"{err_pfx}not a directory {args[1]}"]
        if len(p2) >= len(p1) and p2[: len(p1)] == p1:
            return [f"{err_pfx}cannot move into self"]
        if p1[-1] in dst.children:
            return [f"{err_pfx}already exists {join_path(p2 + [p1[-1]])}"]
        dst.children[p1[-1]] = parent.children.pop(p1[-1])
        return []
    node, err = tree.resolve(p1)
    if err:
        return [f"{err_pfx}{err}"]
    assert node is not None
    out: list[str] = []
    if cmd == "TREE":
        tree.render_tree(node, 0, out)
        return out
    tree.find_matches(node, p1, args[1], out)
    return out if out else ["FIND NONE"]


def main() -> None:
    sys.stdin.reconfigure(encoding="utf-8")
    sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    tree = FileTree()
    for line_no, raw in enumerate(sys.stdin.read().splitlines(), start=1):
        for out in handle(tree, line_no, raw):
            print(out)


if __name__ == "__main__":
    main()
