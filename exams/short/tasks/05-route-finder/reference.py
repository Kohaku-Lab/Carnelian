import heapq
import sys


class Network:
    def __init__(self) -> None:
        self.closed: dict[str, bool] = {}
        self.edges: dict[str, dict[str, tuple[int, bool]]] = {}

    def add_edge(self, u: str, v: str, weight: int) -> str | None:
        if weight < 0:
            return "ERROR: negative weight"
        self.closed.setdefault(u, False)
        self.closed.setdefault(v, False)
        self.edges.setdefault(u, {})[v] = (weight, False)
        self.edges.setdefault(v, {})
        return None

    def set_node_closed(self, node: str, is_closed: bool) -> str | None:
        if node not in self.closed:
            return f"ERROR: unknown node {node}"
        self.closed[node] = is_closed
        return None

    def set_edge_blocked(self, u: str, v: str, blocked: bool) -> str | None:
        if u not in self.edges or v not in self.edges[u]:
            return f"ERROR: unknown edge {u} -> {v}"
        weight, _ = self.edges[u][v]
        self.edges[u][v] = (weight, blocked)
        return None

    def shortest_paths(self, src: str) -> dict[str, tuple[int, tuple[str, ...]]]:
        if self.closed[src]:
            return {}
        best: dict[str, tuple[int, tuple[str, ...]]] = {}
        heap: list[tuple[int, tuple[str, ...], str]] = [(0, (src,), src)]
        while heap:
            cost, path, u = heapq.heappop(heap)
            if u in best:
                continue
            best[u] = (cost, path)
            for v, (weight, blocked) in self.edges[u].items():
                if blocked or self.closed[v] or v in best:
                    continue
                heapq.heappush(heap, (cost + weight, path + (v,), v))
        return best

    def route(self, src: str, dst: str) -> str:
        if src not in self.closed:
            return f"ERROR: unknown node {src}"
        if dst not in self.closed:
            return f"ERROR: unknown node {dst}"
        if self.closed[src] or self.closed[dst]:
            return f"NO ROUTE {src} -> {dst}"
        best = self.shortest_paths(src)
        if dst not in best:
            return f"NO ROUTE {src} -> {dst}"
        cost, path = best[dst]
        return f"ROUTE {src} -> {dst}: cost={cost} path={' -> '.join(path)}"

    def reachable(self, src: str, max_cost: int) -> str:
        if src not in self.closed:
            return f"ERROR: unknown node {src}"
        if max_cost < 0:
            return "ERROR: negative budget"
        best = self.shortest_paths(src)
        found = sorted(
            (cost, node)
            for node, (cost, _) in best.items()
            if node != src and cost <= max_cost
        )
        if not found:
            return f"REACHABLE {src} (<={max_cost}): NONE"
        listing = ", ".join(f"{node}({cost})" for cost, node in found)
        return f"REACHABLE {src} (<={max_cost}): {listing}"


def main() -> None:
    sys.stdin.reconfigure(encoding="utf-8")
    sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    net = Network()
    for raw in sys.stdin.read().splitlines():
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        parts = line.split()
        cmd = parts[0]
        if cmd == "EDGE":
            err = net.add_edge(parts[1], parts[2], int(parts[3]))
            if err:
                print(err)
        elif cmd == "CLOSE":
            err = net.set_node_closed(parts[1], True)
            if err:
                print(err)
        elif cmd == "OPEN":
            err = net.set_node_closed(parts[1], False)
            if err:
                print(err)
        elif cmd == "BLOCK":
            err = net.set_edge_blocked(parts[1], parts[2], True)
            if err:
                print(err)
        elif cmd == "UNBLOCK":
            err = net.set_edge_blocked(parts[1], parts[2], False)
            if err:
                print(err)
        elif cmd == "ROUTE":
            print(net.route(parts[1], parts[2]))
        elif cmd == "REACHABLE":
            print(net.reachable(parts[1], int(parts[2])))


if __name__ == "__main__":
    main()
