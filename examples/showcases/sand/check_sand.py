"""Executable behavioural checks for the Carnelian falling-sand showcase."""

from __future__ import annotations

import os
import subprocess
import sys
import time
from collections.abc import Iterator
from pathlib import Path

os.environ.setdefault("SDL_VIDEODRIVER", "dummy")
import pygame

import carnelian

carnelian.allow_imports()
import demo  # noqa: E402
from demo import HEIGHT, KEYS, WIDTH, Material, SandWorld, picker_rect, run  # noqa: E402

ROOT = Path(__file__).parent


def count(world: SandWorld, kind: Material) -> int:
    """Count one material in a world."""
    return sum(cell == kind for cell in world.cells)


def check_physics() -> None:
    """Check falling, conservation, heaps, levels and reactions."""
    world = SandWorld(20, 20, 3)
    world.paint(10, 0, 0, Material.Sand)
    for row in range(1, 20):
        world.step()
        assert world.at(10, row) == Material.Sand
    column = SandWorld(20, 20, 3)
    column.paint(10, 0, 0, Material.Sand)
    column.paint(10, 1, 0, Material.Sand)
    column.paint(10, 2, 0, Material.Sand)
    for _ in range(17):
        column.step()
    assert [column.at(10, row) for row in range(17, 20)] == [Material.Sand] * 3
    heap = SandWorld(30, 24, 4)
    heap.paint(15, 0, 6, Material.Sand)
    initial = count(heap, Material.Sand)
    for _ in range(30):
        before = list(heap.cells)
        heap.step()
        assert count(heap, Material.Sand) == initial
        moved = [
            index
            for index, (old, new) in enumerate(zip(before, heap.cells, strict=True))
            if old != new
        ]
        assert len(moved) <= initial * 2
    water = SandWorld(30, 20, 5)
    water.paint(15, 10, 5, Material.Water)
    for _ in range(600):
        water.step()
    depths = [sum(water.at(x, y) == Material.Water for y in range(20)) for x in range(30)]
    assert max(depths) - min(depths) <= 1, depths
    sinking = SandWorld(20, 20, 6)
    sinking.paint(10, 3, 0, Material.Sand)
    sinking.paint(10, 10, 4, Material.Water)
    for _ in range(16):
        sinking.step()
    assert sinking.at(10, 19) == Material.Sand
    for first, second in ((Material.Water, Material.Lava), (Material.Lava, Material.Water)):
        reaction = SandWorld(8, 8, 7)
        reaction.set_at(3, 3, first)
        reaction.set_at(3, 4, second)
        reaction.step()
        assert Material.Stone in reaction.cells and Material.Steam in reaction.cells
    fire = SandWorld(16, 16, 8)
    fire.paint(8, 10, 3, Material.Wood)
    fire.set_at(8, 9, Material.Fire)
    for _ in range(50):
        fire.step()
    assert count(fire, Material.Fire) == 0
    acid = SandWorld(12, 12, 9)
    acid.paint(6, 6, 3, Material.Stone)
    acid.set_at(6, 1, Material.Acid)
    for _ in range(12):
        acid.step()
    assert count(acid, Material.Stone) < 29
    same_a = SandWorld(16, 16, 10)
    same_b = SandWorld(16, 16, 10)
    for world in (same_a, same_b):
        world.paint(8, 1, 4, Material.Sand)
        world.paint(8, 8, 4, Material.Water)
    for _ in range(10):
        same_a.step()
        same_b.step()
    assert same_a.image() == same_b.image()


def check_walkthrough() -> None:
    """Check the intentionally refused acid walkthrough and its recorded compiler text."""
    for file in sorted((ROOT / "acid").glob("*.crn")):
        result = subprocess.run(
            [sys.executable, "-m", "carnelian", "check", file.name],
            cwd=file.parent,
            capture_output=True,
            text=True,
        )
        message = file.with_suffix(".txt")
        expected = message.read_text() if message.exists() else ""
        assert (result.returncode != 0) == message.exists(), file.name
        assert result.stdout + result.stderr == expected, file.name


def check_window() -> None:
    """Drive the window as a player does, and look at what it paints."""
    made: list[SandWorld] = []

    class Seen(SandWorldSpy):
        worlds = made

    pointer = {"at": (0, 0), "down": False}
    steps = iter(script(pointer))
    real = pygame.event.get, pygame.mouse.get_pos, pygame.mouse.get_pressed, demo.SandWorld
    pygame.event.get = lambda: next(steps)
    pygame.mouse.get_pos = lambda: pointer["at"]
    pygame.mouse.get_pressed = lambda: (pointer["down"], False, False)
    demo.SandWorld = Seen
    arguments, sys.argv = sys.argv, ["demo.py"]
    try:
        run()
    finally:
        pygame.event.get, pygame.mouse.get_pos, pygame.mouse.get_pressed, demo.SandWorld = real
        sys.argv = arguments

    painted = [kind for world in made for kind in world.painted]
    for kind in KEYS.values():
        assert painted.count(kind) >= 2, f"{kind} was not painted by key and by click"
    assert Material.Empty in painted, "the eraser paints nothing"
    assert len(made) == 2, "C does not clear"
    assert 6 in made[-1].radii, "the wheel does not change the brush"


class SandWorldSpy:
    """A world that remembers what was painted into it."""

    worlds: list[SandWorldSpy]

    def __init__(self, width: int, height: int, seed: int = 1):
        self.world = SandWorld(width, height, seed)
        self.painted: list[Material] = []
        self.radii: list[int] = []
        self.worlds.append(self)

    def paint(self, x: int, y: int, radius: int, kind: Material) -> None:
        """Remember the paint, and pass it on."""
        self.painted.append(kind)
        self.radii.append(radius)
        self.world.paint(x, y, radius, kind)

    def step(self) -> None:
        """Go on by one step."""
        self.world.step()

    def image(self) -> bytes:
        """The picture of the world."""
        return self.world.image()


def script(pointer: dict[str, object]) -> Iterator[list[pygame.event.Event]]:
    """What a player does, with the events of one frame at a time."""

    def key(code: int) -> list[pygame.event.Event]:
        return [pygame.event.Event(pygame.KEYDOWN, key=code)]

    def paint_at(place: tuple[int, int]) -> Iterator[list[pygame.event.Event]]:
        pointer.update(at=place, down=True)
        yield [pygame.event.Event(pygame.MOUSEBUTTONDOWN, button=1, pos=place)]
        pointer.update(down=False)
        yield []

    # Each material by its key, then by a click on its color; the paint goes close below the picker.
    for index, code in enumerate(KEYS):
        yield key(code)
        yield from paint_at((100 + index * 90, 120))
    for index in range(len(KEYS)):
        yield from paint_at(picker_rect(index).center)
        yield from paint_at((100 + index * 90, 120))

    yield key(pygame.K_e)
    yield from paint_at((300, 300))
    yield key(pygame.K_c)
    yield key(pygame.K_1)
    yield [pygame.event.Event(pygame.MOUSEWHEEL, y=2)]
    yield from paint_at((300, 300))
    yield key(pygame.K_SPACE)
    yield key(pygame.K_SPACE)
    yield [pygame.event.Event(pygame.QUIT)]


def main() -> None:
    """Run all showcase checks and print their measured timings."""
    check_physics()
    check_walkthrough()
    check_window()
    world = SandWorld(WIDTH, HEIGHT, 11)
    start = time.perf_counter()
    for _ in range(10):
        world.step()
    step_ms = (time.perf_counter() - start) * 100
    print("falling, column, heap, level, sinking, reactions, determinism: PASS")
    print("walkthrough compiler diagnostic: PASS")
    print("dummy SDL event loop controls: PASS")
    print(f"step benchmark: {step_ms:.3f} ms, grid {WIDTH}x{HEIGHT}")


if __name__ == "__main__":
    main()
