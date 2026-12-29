"""Type stub for the ``carnelian._rs`` extension module (built from src/carnelian-rust)."""

VERSION: str

def run(args: list[str]) -> int: ...
def extension(
    file: str, root: str | None, python: str
) -> tuple[str, str, list[tuple[str, str]]]: ...
