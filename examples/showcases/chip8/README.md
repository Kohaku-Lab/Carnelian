# CHIP-8 • Ricochet

Watch a cut gem bounce between dotted rails under a pixel-art CARNELIAN
sign. Each hit on the lower rail scores a point. The cartridge draws
everything, including its three-digit counter, with CHIP-8 instructions.

From the repository root with Carnelian installed, run any of these commands.

```sh
# Disassemble the first instructions and print three plain Unicode frames.
carnelian run examples/showcases/chip8/main.crn

# Animate Ricochet in an ANSI terminal with at least 67 columns and 20 lines.
carnelian run examples/showcases/chip8/main.crn -- --play

# Play a raw CHIP-8 cartridge. Omit CHIP8_PLAY for snapshots.
carnelian run examples/showcases/chip8/main.crn -- --play --rom path/to/game.ch8

# Check the source and run the instruction and cartridge tests.
carnelian check examples/showcases/chip8/main.crn
carnelian run examples/showcases/chip8/tests.crn
```

In playback, type hex digits and press Enter to set the held keys. For
example, `4a` holds 4 and A together. An empty line releases all keys.
Type `q` and press Enter to quit. Input is line-based, so games requiring
fast key changes may be awkward. Sound uses the terminal bell.

## Inside the machine

- [cpu.crn](cpu.crn) holds 4 KiB of RAM, sixteen byte registers including
  flag register VF, I, PC, SP, a 16-entry `u16` return stack, and two 60 Hz
  timers. The font starts at 0x050 and programs at 0x200. `read_bytes`
  loads 2–3584 bytes, including any trailing sprite data.
- [opcode.crn](opcode.crn) masks and shifts each big-endian word into a
  typed `Opcode`. An exhaustive `match` in `Cpu.step(mutable self)` executes
  it. Checked errors distinguish invalid opcodes, ROM faults and I/O errors.
- [display.crn](display.crn) XORs sprites into 64 × 32 pixels. VF records
  erasures. Each terminal cell combines two pixels into a space, ▀, ▄ or █.
- [roms.crn](roms.crn) assembles Ricochet from words and sprite rows.
  Follow the call to 0x2D0 to see FX33 split the score into decimal digits,
  FX65 load them and FX29 select each glyph.
- [main.crn](main.crn) runs 12 instructions per tick for disk ROMs and
  160 for the timer-paced demo. Small inline Rust functions handle the
  environment, nonblocking line input and wall clock. Snapshots use a
  fixed random seed, no keys and no sleeps.

This dialect shifts VX in place, preserves I on FX55/FX65, wraps I at
12 bits on FX1E, and wraps sprites across both edges. FX0A accepts a held
key. Native RCA 1802 calls (0NNN) and extended CHIP-8 dialects are unsupported.
