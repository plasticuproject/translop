// Actions: opening files, playback control, loops, notes, recording.
use super::state::{Loop, LoadState, TranscribeApp, LOOP_MIN, LOOP_NAMES};

impl TranscribeApp {
    pub fn track(&self) -> Option<&crate::audio::DecodedTrack> {
        match &self.state {
            LoadState::Ready { track } => Some(track),
            _ => None,
        }
    }

    pub fn track_dur(&self) -> f64 {
        self.track().map(|t| t.info.duration).unwrap_or(0.0)
    }

    pub fn sel_valid(&self) -> bool {
        self.sel_end - self.sel_start > 0.01
    }

    pub fn selection(&self) -> (f64, f64) {
        if self.sel_valid() {
            (
                self.sel_start.min(self.sel_end),
                self.sel_start.max(self.sel_end),
            )
        } else {
            (0.0, self.track_dur())
        }
    }

    pub fn window_title(&self) -> String {
        let name = self
            .track()
            .map(|t| t.info.name.clone())
            .unwrap_or_default();
        if name.is_empty() {
            "Translop".into()
        } else {
            format!(
                "Translop - {}{}",
                name,
                if self.notes_dirty { " *" } else { "" }
            )
        }
    }

    pub fn say(&mut self, s: impl Into<String>) {
        self.status = s.into();
    }

    pub fn load_path(&mut self, path: String) {
        self.player = None;
        self.rec = None;
        self.rec_path = None;
        self.state = LoadState::Loading {
            rx: crate::audio::spawn_decode(path.clone()),
        };
        self.say(format!("Opening {path} ..."));
    }

    pub fn open_file(&mut self) {
        if let Some(path) = crate::audio::spawn_open_dialog() {
            self.load_path(path);
        }
    }

    /// Close the loaded file: stop playback, forget the track, selection,
    /// loops and spectrum, and reset the view so a new file can be opened.
    /// Notes are kept (they are the person's work, not the file's).
    pub fn close_file(&mut self) {
        if self.track().is_none() {
            self.say("No file is open");
            return;
        }
        self.player = None; // dropping the job stops ffmpeg politely
        self.pos = 0.0;
        self.sel_start = 0.0;
        self.sel_end = 0.0;
        self.dragging = false;
        self.loops.clear();
        self.active_loop = usize::MAX;
        self.loop_round_start = None;
        self.spectrum = None;
        self.spec_rx = None;
        self.spec_request = None;
        self.tuner = None;
        self.view_start = 0.0;
        self.view_span = 0.0;
        self.state = LoadState::Empty; // frees samples and peaks
        self.say("File closed — use File > Open for another one");
    }

    pub fn sync_settings(&mut self, s: &mut crate::audio::PlaySettings) {
        s.ch_gain_db = self.mixer.gain;
        s.ch_mute = self.mixer.mute;
        s.ch_solo = self.mixer.solo;
        s.center_cut = self.mixer.center_cut;
        s.channels = 2;
    }

    pub fn play(&mut self, at: f64, why: &str) {
        let Some(track) = self.track() else { return };
        let dur = track.info.duration;
        let path = track.info.path.clone();
        let from = at.clamp(0.0, dur.max(0.0));
        let mut s = self.settings.clone();
        self.sync_settings(&mut s);
        let rb_ok = self.rubberband_ok;
        match crate::audio::PlayerJob::spawn(&path, from, &s, rb_ok) {
            Ok(job) => {
                self.pos = from;
                self.say(format!(
                    "Playing from {:.1}s ({}), speed {:.0}%{}",
                    from,
                    why,
                    s.speed * 100.0,
                    if self.rubberband_ok {
                        ""
                    } else {
                        " (pitch shift unavailable)"
                    }
                ));
                self.player = Some(job);
            }
            Err(e) => self.say(format!("Playback failed: {e}")),
        }
    }

    pub fn restart_playing(&mut self, why: &str) {
        if self.player.is_some() {
            let at = self.player.as_ref().unwrap().position();
            self.player = None;
            self.play(at, why);
        }
    }

    pub fn toggle_play(&mut self) {
        if self.player.is_some() {
            self.stop();
        } else {
            let (a, _b) = self.selection();
            let at = if self.sel_valid() { a } else { self.pos };
            self.play(at, "space");
        }
    }

    pub fn stop(&mut self) {
        // keep the cursor where the person stopped
        if let Some(job) = self.player.as_ref() {
            self.pos = job.position();
        }
        if self.player.take().is_some() {
            self.say("Stopped");
        }
        self.loop_round_start = None;
    }

    pub fn loop_here(&mut self) {
        if self.track().is_none() {
            self.say("Open a sound file first");
            return;
        }
        let (a, b) = if self.sel_valid() {
            (
                self.sel_start.min(self.sel_end),
                self.sel_start.max(self.sel_end),
            )
        } else {
            let a = self.pos;
            let b = (self.pos + 4.0).min(self.track_dur());
            if b - a < LOOP_MIN {
                self.say("Region too short for a loop (min 0.25 s)");
                return;
            }
            (a, b)
        };
        let name = LOOP_NAMES
            .get(self.loops.len())
            .copied()
            .unwrap_or("#")
            .to_string();
        self.loops.push(Loop {
            on: true,
            name,
            start: a,
            end: b,
        });
        let n = self.loops.len();
        self.active_loop = n - 1;
        self.say(format!("Loop {n} ({:.2}s - {:.2}s) added", a, b));
    }

    pub fn clear_loops(&mut self) {
        self.loops.clear();
        self.active_loop = usize::MAX;
        self.say("Loops cleared");
    }

    pub fn notes_write(&mut self, path: String) {
        let text = self
            .notes
            .iter()
            .map(|(t, b)| format!("== {t} ==\n{b}\n"))
            .collect::<Vec<_>>()
            .join("\n");
        match std::fs::write(&path, text) {
            Ok(_) => {
                self.notes_path = Some(path.clone());
                self.notes_dirty = false;
                self.say(format!("Text saved to {path}"));
            }
            Err(e) => self.say(format!("Could not save text: {e}")),
        }
    }

    pub fn notes_save(&mut self) {
        match self.notes_path.clone() {
            Some(p) => self.notes_write(p),
            None => {
                if let Some(p) = crate::audio::spawn_save_dialog() {
                    self.notes_write(p);
                }
            }
        }
    }

    pub fn record_toggle(&mut self) {
        if self.rec.is_some() {
            let mut job = self.rec.take().unwrap();
            let path = self.rec_path.take().unwrap_or_default();
            job.stop();
            self.say(format!("Recording finished, opening {path}"));
            self.load_path(path);
        } else {
            let path = std::env::temp_dir()
                .join(format!(
                    "translop-recording-{}.wav",
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_secs())
                        .unwrap_or(0)
                ))
                .to_string_lossy()
                .to_string();
            match crate::audio::RecordJob::start(path.clone()) {
                Ok(job) => {
                    self.rec_path = Some(path);
                    self.rec = Some(job);
                    self.say(
                        "Recording from the default microphone... press the record button again to finish",
                    );
                }
                Err(e) => self.say(format!("Recording failed: {e}")),
            }
        }
    }

    pub fn fmt_clock(t: f64) -> String {
        let m = (t / 60.0).floor();
        let rem = t - m * 60.0;
        let s = rem.floor();
        let tenth = ((rem - s) * 10.0).floor();
        format!("{m:02.0}:{s:02.0}.{tenth:01.0}")
    }

    pub fn request_spectrum_now(&mut self) {
        match self.track() {
            Some(t) => {
                let path = t.info.path.clone();
                let at = self.pos.max(0.5);
                self.spectrum = None;
                self.spec_rx = Some(crate::audio::spawn_spectrum(path, at));
                self.say(format!("Analysing spectrum at {at:.2}s ..."));
            }
            None => self.say("Open a sound file first"),
        }
    }
}
