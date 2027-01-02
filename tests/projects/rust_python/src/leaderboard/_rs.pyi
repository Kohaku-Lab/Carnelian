# Made by Carnelian. Change the `.crn` files, and run `carnelian stubs`.
from collections.abc import Sequence

class NoPlayers(Exception):
    message: str
    def __init__(self, message: str = "") -> None: ...

class Player:
    """Somebody who plays for a team."""

    name: str
    points: float
    team: str
    def __new__(cls, name: str, points: float = 0.0, team: str = "none") -> Player: ...
    def __eq__(self, other: object) -> bool: ...
    def win(self, points: float) -> None: ...

def top_names(players: Sequence[Player], limit: int = 10) -> list[str]:
    """The names of the players with the most points."""

def average(players: Sequence[Player]) -> float: ...
