# Made by Carnelian. Change the `.crn` files, and run `carnelian stubs`.
from typing import ClassVar

class BadUser(Exception):
    """The user name is invalid."""

    message: str
    def __init__(self, message: str = "") -> None: ...

class Color:
    """A color with factory helpers."""

    Red: Color

    class Rgb(Color):
        __match_args__ = ("r", "g", "b")
        def __new__(cls, r: int, g: int, b: int) -> Color.Rgb: ...
        @property
        def r(self) -> int: ...
        @property
        def g(self) -> int: ...
        @property
        def b(self) -> int: ...

    def __eq__(self, other: object) -> bool: ...
    def __hash__(self) -> int: ...
    @staticmethod
    def is_bright(r: int) -> bool: ...
    @classmethod
    def primary(cls) -> Color: ...
    @classmethod
    def gray(cls, v: int) -> Color: ...

class User:
    """A user with factory helpers."""

    PREFIX: ClassVar[str]
    name: str
    def __new__(cls, name: str) -> User: ...
    def __eq__(self, other: object) -> bool: ...
    @staticmethod
    def is_valid(text: str) -> bool:
        """Whether a name is acceptable."""

    @classmethod
    def parse(cls, text: str, prefix: str = "user:") -> User:
        """Builds a user by trimming the prefix."""

    @classmethod
    def checked(cls, text: str) -> User: ...
