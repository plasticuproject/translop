// Central wave panel: waveform rendering in a zoomable view window, selection
// drag, click-to-place-cursor (starting playback from there if playing),
// click-outside-selection clears it, and mouse-wheel zoom around the pointer.

use super::state::{TranscribeApp, C_LOOP_ON, C_WAVE_IN, C_WAVE_OUT};
use eframe::egui;
use egui::{Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, Vec2};

impl TranscribeApp {
    pub fn central(&mut self, ui: &mut egui::Ui) {
        self.nav_bar(ui);
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            ui.label(
                RichText::new(Self::fmt_clock(self.pos))
                    .strong()
                    .monospace(),
            );
            ui.separator();
            ui.label(
                RichText::new(format!(
                    "speed {:.0}%  pitch {:+.1} st",
                    self.settings.speed * 100.0,
                    self.settings.pitch_semitones
                ))
                .small(),
            );
            ui.separator();
            ui.label(
                RichText::new(if self.sel_valid() {
                    format!(
                        "sel {:.2}s – {:.2}s",
                        self.sel_start.min(self.sel_end),
                        self.sel_start.max(self.sel_end)
                    )
                } else {
                    "drag on the wave to select a region".to_string()
                })
                .small(),
            );
            if self.view_span > 0.0 && self.track_dur() > 0.0 {
                ui.separator();
                let zoom = self.track_dur() / self.view_span.max(0.02);
                ui.label(
                    RichText::new(format!(
                        "view {:.1}s–{:.1}s (×{:.1})",
                        self.view_start,
                        self.view_start + self.view_span,
                        zoom
                    ))
                    .small()
                    .color(super::state::C_MUTED),
                );
            }
        });
        self.wave_body(ui);
    }

    fn wave_body(&mut self, ui: &mut egui::Ui) {
        let avail = ui.available_size();
        let want = Vec2::new(avail.x, (avail.y - 2.0).max(80.0));
        let (total, _) = ui.allocate_exact_size(want, Sense::hover());
        let wave = Rect::from_min_size(
            total.left_top() + egui::vec2(6.0, 2.0),
            Vec2::new(total.width() - 12.0, total.height() - 4.0),
        );
        let dur = self.track_dur();

        // ---- view window (zoom/scroll) ---------------------------------
        let (v0, v1): (f64, f64) = if self.view_span > 0.0 && dur > 0.0 {
            let span = self.view_span.clamp(0.02, dur.max(0.02));
            let start = self.view_start.clamp(0.0, (dur - span).max(0.0));
            (start, start + span)
        } else {
            (0.0, dur.max(0.0001))
        };
        let span = v1 - v0;
        let t_at = |x: f32| -> f64 {
            let f = ((x - wave.left()) / wave.width().max(1.0)).clamp(0.0, 1.0);
            v0 + f as f64 * span
        };

        // ---- paint ------------------------------------------------------
        let p = ui.painter();

        // selection fill, clipped to the view
        let (sa, sb) = self.selection();
        if sb > sa && dur > 0.0 {
            let x0 = wave.left() + ((sa - v0) / span).clamp(0.0, 1.0) as f32 * wave.width();
            let x1 = wave.left() + ((sb - v0) / span).clamp(0.0, 1.0) as f32 * wave.width();
            p.rect_filled(
                Rect::from_min_max(Pos2::new(x0, wave.top()), Pos2::new(x1, wave.bottom())),
                0.0,
                super::state::c_sel(),
            );
        }

        // loop brackets, clipped to the view
        for (i, lp) in self.loops.iter().enumerate() {
            if dur <= 0.0 {
                break;
            }
            let c0 = ((lp.start - v0) / span).clamp(0.0, 1.0);
            let c1 = ((lp.end - v0) / span).clamp(0.0, 1.0);
            if c1 <= 0.0 || c0 >= 1.0 {
                continue;
            }
            let on = self.active_loop == i && lp.on;
            let col = if on { C_LOOP_ON } else { Color32::GRAY };
            let x0 = wave.left() + c0 as f32 * wave.width();
            let x1 = wave.left() + c1 as f32 * wave.width();
            p.rect_filled(
                Rect::from_min_max(Pos2::new(x0, wave.top()), Pos2::new(x1, wave.top() + 4.0)),
                0.0,
                col,
            );
            p.rect_filled(
                Rect::from_min_max(Pos2::new(x0, wave.bottom() - 4.0), Pos2::new(x1, wave.bottom())),
                0.0,
                col,
            );
            for xb in [x0, x1] {
                p.line_segment(
                    [Pos2::new(xb, wave.top() + 4.0), Pos2::new(xb, wave.bottom() - 4.0)],
                    Stroke::new(1.2_f32, col),
                );
            }
        }

        // waveform, only for the columns inside the view window
        if let Some(track) = self.track() {
            let n = track.peaks.len();
            let amp_max = track
                .peaks
                .iter()
                .fold(0.0f32, |m, x| m.max(x[0].abs()).max(x[1].abs()));
            if n > 0 && wave.width() > 8.0 && dur > 0.0 {
                let full = n as f64 / dur; // peaks per second
                let i0 = ((v0 * full) as usize).min(n);
                let i1 = ((((v1 * full) as usize) + 1).min(n)).max(i0 + 1).min(n);
                let sub = i1 - i0;
                if sub > 0 {
                    // thin out when zoomed out so we draw <= one bar per pixel
                    let step = ((sub as f32 / wave.width()).ceil() as usize).max(1);
                    let midy = wave.center().y;
                    let h = wave.height() * 0.47;
                    for k in (0..sub).step_by(step) {
                        let i = i0 + k;
                        let t0 = i as f64 / full;
                        let t1 = (i + 1) as f64 / full;
                        let inside = t1 > sa && t0 < sb;
                        let [l, r] = track.peaks[i];
                        // scale relative to the track's own peak so quiet
                        // recordings still render a clearly visible wave
                        let amp = (l.max(r) / amp_max.max(0.02)).min(1.0) * h;
                        if amp >= 0.4 {
                            let x = wave.left() + ((t0 - v0) / span) as f32 * wave.width();
                            // filled bar, centred on the column; never wider
                            // than its own spacing so zoomed-out views keep
                            // visible gaps between columns
                            let w = (wave.width() / (sub / step) as f32 * 0.85)
                                .clamp(1.0, 5.0);
                            p.rect_filled(
                                Rect::from_min_max(
                                    Pos2::new(x - w * 0.5, midy - amp),
                                    Pos2::new(x + w * 0.5, midy + amp),
                                ),
                                0.0,
                                if inside { C_WAVE_IN } else { C_WAVE_OUT },
                            );
                        }
                    }
                }
            }
        } else {
            p.text(
                wave.center(),
                egui::Align2::CENTER_CENTER,
                "Open a sound file, or record from the microphone",
                FontId::proportional(16.0),
                Color32::from_rgb(0x9A, 0x77, 0x30),
            );
        }

        // cursor: vertical line + time label when inside the view
        if dur > 0.0 && self.pos >= v0 && self.pos <= v1 {
            let x = wave.left() + ((self.pos - v0) / span) as f32 * wave.width();
            p.line_segment(
                [Pos2::new(x, wave.top()), Pos2::new(x, wave.bottom())],
                Stroke::new(1.6_f32, C_LOOP_ON),
            );
            p.text(
                Pos2::new(x + 3.0, wave.top() + 2.0),
                egui::Align2::LEFT_TOP,
                Self::fmt_clock(self.pos),
                FontId::monospace(11.0),
                Color32::from_rgb(0xB9, 0xBB, 0xC0),
            );
        }

        // ---- interaction -----------------------------------------------
        let resp = ui.interact(total, egui::Id::new("wave_area"), Sense::click_and_drag());
        if resp.drag_started() {
            let t = t_at(resp.interact_pointer_pos().unwrap_or_default().x);
            self.dragging = true;
            self.sel_start = t;
            self.sel_end = t;
        }
        if resp.dragged() && self.dragging {
            let t = t_at(resp.interact_pointer_pos().unwrap_or_default().x);
            self.sel_end = t;
        }
        if resp.drag_stopped() {
            self.dragging = false;
            if self.sel_valid() {
                self.say(format!(
                    "Selected {:.2}s – {:.2}s",
                    self.sel_start.min(self.sel_end),
                    self.sel_start.max(self.sel_end)
                ));
            }
        }
        if resp.clicked() {
            if let Some(px) = resp.interact_pointer_pos() {
                let t = t_at(px.x);
                self.pos = t;
                // when playing, jump the sound to where the person clicked
                // (from the selection start if the click landed inside it)
                if self.player.is_some() {
                    let at = if self.sel_valid() && t >= sa && t <= sb { sa } else { t };
                    self.play(at, "wave click");
                }
                // clicking outside the current highlight clears it
                if self.sel_valid() && (t < sa || t > sb) {
                    self.sel_start = 0.0;
                    self.sel_end = 0.0;
                    self.active_loop = usize::MAX;
                    self.say("Selection cleared");
                }
            }
        }

        // ---- wheel: scroll the view; Ctrl+wheel / pinch zooms -----------
        // egui's zoom_delta is 1.0 when idle: only the DEVIATION zooms.
        // Gate everything on actually hovering the wave.
        let (zoom_delta, sd) = ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta));
        if resp.hovered() {
            if (zoom_delta - 1.0).abs() > 0.001 {
                let anchor = resp
                    .interact_pointer_pos()
                    .map(|pp| t_at(pp.x))
                    .unwrap_or((v0 + v1) / 2.0);
                self.wheel_zoom((zoom_delta - 1.0) * 8.0, anchor, dur);
            } else if self.view_span > 0.0 && (sd.x != 0.0 || sd.y != 0.0) {
                // plain wheel / trackpad: scroll the view with the pointer
                let per_px = self.view_span / wave.width().max(1.0) as f64;
                self.scroll_view(-(sd.x as f64) * per_px);
                self.scroll_view(-(sd.y as f64) * per_px);
            }
        }
    }

    /// Zoom the view window around an anchor time (mouse wheel / +/- buttons).
    pub fn wheel_zoom(&mut self, scroll: f32, anchor: f64, dur: f64) {
        if dur <= 0.0 {
            return;
        }
        let cur = if self.view_span > 0.0 { self.view_span } else { dur };
        let steps = scroll.clamp(-6.0, 6.0);
        let factor = (1.0_f32 - 0.15 * steps).clamp(0.1, 4.0) as f64;
        let new_span = (cur * factor).clamp(0.05, dur);
        let frac = if cur > 0.0 && self.view_span > 0.0 {
            ((anchor - self.view_start) / cur).clamp(0.0, 1.0)
        } else {
            (anchor / dur).clamp(0.0, 1.0)
        };
        let keep = anchor - frac * new_span;
        if new_span >= dur - 0.001 {
            // fully zoomed out: reset to fit
            self.view_span = 0.0;
            self.view_start = 0.0;
        } else {
            self.view_span = new_span;
            self.view_start = keep.clamp(0.0, (dur - new_span).max(0.0));
        }
    }

    /// Scroll the view window by a time offset (or make cursor visible).
    pub fn scroll_view(&mut self, delta: f64) {
        if self.view_span <= 0.0 {
            return;
        }
        let dur = self.track_dur();
        self.view_start = (self.view_start + delta).clamp(0.0, (dur - self.view_span).max(0.0));
    }

    /// The strip of navigation controls above the wave: jump to start/end,
    /// scroll left/right, zoom out/in, fit, and a follow-cursor toggle.
    fn nav_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            if ui.small_button("⏮").clicked() {
                self.jump_to(0.0);
            }
            if ui.small_button("⏪").clicked() {
                self.jump_by(-(self.view_span.max(self.track_dur() * 0.1)) * 0.5);
            }
            if ui.small_button("⏩").clicked() {
                self.jump_by(self.view_span.max(self.track_dur() * 0.1) * 0.5);
            }
            if ui.small_button("⏭").clicked() {
                self.jump_to(self.track_dur());
            }
            ui.separator();
            if ui.small_button("⬅ scroll").clicked() {
                self.scroll_view(-self.view_span.max(self.track_dur() * 0.1) * 0.5);
            }
            if ui.small_button("scroll ➡").clicked() {
                self.scroll_view(self.view_span.max(self.track_dur() * 0.1) * 0.5);
            }
            ui.separator();
            if ui.small_button("−").clicked() {
                self.wheel_zoom(2.0, self.view_center(), self.track_dur());
            }
            if ui.small_button("+").clicked() {
                self.wheel_zoom(-2.0, self.view_center(), self.track_dur());
            }
            if ui.small_button("fit").clicked() {
                self.view_span = 0.0;
                self.view_start = 0.0;
            }
            ui.separator();
            if ui
                .selectable_label(self.follow_cursor, "follow")
                .clicked()
            {
                self.follow_cursor = !self.follow_cursor;
                self.say(if self.follow_cursor {
                    "View follows the cursor while playing"
                } else {
                    "View stays put while playing"
                });
            }
        });
    }

    fn view_center(&self) -> f64 {
        if self.view_span > 0.0 {
            self.view_start + self.view_span / 2.0
        } else {
            self.pos
        }
    }

    /// Move the cursor (and restart playback from there if playing).
    pub fn jump_to(&mut self, t: f64) {
        self.pos = t;
        if self.player.is_some() {
            let (a, _b) = self.selection();
            let at = if self.sel_valid() && t >= self.sel_start.min(self.sel_end)
                && t <= self.sel_start.max(self.sel_end)
            {
                a
            } else {
                t
            };
            self.play(at, "jump");
        }
    }

    /// Relative cursor move, clamped into the track.
    pub fn jump_by(&mut self, delta: f64) {
        let dur = self.track_dur();
        let t = (self.pos + delta).clamp(0.0, dur);
        self.jump_to(t);
    }
}
