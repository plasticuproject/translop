// Bottom strips: spectrum analysis display, piano keyboard, loops, notes.

use std::time::Instant;

use super::state::{TranscribeApp, C_SPECTRUM_BAR, C_SPECTRUM_LINE};
use eframe::egui;
use egui::{Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, Vec2};

impl TranscribeApp {
    pub fn spectrum_panel(&mut self, ui: &mut egui::Ui) {
        let avail = ui.available_size();
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(avail.x, (avail.y - 6.0).max(40.0)), Sense::hover());
        let p = ui.painter();
        if let Some(spec) = &self.spectrum {
            let n = spec.len();
            if n > 0 && rect.width() > 8.0 {
                let bw = rect.width() / n as f32;
                let base = rect.bottom() - 10.0;
                let maxv = spec.iter().cloned().fold(1e-6_f32, f32::max);
                for (i, &v) in spec.iter().enumerate() {
                    let h = (v / maxv).clamp(0.0, 1.0) * (rect.height() - 16.0);
                    let x = rect.left() + i as f32 * bw;
                    p.rect_filled(
                        Rect::from_min_max(Pos2::new(x + 1.0, base - h), Pos2::new(x + bw - 1.0, base)),
                        0.0,
                        C_SPECTRUM_BAR,
                    );
                }
                for hz in [50.0f32, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0] {
                    if let Some(t) = crate::dsp::log_axis_t(hz) {
                        let x = rect.left() + t * rect.width();
                        p.line_segment(
                            [Pos2::new(x, rect.bottom() - 10.0), Pos2::new(x, rect.bottom())],
                            Stroke::new(1.0_f32, C_SPECTRUM_LINE.gamma_multiply(0.5)),
                        );
                        p.text(
                            Pos2::new(x + 2.0, rect.bottom() - 9.0),
                            egui::Align2::LEFT_TOP,
                            if hz >= 1000.0 {
                                format!("{}k", hz / 1000.0)
                            } else {
                                format!("{hz}")
                            },
                            FontId::monospace(9.0),
                            C_SPECTRUM_LINE,
                        );
                    }
                }
            }
        } else {
            p.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "Spectrum strip — Spectrum > Analyse at play position",
                FontId::proportional(11.0),
                Color32::from_rgb(0x9A, 0x9A, 0x9A),
            );
        }
    }

    pub fn keyboard_panel(&mut self, ui: &mut egui::Ui) {
        let avail = ui.available_size();
        let (rect, _) = ui.allocate_exact_size(avail, Sense::hover());
        let p = ui.painter();
        let octaves = 5usize;
        let total_white = octaves * 7;
        let wk = rect.width() / total_white as f32;
        let sounding: Option<i32> = self.tuner.and_then(|(f, conf)| {
            if conf > 0.15 && f > 0.0 {
                Some((69.0 + 12.0 * (f / 440.0).log2()).round() as i32)
            } else {
                None
            }
        });
        for i in 0..total_white {
            let x = rect.left() + i as f32 * wk;
            let name_idx = i % 7;
            let oct = i / 7;
            let semis = [0i32, 2, 4, 5, 7, 9, 11][name_idx];
            let midi = oct as i32 * 12 + semis + 12;
            let on = sounding == Some(midi);
            p.rect_filled(
                Rect::from_min_max(Pos2::new(x, rect.top()), Pos2::new(x + wk - 1.0, rect.bottom())),
                0.0,
                if on { C_SPECTRUM_BAR } else { Color32::WHITE },
            );
            p.rect_stroke(
                Rect::from_min_max(Pos2::new(x, rect.top()), Pos2::new(x + wk - 1.0, rect.bottom())),
                0.0,
                Stroke::new(0.6_f32, Color32::from_rgb(0xCC, 0xCC, 0xCC)),
                egui::StrokeKind::Outside,
            );
            if name_idx == 0 {
                p.text(
                    Pos2::new(x + wk * 0.5, rect.bottom() - 7.0),
                    egui::Align2::CENTER_CENTER,
                    format!("C{}", oct + 1),
                    FontId::monospace(8.0),
                    Color32::GRAY,
                );
            }
        }
        let black_after = [true, true, false, true, true, true, false];
        for i in 0..total_white {
            let name_idx = i % 7;
            if !black_after[name_idx] {
                continue;
            }
            let x = rect.left() + i as f32 * wk;
            let bw = wk * 0.62;
            let xk = x + wk - bw * 0.5;
            let bh = rect.height() * 0.6;
            p.rect_filled(
                Rect::from_min_max(Pos2::new(xk, rect.top()), Pos2::new(xk + bw, rect.top() + bh)),
                1.0,
                Color32::from_rgb(0x22, 0x22, 0x22),
            );
        }
    }

    pub fn bottom_band(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.add_space(4.0);
            ui.selectable_value(&mut self.bottom_pane, 0, "Loops");
            ui.selectable_value(&mut self.bottom_pane, 1, "Text");
            ui.separator();
        });
        match self.bottom_pane {
            0 => self.loops_body(ui),
            _ => self.notes_body(ui),
        }
        ui.add_space(4.0);
    }

    fn loops_body(&mut self, ui: &mut egui::Ui) {
        let mut go_index: Option<usize> = None;
        let mut del_index: Option<usize> = None;
        egui::ScrollArea::horizontal()
            .id_salt("loops_scroll")
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if ui.small_button("+ Loop from selection").clicked() {
                        self.loop_here();
                    }
                    if self.loops.is_empty() {
                        ui.label(
                            RichText::new("no loops yet — drag a region on the wave, then + Loop")
                                .weak(),
                        );
                    }
                    for (i, lp) in self.loops.iter_mut().enumerate() {
                        ui.group(|ui| {
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.toggle_value(&mut lp.on, &lp.name)
                                        .on_hover_text("Loop on/off");
                                    ui.label(
                                        RichText::new(format!("{:.2}–{:.2}s", lp.start, lp.end))
                                            .small(),
                                    );
                                    if ui.small_button("Go").clicked() {
                                        go_index = Some(i);
                                    }
                                    if ui.small_button("×").clicked() {
                                        del_index = Some(i);
                                    }
                                });
                                let (trect, _) =
                                    ui.allocate_exact_size(Vec2::new(110.0, 12.0), Sense::hover());
                                ui.painter()
                                    .rect_filled(trect, 3.0, Color32::from_rgb(0x33, 0x33, 0x33));
                                if self.active_loop == i && lp.on {
                                    if let Some((t0, d)) = self.loop_round_start {
                                        if d > 0.01 {
                                            let f =
                                                (t0.elapsed().as_secs_f64() / d).clamp(0.0, 1.0);
                                            ui.painter().rect_filled(
                                                Rect::from_min_max(
                                                    Pos2::new(trect.left() + 2.0, trect.top() + 2.0),
                                                    Pos2::new(
                                                        trect.left()
                                                            + 2.0
                                                            + (trect.width() - 4.0) * f as f32,
                                                        trect.bottom() - 2.0,
                                                    ),
                                                ),
                                                2.0,
                                                C_SPECTRUM_BAR,
                                            );
                                        }
                                    }
                                }
                            });
                        });
                    }
                });
            });
        if let Some(i) = del_index {
            self.loops.remove(i);
            if self.active_loop == i {
                self.active_loop = usize::MAX;
            }
            self.say("Loop removed");
        }
        if let Some(i) = go_index {
            if let Some(lp) = self.loops.get(i) {
                let (a, b) = (lp.start, lp.end);
                self.active_loop = i;
                self.sel_start = a;
                self.sel_end = b;
                if self.loops[i].on {
                    self.loop_round_start = Some((Instant::now(), (b - a).max(0.05)));
                }
                self.play(a, "loop Go");
            }
        }
    }

    fn notes_body(&mut self, ui: &mut egui::Ui) {
        let mut dirty = false;
        egui::ScrollArea::vertical()
            .id_salt("notes_scroll")
            .max_height(120.0)
            .show(ui, |ui| {
                for (title, body) in self.notes.iter_mut() {
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(title).desired_width(110.0));
                        let r = ui.add(
                            egui::TextEdit::multiline(body)
                                .desired_rows(2)
                                .desired_width(ui.available_width() - 130.0),
                        );
                        if r.changed() {
                            dirty = true;
                        }
                    });
                }
            });
        ui.horizontal(|ui| {
            if ui.small_button("+ item").clicked() {
                self.notes.push(("Text".into(), String::new()));
                dirty = true;
            }
            if ui.small_button("Save text").clicked() {
                self.notes_save();
            }
            if self.notes_dirty {
                ui.label(RichText::new("(unsaved)").weak().small());
            }
        });
        if dirty {
            self.notes_dirty = true;
        }
    }
}
