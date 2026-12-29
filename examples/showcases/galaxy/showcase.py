"""Run the same galaxy in two processes and display the newest picture from each."""

import importlib
import multiprocessing
import os
import runpy
import time
from collections import deque
from concurrent.futures import ProcessPoolExecutor
from contextlib import ExitStack
from pathlib import Path

import pygame

import carnelian

HERE = Path(__file__).resolve().parent
WIDTH, HEIGHT, STARS = 440, 500, 24_000
RATE, GAP, TOP = 60, 12, 65
WINDOW = (WIDTH * 2 + GAP * 3, TOP + HEIGHT + 32)
Point = tuple[float, float] | None


def model(compiled: bool):
    """Load the compiled extension or adapt the same source with the repository's Python reader."""
    if compiled:
        os.environ["CARGO_NET_OFFLINE"] = "true"
        carnelian.allow_imports()
        return importlib.import_module("galaxy").Galaxy

    reader = runpy.run_path(str(HERE.parents[2] / "tests/python/as_python.py"))
    source = (HERE / "galaxy.crn").read_text(encoding="utf-8")
    source = source.replace("from std.math import PI,", "from math import pi as PI,")
    return reader["as_python"](source).Galaxy


def start(compiled: bool) -> bytes:
    """Create a fresh galaxy in this worker and draw its first frame."""
    global world
    world = model(compiled)(WIDTH, HEIGHT, STARS)
    return world.step(False, 0.0, 0.0, 1 / RATE)


def advance(hole: Point) -> tuple[float, bytes]:
    """Move the stars by one tick and time the simulation and drawing together."""
    x, y = hole or (0.0, 0.0)
    begin = time.perf_counter()
    picture = world.step(hole is not None, x, y, 1 / RATE)
    return time.perf_counter() - begin, picture


class Side:
    """One independent worker with at most one frame in progress."""

    def __init__(self, stack: ExitStack, compiled: bool):
        """Start the worker with a fresh Python interpreter."""
        pool = ProcessPoolExecutor(max_workers=1, mp_context=multiprocessing.get_context("spawn"))
        self.pool = stack.enter_context(pool)
        self.first = self.pool.submit(start, compiled)
        self.next_frame = None
        self.shown: deque[float] = deque()
        self.seconds = 0.0

    def update(self, hole: Point) -> None:
        """Pick up a finished picture and request the next without waiting."""
        if self.next_frame is None:
            self.picture = self.first.result()
        elif not self.next_frame.done():
            return
        else:
            self.seconds, self.picture = self.next_frame.result()

        self.shown.append(time.perf_counter())
        self.next_frame = self.pool.submit(advance, hole)

    def rate(self) -> int:
        """Count the new pictures shown in the last second."""
        cutoff = time.perf_counter() - 1
        while self.shown and self.shown[0] < cutoff:
            self.shown.popleft()
        return len(self.shown)


def left(index: int) -> int:
    """The left edge of a galaxy in the window."""
    return GAP + index * (WIDTH + GAP)


def pointer() -> Point:
    """Translate a drag in either view to coordinates relative to the center."""
    if pygame.mouse.get_pressed()[0]:
        x, y = pygame.mouse.get_pos()
        for index in range(2):
            dx, dy = x - left(index), y - TOP
            if 0 <= dx < WIDTH and 0 <= dy < HEIGHT:
                return dx - WIDTH / 2, dy - HEIGHT / 2
    return None


def show(sides: list[Side]) -> None:
    """Display both simulations and their measured frame rates until the window closes."""
    pygame.init()
    screen = pygame.display.set_mode(WINDOW)
    pygame.display.set_caption("One galaxy, twice")
    font = pygame.font.Font(None, 27)
    clock = pygame.time.Clock()

    while True:
        for event in pygame.event.get():
            if event.type == pygame.QUIT or (
                event.type == pygame.KEYDOWN and event.key == pygame.K_ESCAPE
            ):
                return

        screen.fill((3, 4, 10))
        hole = pointer()
        for index, side in enumerate(sides):
            side.update(hole)
            image = pygame.image.frombuffer(side.picture, (WIDTH, HEIGHT), "RGB")
            screen.blit(image, (left(index), TOP))
            name = "Carnelian" if index else "Python"
            label = f"{name}: {side.rate()} FPS, {side.seconds * 1000:.1f} ms per step"
            color = (105, 215, 255) if index else (255, 180, 95)
            screen.blit(font.render(label, True, color), (left(index), 22))

        hint = f"{STARS:,} stars   |   Drag: black hole   |   Esc: quit"
        screen.blit(font.render(hint, True, (190, 200, 220)), (GAP, TOP + HEIGHT + 6))
        pygame.display.flip()
        clock.tick(RATE)


def main() -> None:
    """Compare the opening pictures before starting the display."""
    with ExitStack() as stack:
        sides = [Side(stack, compiled) for compiled in (False, True)]
        if sides[0].first.result() != sides[1].first.result():
            raise SystemExit("The opening pictures differ")
        stack.callback(pygame.quit)
        show(sides)


if __name__ == "__main__":
    main()
