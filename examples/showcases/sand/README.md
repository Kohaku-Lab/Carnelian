# Falling sand

In this folder with the repository's Python environment active:

```sh
uv pip install pygame-ce
cargo fetch --manifest-path ../../../Cargo.toml
python demo.py
```

Press 1–7 or click a color for sand, water, lava, fire, wood, stone or acid.
Drag the left mouse button to paint. The wheel sets the brush size, E toggles
the eraser, C clears, Space pauses and Esc quits. Try pouring water onto lava.

[demo.py](demo.py) sends brush strokes to [sand.crn](sand.crn) and gives its
RGB bytes to `pygame.image.frombuffer`. The first import builds the extension
offline with the PyO3 crates fetched during setup.
`python check_sand.py` checks motion, reactions and pixels without a window.

## What does it take to add acid?

In a copy of `sand.crn`, leave `Acid` in `enum Material`, but remove
`| Material.Acid` in `move_grain` and the two-line `case Material.Acid:` in
`image`. Run `carnelian check` on the copy. Both `match` statements report
“there is no case for `Material.Acid`”. Restore the first to let acid flow
like water, then the second to color it green. Check after each change.

The compiler can name missing cases, not missing behavior. The reaction with
wood and stone in `react` and the halo in `glow` are separate `if` branches.
