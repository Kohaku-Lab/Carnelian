import sys
from abc import ABC, abstractmethod


class Stage(ABC):
    @abstractmethod
    def apply(self, lines: list[str]) -> list[str]: ...


class TrimStage(Stage):
    def apply(self, lines: list[str]) -> list[str]:
        return [s.strip(" \t") for s in lines]


class LowerStage(Stage):
    def apply(self, lines: list[str]) -> list[str]:
        return [
            "".join(chr(ord(c) + 32) if "A" <= c <= "Z" else c for c in s)
            for s in lines
        ]


class FilterStage(Stage):
    def __init__(self, needle: str, keep: bool) -> None:
        self.needle, self.keep = needle, keep

    def apply(self, lines: list[str]) -> list[str]:
        return [s for s in lines if (self.needle in s) == self.keep]


class PrefixStage(Stage):
    def __init__(self, text: str) -> None:
        self.text = text

    def apply(self, lines: list[str]) -> list[str]:
        return [self.text + s for s in lines]


class ReplaceStage(Stage):
    def __init__(self, old: str, new: str) -> None:
        self.old, self.new = old, new

    def apply(self, lines: list[str]) -> list[str]:
        return [s.replace(self.old, self.new) for s in lines]


class DedupStage(Stage):
    def apply(self, lines: list[str]) -> list[str]:
        out: list[str] = []
        for s in lines:
            if not out or out[-1] != s:
                out.append(s)
        return out


class NumberStage(Stage):
    def __init__(self, start: int) -> None:
        self.start = start

    def apply(self, lines: list[str]) -> list[str]:
        return [f"{self.start + i}: {s}" for i, s in enumerate(lines)]


class CompositeStage(Stage):
    def __init__(self, stages: list[Stage]) -> None:
        self.stages = stages

    def apply(self, lines: list[str]) -> list[str]:
        cur = lines
        for stage in self.stages:
            cur = stage.apply(cur)
        return cur


def parse_int(text: str) -> int | None:
    s = text[1:] if text and text[0] in "+-" else text
    return int(text) if s and s.isascii() and s.isdigit() else None


def build_stage(spec: str, line_no: int) -> tuple[Stage | None, str | None]:
    spec = spec.lstrip(" \t")
    if not spec:
        return None, f"ERROR line {line_no}: invalid stage"
    idx = spec.find(" ")
    kind, rest = (spec.rstrip(" \t"), None) if idx == -1 else (spec[:idx], spec[idx + 1 :])
    if kind in ("trim", "lower", "dedup"):
        if rest is not None and rest.strip(" \t") != "":
            return None, f"ERROR line {line_no}: invalid arguments for {kind}"
        return {"trim": TrimStage, "lower": LowerStage, "dedup": DedupStage}[kind](), None
    if kind in ("keep", "drop", "prefix"):
        if not rest:
            return None, f"ERROR line {line_no}: invalid arguments for {kind}"
        return (PrefixStage(rest) if kind == "prefix" else FilterStage(rest, kind == "keep")), None
    if kind == "replace":
        if rest is None or " => " not in rest:
            return None, f"ERROR line {line_no}: invalid arguments for replace"
        old, new = rest.split(" => ", 1)
        return (ReplaceStage(old, new), None) if old else (None, f"ERROR line {line_no}: invalid arguments for replace")
    if kind == "number":
        val = parse_int(rest.strip(" \t")) if rest is not None else None
        return (NumberStage(val), None) if val is not None else (None, f"ERROR line {line_no}: invalid arguments for number")
    return None, f"ERROR line {line_no}: unknown stage {kind}"


def main() -> None:
    sys.stdin.reconfigure(encoding="utf-8")
    sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    raw_lines = sys.stdin.read().splitlines()
    if "---" not in raw_lines:
        print("ERROR: missing separator ---")
        return
    sep = raw_lines.index("---")
    defined: dict[str, CompositeStage] = {}
    main_stages: list[Stage] = []
    cur_name: str | None = None
    cur_stages: list[Stage] = []

    for line_no, raw in enumerate(raw_lines[:sep], start=1):
        stripped = raw.lstrip(" \t")
        if not stripped or stripped.startswith("#"):
            continue
        toks = stripped.split()
        first = toks[0]
        if first == "DEFINE":
            if cur_name is not None:
                return print(f"ERROR line {line_no}: nested DEFINE not allowed")
            if len(toks) != 2:
                return print(f"ERROR line {line_no}: invalid DEFINE")
            if toks[1] in defined:
                return print(f"ERROR line {line_no}: duplicate pipeline {toks[1]}")
            cur_name, cur_stages = toks[1], []
        elif first == "END":
            if cur_name is None or len(toks) != 1:
                return print(f"ERROR line {line_no}: unexpected END")
            defined[cur_name] = CompositeStage(cur_stages)
            cur_name, cur_stages = None, []
        elif first == "USE":
            if len(toks) != 2:
                return print(f"ERROR line {line_no}: invalid USE")
            if toks[1] not in defined:
                return print(f"ERROR line {line_no}: unknown pipeline {toks[1]}")
            (cur_stages if cur_name is not None else main_stages).append(defined[toks[1]])
        elif first == "STAGE":
            stage, err = build_stage(stripped[5:], line_no)
            if err:
                return print(err)
            assert stage is not None
            (cur_stages if cur_name is not None else main_stages).append(stage)
        else:
            return print(f"ERROR line {line_no}: unknown directive {first}")

    if cur_name is not None:
        return print(f"ERROR: unclosed DEFINE {cur_name}")
    result = CompositeStage(main_stages).apply(raw_lines[sep + 1 :])
    print("\n".join(result) if result else "(empty)")


if __name__ == "__main__":
    main()
