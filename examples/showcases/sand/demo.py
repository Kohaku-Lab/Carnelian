"""Interactive Carnelian falling-sand showcase and deterministic capture tool."""

from __future__ import annotations

import argparse
import os
import time
from pathlib import Path

import imageio.v3 as imageio
import pygame

import carnelian

carnelian.allow_imports()
from sand import Material, SandWorld  # noqa: E402

WIDTH = 240
HEIGHT = 160
SCALE = 4
PALETTE = {
    Material.Sand: (237, 184, 67),
    Material.Water: (48, 164, 255),
    Material.Lava: (255, 77, 25),
    Material.Fire: (255, 215, 45),
    Material.Wood: (139, 78, 42),
    Material.Stone: (112, 124, 145),
    Material.Acid: (104, 255, 106),
}
MATERIALS = list(PALETTE)
KEYS = {
    pygame.K_1: Material.Sand,
    pygame.K_2: Material.Water,
    pygame.K_3: Material.Lava,
    pygame.K_4: Material.Fire,
    pygame.K_5: Material.Wood,
    pygame.K_6: Material.Stone,
    pygame.K_7: Material.Acid,
}


def draw_world(canvas: pygame.Surface, world: SandWorld) -> None:
    """Display Carnelian's finished RGB buffer without a Python cell loop."""
    raw = world.image()
    image = pygame.image.frombuffer(raw, (WIDTH, HEIGHT), "RGB")
    canvas.blit(image, (0, 0))


def scripted_world() -> SandWorld:
    """Create the empty deterministic world used by the staged scene."""
    return SandWorld(WIDTH, HEIGHT, seed=17)


def paint_segment(
    world: SandWorld, start: tuple[int, int], end: tuple[int, int], radius: int, kind: Material
) -> None:
    """Paint all grid points between two mouse samples so fast strokes have no gaps."""
    x0, y0 = start
    x1, y1 = end
    distance = max(abs(x1 - x0), abs(y1 - y0), 1)
    for index in range(distance + 1):
        fraction = index / distance
        world.paint(
            round(x0 + (x1 - x0) * fraction), round(y0 + (y1 - y0) * fraction), radius, kind
        )


def block(world: SandWorld, left: int, top: int, right: int, bottom: int, kind: Material) -> None:
    """Fill a rectangle with one material."""
    for y in range(top, bottom):
        for x in range(left, right):
            world.paint(x, y, 0, kind)


def stage_scene(world: SandWorld, frame: int) -> None:
    """Build the set, then pour one thing after the other."""
    if frame == 0:
        block(world, 0, 152, WIDTH, HEIGHT, Material.Stone)
        block(world, 4, 96, 9, 152, Material.Stone)
        block(world, 96, 96, 101, 152, Material.Stone)
        for left in (112, 132, 152):
            block(world, left, 84, left + 4, 152, Material.Wood)
        for top in (80, 104, 128):
            block(world, 108, top, 160, top + 4, Material.Wood)
        block(world, 176, 92, 236, 97, Material.Stone)
        block(world, 176, 70, 180, 92, Material.Stone)
        block(world, 232, 70, 236, 92, Material.Stone)
    if frame < 120 and frame % 6 == 0:
        world.paint(30, 30, 5, Material.Water)
    if 130 <= frame < 238 and frame % 12 == 0:
        world.paint(50, 24, 3, Material.Sand)
    if 240 <= frame < 300 and frame % 8 == 0:
        world.paint(78, 24, 3, Material.Lava)
    if frame == 250:
        world.paint(134, 150, 3, Material.Fire)
    if 340 <= frame < 440 and frame % 10 == 0:
        world.paint(206, 40, 4, Material.Acid)


def capture(output: Path, frames: int, fps: int) -> None:
    """Record the staged scene, every second step, and a still from the middle of it."""
    os.environ.setdefault("SDL_VIDEODRIVER", "dummy")
    pygame.init()
    canvas = pygame.Surface((WIDTH, HEIGHT))
    world = scripted_world()
    captured: list[pygame.Surface] = []
    for frame in range(frames):
        stage_scene(world, frame)
        world.step()
        draw_world(canvas, world)
        if frame == 300:
            large = pygame.transform.scale(canvas, (WIDTH * SCALE, HEIGHT * SCALE))
            pygame.image.save(large, output.with_suffix(".png"))
        if frame % 2 == 0:
            captured.append(pygame.transform.scale(canvas, (WIDTH * 2, HEIGHT * 2)))
    frames_rgb = [pygame.surfarray.array3d(frame).swapaxes(0, 1) for frame in captured]
    imageio.imwrite(output, frames_rgb, duration=2000 / fps, loop=0)
    pygame.quit()


def picker_rect(index: int) -> pygame.Rect:
    """Return the screen rectangle for one material picker entry."""
    return pygame.Rect(8 + index * 48, 34, 44, 24)


def draw_picker(screen: pygame.Surface, selected: Material, font: pygame.font.Font) -> None:
    """Draw every material and mark the selected entry."""
    for index, kind in enumerate(MATERIALS):
        rect = picker_rect(index)
        pygame.draw.rect(screen, PALETTE[kind], rect)
        border = (255, 255, 255) if kind == selected else (35, 40, 55)
        pygame.draw.rect(screen, border, rect, 3 if kind == selected else 1)
        label = font.render(str(index + 1), True, (10, 10, 18))
        screen.blit(label, (rect.x + 17, rect.y + 4))


def run() -> None:
    """Run the interactive toy or its scripted capture mode."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--capture", type=Path)
    parser.add_argument("--frames", type=int, default=560)
    parser.add_argument("--fps", type=int, default=60)
    args = parser.parse_args()
    if args.capture:
        capture(args.capture, args.frames, args.fps)
        return

    pygame.init()
    screen = pygame.display.set_mode((WIDTH * SCALE, HEIGHT * SCALE))
    canvas = pygame.Surface((WIDTH, HEIGHT))
    pygame.display.set_caption("Carnelian · Falling Sand")
    world = SandWorld(WIDTH, HEIGHT, seed=17)
    selected = Material.Sand
    radius = 4
    eraser = False
    paused = False
    clock = pygame.time.Clock()
    font = pygame.font.Font(None, 22)
    running = True
    previous: tuple[int, int] | None = None
    fps = 0.0
    last_time = time.perf_counter()
    while running:
        for event in pygame.event.get():
            if event.type == pygame.QUIT:
                running = False
            elif event.type == pygame.KEYDOWN:
                if event.key in KEYS:
                    selected = KEYS[event.key]
                    eraser = False
                elif event.key == pygame.K_e:
                    eraser = not eraser
                elif event.key == pygame.K_c:
                    world = SandWorld(WIDTH, HEIGHT, seed=17)
                elif event.key == pygame.K_SPACE:
                    paused = not paused
                elif event.key == pygame.K_ESCAPE:
                    running = False
            elif event.type == pygame.MOUSEWHEEL:
                radius = max(1, min(18, radius + event.y))
            elif event.type == pygame.MOUSEBUTTONDOWN and event.button == 1:
                screen_x, screen_y = event.pos
                picker_index = next(
                    (
                        index
                        for index in range(len(MATERIALS))
                        if picker_rect(index).collidepoint(screen_x, screen_y)
                    ),
                    None,
                )
                if picker_index is not None:
                    selected = MATERIALS[picker_index]
                    eraser = False
                    previous = None
                else:
                    previous = None
        position = pygame.mouse.get_pos()
        current = (position[0] // SCALE, position[1] // SCALE)
        in_picker = any(picker_rect(at).collidepoint(position) for at in range(len(MATERIALS)))
        if pygame.mouse.get_pressed()[0] and not in_picker:
            kind = Material.Empty if eraser else selected
            paint_segment(world, previous or current, current, radius, kind)
            previous = current
        else:
            previous = None
        if not paused:
            world.step()
        draw_world(canvas, world)
        pygame.transform.scale(canvas, screen.get_size(), screen)
        draw_picker(screen, selected, font)
        cursor = (position[0], position[1])
        pygame.draw.circle(screen, (255, 255, 255), cursor, radius * SCALE, 2)
        status = "PAUSED" if paused else f"{fps:4.1f} FPS"
        label = f"{'ERASER' if eraser else selected}  brush {radius}  {status}"
        screen.blit(font.render(label, True, (235, 240, 255)), (12, 10))
        pygame.display.flip()
        now = time.perf_counter()
        elapsed = now - last_time
        fps = 1.0 / elapsed if elapsed else 0.0
        last_time = now
        clock.tick(60)
    pygame.quit()


if __name__ == "__main__":
    run()
