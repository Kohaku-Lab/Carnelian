"""Type stub for the ``carnelian._rs`` extension module (built from src/carnelian-rust)."""

VERSION: str

class Dispatch:
    def __init__(
        self,
        types: list[type],
        definitions: list[tuple[object, object, object]],
        bindings: list[tuple[dict, str, object, bool]],
        target: object,
    ) -> None: ...
    def __call__(self, args: tuple, entry: object) -> object: ...
    @property
    def calls(self) -> int: ...

def run(args: list[str]) -> int: ...
def specialization(
    source: str, python: str | None, rejected: tuple[int, int] | None = None
) -> tuple[str, str]: ...
def extension(
    file: str, root: str | None, python: str
) -> tuple[str, str, list[tuple[str, str]]]: ...
