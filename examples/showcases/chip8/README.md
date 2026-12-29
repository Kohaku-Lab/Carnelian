# CHIP-8: Ricochet

A gem bounces between dotted rails. Each hit on the lower rail scores a point.
[roms.crn](roms.crn) assembles this demo from instruction words and sprite rows
written for this example, under the [repository license](../../../LICENSE).
No third-party cartridge is included.

Run these in this folder:

```sh
carnelian run main.crn
carnelian run main.crn --play
carnelian run tests.crn
```

The first command disassembles the opening instructions and prints three Unicode
snapshots. `--play` animates the screen in an ANSI terminal (67 columns, 20 rows).
Press `q` to quit immediately. For a raw cartridge of your own, add `--rom game.ch8` and
adjust the instructions per timer tick with `--cycles 12` (default 160).
Type hex digits like `4a` and press Enter to hold those keys. Press Enter alone to release them.
Sound uses the terminal bell.

Start with [decode](opcode.crn) and the `match` in [Cpu.step](cpu.crn).
Follow the call to 0x2D0: FX33 splits the score into decimal digits, FX65
loads them, FX29 selects a glyph and [draw](display.crn) toggles its pixels.

This dialect shifts VX in place, preserves I on FX55/FX65, wraps I at 12 bits
on FX1E and wraps sprites across both edges. FX0A accepts a held key.
Native RCA 1802 calls and extended CHIP-8 dialects are unsupported.
