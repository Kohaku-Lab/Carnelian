# Neon Blocks

A falling-block game for the terminal with a neon ANSI board and a synthwave soundtrack.
The game uses the synthwave showcase's oscillators, sequencer patterns, effects and
WAV encoder directly when it renders its audio.

From the repository root, run the game with:

```sh
carnelian run examples/showcases/neon_blocks/main.crn
```

Controls are `←` and `→` to move, `↑` to rotate clockwise, `Z` to rotate counterclockwise, `C` to hold, `↓` to soft drop,
`Space` to slam, and `Q` to quit. Press `R` after a game over to restart. Use a
deterministic opening sequence with `--seed 7`.
Pieces use a shuffled 7-bag, so every set of seven pieces contains one of each tetromino.
Pieces get about a 1.5-second landing lock delay, so you can still rotate or move
after touching down without waiting through a long sequence of gravity steps.
Manual soft drop moves a piece without starting that lock timer. Release `↓` and
the automatic gravity lock window remains available for a rotation.

The game uses the fullscreen alternate terminal screen. Its soundtrack is rendered
in memory when play starts and streamed as a continuously repeating live PCM loop
to `aplay`, `paplay`, or `ffplay`. It does not read a pre-recorded WAV during
gameplay. Install one of those players on the machine running the game to hear it
over SSH.

The board paints its empty cells black and uses a hatched, bright ghost piece so
the landing shadow remains visible on terminals whose default background is gray.

Render the music loop separately with:

```sh
carnelian run examples/showcases/neon_blocks/main.crn --music
```

That writes `neon_blocks.wav`, a 40-second 44.1 kHz mono seamless loop using the
full 24-bar Korobeiniki arrangement from [`../synthwave`](../synthwave/). It includes
the variable-length melody, counter-melody, eighth-note bass, pads, arpeggio,
turnaround fills and delay-tail processing from that showcase.

The rules can be checked without opening a terminal:

```sh
carnelian run examples/showcases/neon_blocks/tests.crn
```
