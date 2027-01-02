import sys
from collections.abc import Iterator
from dataclasses import dataclass, field
from heapq import heappop, heappush


class NetworkError(Exception):
    pass


@dataclass(slots=True)
class Edge:
    weight: int
    blocked: bool = False


@dataclass(slots=True)
class Network:
    edges: dict[str, dict[str, Edge]] = field(default_factory=dict)
    closed: set[str] = field(default_factory=set)

    def require_node(self, node: str) -> None:
        if node not in self.edges:
            raise NetworkError(f"unknown node {node}")

    def neighbors(self, node: str) -> Iterator[tuple[str, int]]:
        for other, edge in self.edges[node].items():
            if not edge.blocked and other not in self.closed:
                yield other, edge.weight

    def distances(self, src: str, budget: int | None = None) -> dict[str, int]:
        if src in self.closed:
            return {}
        costs = {src: 0}
        pending = [(0, src)]
        while pending:
            cost, node = heappop(pending)
            if costs[node] != cost:
                continue
            for other, weight in self.neighbors(node):
                candidate = cost + weight
                if budget is not None and candidate > budget:
                    continue
                if other not in costs or candidate < costs[other]:
                    costs[other] = candidate
                    heappush(pending, (candidate, other))
        return costs

    def first_path(self, src: str, dst: str, costs: dict[str, int]) -> list[str]:
        # Sorted DFS on shortest-path edges also handles cycles of zero cost.
        def choices(node: str) -> Iterator[str]:
            return iter(sorted(
                other for other, weight in self.neighbors(node)
                if costs[node] + weight == costs[other] <= costs[dst]
            ))

        path = [src]
        seen = {src}
        stack = [choices(src)]
        while path[-1] != dst:
            other = next(stack[-1], None)
            if other is None:
                stack.pop()
                path.pop()
            elif other not in seen:
                seen.add(other)
                path.append(other)
                stack.append(choices(other))
        return path

    def route(self, src: str, dst: str) -> None:
        self.require_node(src)
        self.require_node(dst)
        costs = self.distances(src) if dst not in self.closed else {}
        if dst not in costs:
            print(f"NO ROUTE {src} -> {dst}")
            return
        path = " -> ".join(self.first_path(src, dst, costs))
        print(f"ROUTE {src} -> {dst}: cost={costs[dst]} path={path}")

    def reachable(self, src: str, budget: int) -> None:
        self.require_node(src)
        if budget < 0:
            raise NetworkError("negative budget")
        costs = self.distances(src, budget)
        ordered = sorted((cost, node) for node, cost in costs.items() if node != src)
        listing = ", ".join(f"{node}({cost})" for cost, node in ordered)
        print(f"REACHABLE {src} (<={budget}): {listing or 'NONE'}")

    def execute(self, words: list[str]) -> None:
        match words:
            case ["EDGE", u, v, raw_weight]:
                weight = int(raw_weight)
                if weight < 0:
                    raise NetworkError("negative weight")
                self.edges.setdefault(u, {})[v] = Edge(weight)
                self.edges.setdefault(v, {})
            case ["CLOSE" | "OPEN", node]:
                self.require_node(node)
                if words[0] == "CLOSE":
                    self.closed.add(node)
                else:
                    self.closed.discard(node)
            case ["BLOCK" | "UNBLOCK", u, v]:
                if u not in self.edges or v not in self.edges[u]:
                    raise NetworkError(f"unknown edge {u} -> {v}")
                self.edges[u][v].blocked = words[0] == "BLOCK"
            case ["ROUTE", src, dst]:
                self.route(src, dst)
            case ["REACHABLE", src, budget]:
                self.reachable(src, int(budget))


def main() -> None:
    sys.stdin.reconfigure(encoding="utf-8")
    sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    network = Network()
    for line in sys.stdin:
        words = line.split()
        if not words or words[0].startswith("#"):
            continue
        try:
            network.execute(words)
        except NetworkError as error:
            print(f"ERROR: {error}")


if __name__ == "__main__":
    main()
