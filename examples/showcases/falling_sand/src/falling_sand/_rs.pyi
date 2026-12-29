# Made by Carnelian. Change the `.crn` files, and run `carnelian stubs`.
from collections.abc import Sequence

class BoundsError(Exception):
    """A brush or world dimension was outside the sandbox."""
    message: str

class Cell:
    """One material in the sandbox."""
    Empty: Cell
    Sand: Cell
    Water: Cell
    Stone: Cell
    Wood: Cell
    Fire: Cell
    Steam: Cell
    Acid: Cell
    def __eq__(self, other: object) -> bool: ...
    def __hash__(self) -> int: ...

class World:
    """A fast cellular automaton world."""
    width: int
    height: int
    @property
    def grid(self) -> Sequence[Cell]: ...
    @grid.setter
    def grid(self, value: Sequence[Cell]) -> None: ...
    steps: int
    def __new__(cls, width: int, height: int) -> World: ...
    def __eq__(self, other: object) -> bool: ...
    def paint(self, x: int, y: int, radius: int, cell: Cell) -> None:
        """Fills a disc with one material. A radius of 0 is a single cell."""
    def clear(self) -> None:
        """Makes the world as it was when it was new."""
    def step(self, ticks: int = 1) -> None:
        """Lets time go on. What a tick has changed is left alone until the next one."""
    def counts(self) -> dict[str, int]:
        """How many cells each material has."""
    def benchmark(self, ticks: int = 1) -> float:
        """Advance the world and return the elapsed seconds measured natively."""
    def render_rgba(self) -> bytes:
        """The world as packed RGBA pixels, row by row from the top."""
    def render_ansi(self) -> str:
        """The world as truecolor half blocks, two rows of cells in each line."""
