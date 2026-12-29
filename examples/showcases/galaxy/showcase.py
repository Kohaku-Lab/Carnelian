"""One galaxy twice: the same file run by Python on the left, and compiled on the right."""

import argparse
import subprocess
import sys
import threading
import time
from collections import deque
from collections.abc import Callable
from pathlib import Path

import pygame
from PIL import Image
from worker import ANSWER, HEIGHT, REQUEST, SIZE, STARS, WIDTH

HERE = Path(__file__).resolve().parent
RATE = 60
GAP, TOP, BOTTOM = 12, 74, 30
PANEL = 690
WINDOW = (WIDTH * 2 + GAP * 3, TOP + HEIGHT + BOTTOM)
WHITE, GRAY = (240, 243, 255), (140, 150, 180)
SIDES = (("python", "Python", (255, 180, 95)), ("compiled", "Carnelian", (105, 215, 255)))


class Side:
    """One of the two, with a process that goes on at its own pace, but never faster than time."""

    def __init__(self, mode: str):
        self.process = subprocess.Popen(
            [sys.executable, str(HERE / "worker.py"), mode],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
        )
        self.lock = threading.Lock()
        self.hole: tuple[float, float] | None = None
        self.picture, self.steps, self.took = b"", 0, 0.0
        self.is_new = self.is_done = False
        self.shown: deque[float] = deque()
        self.seen = 0

        self.go = threading.Event()
        self.thread = threading.Thread(target=self.work, daemon=True)
        self.ask(None, False)
        self.thread.start()

    def ask(self, hole: tuple[float, float] | None, is_new: bool) -> tuple[float, bytes]:
        """One step of the simulation, and what it gives."""
        x, y = hole or (0.0, 0.0)
        self.process.stdin.write(REQUEST.pack(is_new, hole is not None, x, y, 1 / RATE))
        self.process.stdin.flush()
        took = ANSWER.unpack(self.process.stdout.read(ANSWER.size))[0]
        return took, self.process.stdout.read(SIZE)

    def work(self) -> None:
        """Does step after step. Who is late does not catch up."""
        self.go.wait()
        due = time.perf_counter()
        while not self.is_done:
            with self.lock:
                hole, is_new, self.is_new = self.hole, self.is_new, False
            took, picture = self.ask(hole, is_new)
            with self.lock:
                self.picture, self.took = picture, took
                self.steps = 1 if is_new else self.steps + 1

            due = max(due + 1 / RATE, time.perf_counter() - 1 / RATE)
            time.sleep(max(0.0, due - time.perf_counter()))

    def look(self) -> tuple[bytes, float, float, int]:
        """The newest picture, the seconds of a step, those simulated, and pictures per second."""
        now = time.perf_counter()
        with self.lock:
            picture, took, steps = self.picture, self.took, self.steps
        if steps != self.seen:
            self.seen = steps
            self.shown.append(now)
        while self.shown and now - self.shown[0] > 1.0:
            self.shown.popleft()
        return picture, took, steps / RATE, len(self.shown)

    def close(self) -> None:
        """Ends the process."""
        self.is_done = True
        self.go.set()
        self.thread.join(timeout=5)
        self.process.stdin.close()
        self.process.wait(timeout=5)


def left_of(at: int) -> int:
    """Where one of the two pictures begins."""
    return GAP + at * (WIDTH + GAP)


def hole_at(place: tuple[int, int]) -> tuple[float, float] | None:
    """What a place in the window is in the galaxy, in either picture."""
    for at in range(2):
        x, y = place[0] - left_of(at), place[1] - TOP
        if 0 <= x < WIDTH and 0 <= y < HEIGHT:
            return x - WIDTH / 2, y - HEIGHT / 2
    return None


def color_of(line: str) -> tuple[int, int, int]:
    """The color of a line of the source."""
    word = line.strip().split(" ")[0]
    if word.startswith(("#", '"""')):
        return 125, 165, 140
    if word in ("def", "class", "for", "if", "return"):
        return 255, 200, 120
    return 205, 214, 235


def draw_source(screen: pygame.Surface, font: pygame.font.Font) -> None:
    """The lines that both sides are running, below the middle of the two galaxies."""
    lines = (HERE / "galaxy.crn").read_text(encoding="utf-8").splitlines()
    begin = next(at for at, line in enumerate(lines) if "def step" in line)
    end = next(at for at, line in enumerate(lines) if "self._draw_stars()" in line)
    shown = lines[begin:end]

    height = 15
    panel = pygame.Surface((PANEL, height * len(shown) + 34), pygame.SRCALPHA)
    panel.fill((8, 11, 26, 225))
    pygame.draw.rect(panel, (90, 105, 150), panel.get_rect(), 1)
    panel.blit(font.render("galaxy.crn - both sides run this file", True, WHITE), (14, 8))
    for row, line in enumerate(shown):
        indent = (len(line) - len(line.lstrip())) * 6
        panel.blit(font.render(line.strip(), True, color_of(line)), (4 + indent, 28 + row * height))
    screen.blit(panel, ((WINDOW[0] - PANEL) // 2, TOP + HEIGHT - panel.get_height() - 8))


def draw(screen: pygame.Surface, sides: list[Side], fonts: list[pygame.font.Font]) -> None:
    """Both galaxies, with what was measured above them."""
    large, small = fonts
    screen.fill((3, 4, 10))
    for at, (side, (_, name, color)) in enumerate(zip(sides, SIDES, strict=True)):
        picture, took, simulated, shown = side.look()
        left = left_of(at)
        if picture:
            screen.blit(pygame.image.frombuffer(picture, (WIDTH, HEIGHT), "RGB"), (left, TOP))
        pygame.draw.rect(screen, color, (left - 1, TOP - 1, WIDTH + 2, HEIGHT + 2), 1)

        screen.blit(large.render(name, True, color), (left, 10))
        rate = large.render(f"{shown} FPS", True, color)
        screen.blit(rate, (left + WIDTH - rate.get_width(), 10))
        said = f"{took * 1000:.1f} ms for a step, {simulated:.1f} s simulated"
        screen.blit(small.render(said, True, GRAY), (left, 48))

    said = f"{STARS:,} stars, one file.  Drag: black hole   S: source   R: again   Esc: end"
    screen.blit(small.render(f"{said}   (at most {RATE} FPS)", True, GRAY), (GAP, WINDOW[1] - 22))


Events = Callable[[float], list[pygame.event.Event]]


def run(events: Events, after: Callable[[float, pygame.Surface, list[Side]], None]) -> None:
    """The window. `events` gives what the player does, and `after` sees each finished frame."""
    pygame.init()
    screen = pygame.display.set_mode(WINDOW)
    pygame.display.set_caption("Carnelian: one galaxy, twice")
    fonts = [pygame.font.Font(None, 40), pygame.font.Font(None, 20)]
    clock = pygame.time.Clock()

    # The compiled side comes first, because its file may have to be compiled.
    sides = [Side(mode) for mode, _, _ in reversed(SIDES)][::-1]
    for side in sides:
        side.go.set()
    begin = time.perf_counter()
    is_shown = is_dragged = is_done = False
    while not is_done:
        for event in events(time.perf_counter() - begin):
            key = event.key if event.type == pygame.KEYDOWN else None
            is_done = is_done or event.type == pygame.QUIT or key == pygame.K_ESCAPE
            is_shown = is_shown != (key == pygame.K_s)
            if event.type in (pygame.MOUSEBUTTONDOWN, pygame.MOUSEBUTTONUP):
                is_dragged = event.type == pygame.MOUSEBUTTONDOWN
            if event.type in (pygame.MOUSEBUTTONDOWN, pygame.MOUSEBUTTONUP, pygame.MOUSEMOTION):
                hole = hole_at(event.pos) if is_dragged else None
                for side in sides:
                    side.hole = hole
            if key == pygame.K_r:
                for side in sides:
                    side.is_new = True

        draw(screen, sides, fonts)
        if is_shown:
            draw_source(screen, fonts[1])
        pygame.display.flip()
        after(time.perf_counter() - begin, screen, sides)
        clock.tick(RATE)

    for side in sides:
        side.close()
    pygame.quit()


def scripted(marks: list[tuple[float, pygame.event.Event]]) -> Events:
    """A player who does each thing at its second."""
    left = deque(sorted(marks, key=lambda one: one[0]))

    def due(now: float) -> list[pygame.event.Event]:
        events = []
        while left and left[0][0] <= now:
            events.append(left.popleft()[1])
        return events

    return due


def film() -> list[tuple[float, pygame.event.Event]]:
    """What happens in the clip: calm, a black hole that passes, and the source."""

    def mouse(kind: int, part: float) -> pygame.event.Event:
        place = (left_of(1) + 400 - int(300 * part), TOP + 130 + int(200 * part))
        return pygame.event.Event(kind, pos=place, button=1)

    marks = [(3.0, mouse(pygame.MOUSEBUTTONDOWN, 0.0))]
    marks += [(3.0 + at / 20, mouse(pygame.MOUSEMOTION, at / 80)) for at in range(1, 81)]
    marks.append((7.05, mouse(pygame.MOUSEBUTTONUP, 1.0)))
    marks.append((9.0, pygame.event.Event(pygame.KEYDOWN, key=pygame.K_s)))
    marks.append((12.0, pygame.event.Event(pygame.QUIT)))
    return marks


def record(target: Path) -> None:
    """Films the window while it runs. Each picture stays for the time that it really did."""
    taken: list[tuple[float, pygame.Surface]] = []

    def keep(now: float, screen: pygame.Surface, sides: list[Side]) -> None:
        if not taken or now - taken[-1][0] >= 1 / 10:
            taken.append((now, screen.copy()))
        if now > 2.5 and not still.exists():
            pygame.image.save(screen, still)

    still = target.with_suffix(".png")
    still.unlink(missing_ok=True)
    run(scripted(film()), keep)

    # Times are rounded as a whole, so that the clip is as long as what it shows.
    size = (WINDOW[0] * 7 // 10, WINDOW[1] * 7 // 10)
    pictures = [
        Image.frombytes("RGB", WINDOW, pygame.image.tobytes(one, "RGB"))
        .resize(size)
        .quantize(80, dither=Image.Dither.NONE)
        for _, one in taken
    ]
    ends = [round((now - taken[0][0]) * 100) for now, _ in taken] + [1200]
    times = [max(2, b - a) * 10 for a, b in zip(ends, ends[1:], strict=False)]
    pictures[0].save(target, save_all=True, append_images=pictures[1:], duration=times, loop=0)


def main() -> None:
    """Opens the window, or records the clip."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--record", type=Path, help="write a clip and a picture, and end")
    target = parser.parse_args().record
    if target:
        record(target)
    else:
        run(lambda now: pygame.event.get(), lambda now, screen, sides: None)


if __name__ == "__main__":
    main()
