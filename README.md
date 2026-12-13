# Translop

**Translop v0.2.0** is a desktop app that helps musicians work out notes,
chords and rhythms from recordings. It slows audio down **without changing the pitch**,
loops tricky sections, and shows spectrum, piano and tuning aids while the
music plays — the classic transcription-assistant workflow (it does **not**
generate sheet music or MIDI automatically).

Written in Rust with `eframe`/`egui`, dark-themed like modern audio/artcraft
tools, with all audio decoding and effects handled by the `ffmpeg` command
line tool that the app drives for you.

## Feature overview

![Translop screenshot](docs/images/screenshot.png)

- Open WAV/MP3/FLAC/OGG/… files (anything ffmpeg reads), or record from your microphone.
- Waveform display: drag to highlight a section, click to move the play cursor,
  click outside the highlight to clear it. Mouse wheel scrolls/zooms; a nav
  strip offers jump/scroll/zoom controls and a follow-cursor toggle.
- **Speed 10–200 %** without pitch change (½/¾/1 presets etc.), pitch shift
  ±12 semitones plus fine tuning in cents (uses ffmpeg `rubberband` when
  available), stereo balance, 3-band EQ, master level — all in the floating
  **FX window** (F11) and the sidebar.
- Channel mixer: per-channel gain, mute/solo, center-cut (removes common
  content, e.g. to isolate sides).
- **Loops**: save any selection as a named loop (A, B, C…), `Go` jumps
  straight in and repeats it; the selection also repeats on its own.
- **Spectrum strip** (log frequency bars, see [docs/spectrum.md](docs/spectrum.md))
  and a **piano strip** that lights up the currently sounding key.
- **Tuning aid** readout (note name, Hz, cents deviation, green when within
  10 cents) and a multi-item **text/notepad pane** you can save to a file.
- Playback follow-cursor, selection repeat, keyboard shortcuts
  (`Space` play/stop, `S` stop, `L` loop, `F11` FX window).

## Building

You need Rust (1.80+) and `ffmpeg` on your PATH.

```bash
cargo build --release
# run
./target/release/translop
```

 Handy test/dev flags:

```bash
translop --open file.wav            # load a file at startup
translop --screenshot out.png       # draw ~60 frames, save the window picture, exit
translop --screenshot out.png --open file.wav
```

`--screenshot` never steals window focus and is used by the automated checks.

## Why ffmpeg?

Instead of linking a C audio library at build time, Translop runs `ffmpeg`
processes for decoding, effects (atempo/rubberband/firequalizer/pan/volume)
and PulseAudio playback/recording. That keeps the build dependency-free at
the cost of needing `ffmpeg` installed. Recording writes a WAV in your OS
temp directory and opens it when you press record again.

## Docs

- [docs/usage.md](docs/usage.md) — the main window, playback, loops, saving text.
- [docs/effects.md](docs/effects.md) — every effect and what it does.
- [docs/spectrum.md](docs/spectrum.md) — how the spectrum analyzer works and
  what it shows.
- [docs/troubleshooting.md](docs/troubleshooting.md) — common setup problems.

## How it was made

This app was rebuilt from scratch in Rust (`eframe`/`egui` 0.31) as a
clean-room recreation of a music transcription assistant the maintainer uses:
it follows the described feature set (slow-down without pitch change,
looping, tone/channel aids, no auto-notation) rather than copying any
original code or artwork. All audio I/O flows through the system `ffmpeg`
binary; the UI is drawn with egui; screenshots are captured from inside the
app's own GL paint callback for automated visual checks (with a small
post-processing repair for stale top rows). The repo contains the full
source (small modules: `state`, `actions`, `jobs`, `audio`, `dsp`,
`effects_window`, panel modules and `shot.rs`), docs and release workflows.

## License

MIT — see the LICENSE file (add your own if you fork this).
