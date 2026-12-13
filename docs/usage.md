# Using Translop

## The main window

```
+--------------------------------------------------------------+
| Translop   File  Edit  Spectrum  Loop  Text  Sound  Help      |  <- dark chrome
| [open] [rec] | [play] [stop] | [jump] [loop] | [spectrum] fx   |  <- toolbar
| ------------+------------------------------+----------------- |
| Speed etc.  |  waveform (drag = select)    |                  |
| sidebar     |  loop markers + play cursor  |                  |
| ------------+------------------------------+----------------- |
| spectrum strip (log frequency bars)                           |
| piano strip (lights up the sounding key)                      |
| Loops / Text pane                                             |
| status line                                                   |
+--------------------------------------------------------------+
```

## Loading audio

- **File > Open…** or the toolbar folder button. Everything ffmpeg can read
  works (WAV, MP3, FLAC, OGG, M4A…). The waveform, duration and channel
  count appear; the status line shows what loaded.
- **File > Close file** stops playback and forgets everything belonging to
  the file (waveform, selection, loops, spectrum, view zoom) so you can
  start fresh with a different file. Notes you typed are kept.
- **Sound > Record new audio…** records your default microphone into a WAV;
  press it again to finish and load the recording.
- `--open file.wav` on the command line loads a file at startup.

## Playing

- **Play** button or `Space`: plays from the cursor, or from the start of a
  selected region.
- **Stop** or `Space` again: stops and parks the cursor where it stopped
  (a finished track parks the cursor at the end and is fully released).
- The blue/orange cursor follows playback in real time.
- **Click anywhere on the wave while it plays**: the sound jumps there and
  keeps playing from that spot.
- With a section selected, playback **repeats that section** automatically
  until you stop (transcription-style practice).

## Wave navigation and zoom

The strip above the wave holds:

| Control | Action |
|---------|--------|
| ⏮ / ⏭   | jump to the start / end |
| ⏪ / ⏩  | jump half a page back / forward |
| ⬅ / ➡   | scroll the zoomed view without moving the cursor |
| − / +   | zoom out / in around the view centre |
| fit     | show the whole track again |
| follow  | when on, the zoomed view scrolls to keep the playing cursor in sight |

Zoom with the **mouse wheel over the wave** (zooms around the pointer; on
most systems also `Ctrl`+wheel). While zoomed in only the visible window of
the track is drawn, the readout above the wave shows the visible span, and
dragging the cursor past the edge scrolls the view with playback.

## Selecting and looping

- **Drag** horizontally on the waveform to highlight a region. The readout
  above the wave shows the times.
- **Click outside** the highlight anywhere on the wave to clear it
  (clicking inside just moves the cursor).
- **Loop > Add loop from selection**, the toolbar loop button, `L`, or
  **+ Loop** in the bottom pane all save the current selection as a loop
  (A, B, C…). Each loop entry has:
  - an on/off toggle,
  - times,
  - **Go** — jump there, play, and keep repeating,
  - a small round-timer bar,
  - **×** to remove.
- Edit > Select all / Clear selection work as keyboard-free alternatives.

## Spectrum analyzer

The dark strip above the piano shows the frequency content at the play
cursor: click the toolbar's 4-bar icon (or Spectrum > Analyse at play
position) to take a reading there. Bars are log-spaced frequency bands with
musical tick marks; the tallest band is loudest. Details, how to read it and
what the shapes mean: [spectrum.md](spectrum.md).

## Notes pane

The **Text** tab holds titled text items (`== title ==` sections when saved,
so the file stays hand-editable). Save with the button or
File > Save text As…. The window title shows `*` when unsaved.

## Keyboard shortcuts

| Key   | Action                          |
|-------|---------------------------------|
| Space | Play / stop (toggle)            |
| S     | Stop                            |
| L     | Add loop from selection         |
| F11   | Toggle the FX window            |

## Command-line options

| Option                | Meaning                                          |
|-----------------------|--------------------------------------------------|
| `--open <file>`       | Load this file at startup                        |
| `--screenshot <file>` | Draw ~60 frames, save a PNG of the window, exit. Never steals focus. Used for automated checks. |
