# Made by Carnelian. Change the `.crn` files, and run `carnelian stubs`.
from collections.abc import Sequence
from typing import ClassVar

class Color:
    """A color enum with shared constants."""

    LIMIT: ClassVar[int]
    NAMES: ClassVar[Sequence[str]]
    Red: Color
    Green: Color
    def __eq__(self, other: object) -> bool: ...
    def __hash__(self) -> int: ...

class Shop:
    """A shop with shared constants."""

    LIMIT: ClassVar[int]
    default_port: ClassVar[int]
    PREFIX: ClassVar[str]
    MAGIC: ClassVar[bytes]
    TAGS: ClassVar[Sequence[str]]
    name: str
    def __new__(cls, name: str) -> Shop: ...
    def __eq__(self, other: object) -> bool: ...
    def tag_count(self) -> int: ...

def capped(n: int, limit: int = ...) -> int: ...
def within(n: int, limits: Sequence[int] = ...) -> bool: ...
