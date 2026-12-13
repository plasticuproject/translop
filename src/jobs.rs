// Background-job polling and keyboard shortcuts.

use std::time::{Duration, Instant};

use super::state::{LoadState, TranscribeApp};

impl TranscribeApp {
    pub fn poll_jobs(&mut self, ctx: &eframe::egui::Context) {
        if let Some(rx) = &self.rb_rx {
            if let Ok(ok) = rx.try_recv() {
                self.rubberband_ok = ok;
                if !ok {
                    self.say(
                        "Pitch shift unavailable (rubberband filter not in ffmpeg); speed change still works",
                    );
                }
                self.rb_rx = None;
            }
        }

        // decode completion
        if matches!(self.state, LoadState::Loading { .. }) {
            let state = std::mem::replace(&mut self.state, LoadState::Empty);
            if let LoadState::Loading { rx } = state {
                match rx.try_recv() {
                    Ok(Ok(track)) => {
                        let dur = track.info.duration;
                        self.sel_start = 0.0;
                        self.sel_end = 0.0;
                        self.loops.clear();
                        self.active_loop = usize::MAX;
                        self.spectrum = None;
                        self.spec_request = None;
                        self.player = None;
                        self.pos = 0.0;
                        self.tuner = None;
                        self.say(format!(
                            "Loaded {} ({:.1}s, {})",
                            track.info.name,
                            dur,
                            if track.info.channels == 2 { "stereo" } else { "mono" }
                        ));
                        self.state = LoadState::Ready {
                            track: Box::new(track),
                        };
                    }
                    Ok(Err(msg)) => {
                        self.say(format!("Open failed: {msg}"));
                        self.state = LoadState::Failed { msg };
                    }
                    Err(_) => {
                        self.state = LoadState::Loading { rx };
                    }
                }
            }
        }

        // spectrum completion
        if let Some(rx) = &self.spec_rx {
            if let Ok(res) = rx.try_recv() {
                self.spec_rx = None;
                match res {
                    Ok(spec) => {
                        self.say("Spectrum updated for the play position");
                        self.spectrum = Some(spec);
                    }
                    Err(e) => self.say(format!("Spectrum analysis failed: {e}")),
                }
            }
        }
        if self.player.is_none() && self.spec_rx.is_none() && self.spectrum.is_none() {
            if let Some((path, at)) = self.spec_request.take() {
                self.spec_rx = Some(crate::audio::spawn_spectrum(path, at));
            }
        }

        // throttled pitch detection (twice a second), for the tuner and keys
        if self.tuner_at.elapsed() >= Duration::from_millis(500) {
            self.tuner_at = Instant::now();
            if let Some(track) = self.track() {
                if track.info.duration > 0.0 {
                    self.tuner = crate::dsp::dominant_frequency(
                        &track.samples,
                        track.info.sample_rate,
                        track.info.channels as usize,
                        self.pos,
                    );
                }
            }
        }

        // loop round timing display
        if let Some((t0, dur)) = self.loop_round_start {
            if t0.elapsed().as_secs_f64() >= dur {
                self.loop_round_start = Some((Instant::now(), dur));
            }
        }

        // repeat the selection (or the active loop) when playback passes its end
        if self.player.is_some() && self.sel_valid() {
            let ended = self.player.as_ref().map(|j| j.position()).unwrap_or(0.0);
            if ended >= self.sel_end {
                if let Some(i) = self.active_loop_idx() {
                    let (a, b) = (self.loops[i].start, self.loops[i].end);
                    self.loop_round_start = Some((Instant::now(), (b - a).max(0.05)));
                    self.play(a, "loop repeat");
                } else {
                    let a = self.sel_start.min(self.sel_end);
                    self.play(a, "selection repeat");
                }
                return;
            }
        }

        // reap a player that finished on its own, so stopped/finished jobs
        // never linger and the cursor parks at the right time
        let mut playing = false;
        let mut finished = None;
        let mut job_done = false;
        let track_dur = self.track_dur();
        if let Some(job) = self.player.as_mut() {
            if job.exited() {
                let t = job.position().min(track_dur);
                finished = if job.ended_naturally() { None } else { Some(t) };
                job_done = true;
            } else {
                playing = true;
            }
        }
        if job_done {
            self.player = None;
            self.pos = finished.unwrap_or(track_dur);
        }
        if !playing && self.loop_round_start.is_some() {
            self.loop_round_start = None;
        }

        // the wave cursor follows playback; the 50 ms repaint keeps it moving
        if let Some(job) = &self.player {
            self.pos = job.position();
            // keep the zoomed view on the cursor while playing
            if self.follow_cursor && self.view_span > 0.0 && playing {
                let dur = self.track_dur();
                if self.pos < self.view_start + 0.08 * self.view_span
                    || self.pos > self.view_start + 0.95 * self.view_span
                {
                    self.view_start = (self.pos - 0.3 * self.view_span)
                        .clamp(0.0, (dur - self.view_span).max(0.0));
                }
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }

        // keep the window title in sync
        let title = self.window_title();
        if title != self.shown_title {
            self.shown_title = title.clone();
            ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Title(title));
        }
    }

    pub fn active_loop_idx(&self) -> Option<usize> {
        if self.active_loop < self.loops.len() && self.loops[self.active_loop].on {
            Some(self.active_loop)
        } else {
            None
        }
    }

    pub fn handle_shortcuts(&mut self, ctx: &eframe::egui::Context) {
        if ctx.wants_keyboard_input() {
            return;
        }
        ctx.input(|i| {
            if i.key_pressed(eframe::egui::Key::F11) {
                self.fx_open = !self.fx_open;
            }
            if i.key_pressed(eframe::egui::Key::Space) {
                self.toggle_play();
            }
            if i.key_pressed(eframe::egui::Key::S) && !i.modifiers.any() {
                self.stop();
            }
            if i.key_pressed(eframe::egui::Key::L) && !i.modifiers.any() {
                self.loop_here();
            }
        });
    }
}
