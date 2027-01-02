# Bad Apple in the terminal

This demo uses the full-length arrangement in the sibling `synthwave` showcase. It renders a
three-minute-thirty-nine-second instrumental arrangement with explicit intro, verse, chorus, breakdown, modulation,
climax and outro sections, prints a terminal loudness picture, and can hand the resulting WAV to a terminal audio
player.

The score lives in `../synthwave/bad_apple_score.crn`, and the renderer is `../synthwave/bad_apple.crn`. Oscillators,
effects and RIFF/WAVE encoding come from the same synthwave modules.

```console
cd examples/showcases/synthwave
carnelian check bad_apple.crn bad_apple_score.crn
carnelian format --check bad_apple.crn bad_apple_score.crn
carnelian run --release bad_apple.crn --bpm 138 --output bad_apple.wav
ffplay bad_apple.wav
```

`--play` tries `ffplay` on Linux, `afplay` on macOS, and PowerShell on Windows. On Linux it falls back to `aplay` when
`ffplay` is unavailable. To render without starting a player, omit `--play`.

The default output is `bad_apple.wav` in the current folder. Use `--output`/`-o` to choose another path and
`--bpm`/`-b` to change the tempo. The generated file is mono, 44.1 kHz and 16-bit PCM. The full arrangement lasts
3:39 at the default tempo.

The generated `bad_apple_terminal.mp4` recording places the reference-timed black-and-white sequence inside a terminal
frame. Open `bad_apple_demo.html` beside it for a playable full-length preview.

The recording audio uses the synth render from that full arrangement. The standalone WAV is mono, 44.1 kHz, and
contains the score's 126 bars at 138 BPM. The latest score also includes the intro percussion groove with shaker,
bongos, congas, clap, and beat-4 stutters, carried into the opening build and interlude.

The MP4 uses beat-locked frame timing for the reference sequence. The opening transition that originally landed at
15.27 seconds is retimed to the score's 13.91-second hit, then the remainder is gently compensated so the full video
stays intact. Its muxed AAC track is conformed to the final video timeline, keeping the end drift below one frame.
