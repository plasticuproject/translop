# Troubleshooting

## ffmpeg missing

Translop drives the `ffmpeg` binary for decoding, effects, playback and
recording. Without it the app opens but audio fails with a message in the
status line.

- Debian/Ubuntu: `sudo apt install ffmpeg`
- Fedora: `sudo dnf install ffmpeg`
- macOS (Homebrew): `brew install ffmpeg`
- Windows: `winget install Gyan.FFmpeg` (or download a build from
  gyan.dev / BtbN and put `ffmpeg.exe` on PATH)

Check with `ffmpeg -version`.

## Pitch shift says "unavailable"

The app probes whether your ffmpeg includes the `rubberband` filter
(`ffmpeg -hide_banner -filters | grep rubberband`). Some distribution
builds leave it out; install a build with librubberband enabled or use the
speed controls and detune in your DAW instead. Everything else works
without it.

## No sound / playback fails

- Check that PulseAudio/PipeWire is running (`pactl info` on Linux); the app
  plays through ffmpeg's `pulse` output on the default device.
- On macOS/Windows the pulse output is not used by ffmpeg; if your build of
  ffmpeg lacks a native audio output here, playback will error in the status
  line — use a build with `-f avfoundation` (macOS) or `-f dshow`/`wasapi`
  (Windows) support if you compile ffmpeg yourself.

## Recording does nothing

Recording uses ffmpeg's pulse input (Linux) and needs a default source.
Recording writes to the OS temp directory; nothing is saved until you press
the record button again.

## The window looks small or blurry

The screenshot/automation mode relies on the window being where the
compositor places it; on Wayland, desktop-wide pixel capture is restricted
by the desktop itself (this is why the app captures its own GL buffer
instead of grabbing the screen).

## Screenshot gives a black strip at the top

The GL capture can read a few stale rows at the very top of the buffer; they
are repaired automatically in a post-processing step after saving
(`tools/repair_top_rows.py`, runs with your system python3).
