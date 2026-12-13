// The central waveform pane: selection, wave, loop markers, play cursor.

use super::state::{TranscribeApp, C_LOOP_ON, C_WAVE_IN, C_WAVE_OUT};
use eframe::egui;
use egui::{Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, Vec2};

impl TranscribeApp {
    pub fn central(&mut self, ui: &mut egui::Ui) {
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
        });
        ui.add_space(2.0);

        let avail = ui.available_size();
        let want = Vec2::new(avail.x, (avail.y - 2.0).max(80.0));
        let (total, _) = ui.allocate_exact_size(want, Sense::hover());
        let wave = Rect::from_min_size(
            total.left_top() + egui::vec2(6.0, 2.0),
            Vec2::new(total.width() - 12.0, total.height() - 4.0),
        );
        let dur = self.track_dur();
        let p = ui.painter();

        let (sa, sb) = self.selection();
        if sb > sa && dur > 0.0 {
            let x0 = wave.left() + (sa / dur) as f32 * wave.width();
            let x1 = wave.left() + (sb / dur) as f32 * wave.width();
            p.rect_filled(
                Rect::from_min_max(Pos2::new(x0, wave.top()), Pos2::new(x1, wave.bottom())),
                0.0,
                super::state::c_sel(),
            );
        }

        if let Some(track) = self.track() {
            let n = track.peaks.len();
            if n > 0 && wave.width() > 8.0 {
                let colw = wave.width() / n as f32;
                for col in 0..n {
                    let x = wave.left() + col as f32 * colw;
                    let t0 = col as f64 / n as f64 * dur;
                    let t1 = (col + 1) as f64 / n as f64 * dur;
                    let inside = t1 > sa && t0 < sb;
                    let [l, r] = track.peaks[col];
                    let amp = (0.5 * (l.max(r))).min(1.0) * wave.height() * 0.47;
                    let midy = wave.center().y;
                    if amp >= 0.5 {
                        p.line_segment(
                            [Pos2::new(x, midy - amp), Pos2::new(x, midy + amp)],
                            Stroke::new(colw.max(1.2), if inside { C_WAVE_IN } else { C_WAVE_OUT }),
                        );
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

        for (i, lp) in self.loops.iter().enumerate() {
            if dur <= 0.0 {
                break;
            }
            let x0 = wave.left() + (lp.start / dur) as f32 * wave.width();
            let x1 = wave.left() + (lp.end / dur) as f32 * wave.width();
            let on = self.active_loop == i && lp.on;
            let col = if on { C_LOOP_ON } else { Color32::GRAY };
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

        if dur > 0.0 && self.pos > 0.0 {
            let x = wave.left() + (self.pos / dur).min(1.0) as f32 * wave.width();
            p.line_segment(
                [Pos2::new(x, wave.top()), Pos2::new(x, wave.bottom())],
                Stroke::new(1.6_f32, C_LOOP_ON),
            );
            p.text(
                Pos2::new(x + 3.0, wave.top() + 2.0),
                egui::Align2::LEFT_TOP,
                Self::fmt_clock(self.pos),
                FontId::monospace(11.0),
                Color32::from_rgb(0x1C, 0x2C, 0x50),
            );
        }

        let resp = ui.interact(total, egui::Id::new("wave_area"), Sense::click_and_drag());
        if resp.drag_started() {
            let t = self.time_at(resp.interact_pointer_pos().unwrap_or_default(), wave);
            self.dragging = true;
            self.sel_start = t;
            self.sel_end = t;
        }
        if resp.dragged() && self.dragging {
            let t = self.time_at(resp.interact_pointer_pos().unwrap_or_default(), wave);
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
                self.pos = self.time_at(px, wave);
                // clicking outside the current highlight clears it
                if self.sel_valid() {
                    let t = self.pos;
                    let a = self.sel_start.min(self.sel_end);
                    let b = self.sel_start.max(self.sel_end);
                    if t < a || t > b {
                        self.sel_start = 0.0;
                        self.sel_end = 0.0;
                        self.active_loop = usize::MAX;
                        self.say("Selection cleared");
                    }
                }
            }
        }
    }

    fn time_at(&self, px: Pos2, r: Rect) -> f64 {
        let f = ((px.x - r.left()) / r.width().max(1.0)).clamp(0.0, 1.0);
        f as f64 * self.track_dur()
    }
}
