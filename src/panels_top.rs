// The top chrome (dark bar with title and menus) and the icon toolbar.

use super::state::{TranscribeApp, C_LABEL};
use eframe::egui;
use egui::{Button, Color32, FontId, Layout, Pos2, Rect, RichText, Sense, Vec2};

impl TranscribeApp {
    pub fn top_chrome(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            let (rect, _) = ui.allocate_exact_size(Vec2::new(148.0, 46.0), Sense::hover());
            let p = ui.painter();
            p.rect_filled(rect, 4.0, Color32::from_rgb(0x16, 0x16, 0x16));
            p.text(
                rect.left_center() + egui::vec2(12.0, -7.0),
                egui::Align2::LEFT_CENTER,
                "Translop",
                FontId::proportional(19.0),
                super::state::C_ACCENT,
            );
            p.text(
                rect.left_center() + egui::vec2(12.0, 12.0),
                egui::Align2::LEFT_CENTER,
                "for musicians",
                FontId::proportional(10.0),
                Color32::from_rgb(0x9A, 0x9A, 0xB0),
            );

            ui.add_space(10.0);
            ui.menu_button("File", |ui| {
                if ui.button("Open...").clicked() {
                    ui.close_menu();
                    self.open_file();
                }
                if ui.button("Close file").clicked() {
                    ui.close_menu();
                    self.close_file();
                }
                ui.separator();
                if ui.button("Save text As...").clicked() {
                    ui.close_menu();
                    self.notes_save();
                }
                ui.separator();
                if ui.button("Quit").clicked() {
                    ui.close_menu();
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            ui.menu_button("Edit", |ui| {
                if ui.button("Select all").clicked() {
                    ui.close_menu();
                    self.sel_start = 0.0;
                    self.sel_end = self.track_dur();
                }
                if ui.button("Clear selection").clicked() {
                    ui.close_menu();
                    self.sel_start = 0.0;
                    self.sel_end = 0.0;
                }
            });
            ui.menu_button("Spectrum", |ui| {
                if ui.button("Analyse at play position").clicked() {
                    ui.close_menu();
                    self.request_spectrum_now();
                }
            });
            ui.menu_button("Loop", |ui| {
                if ui.button("Add loop from selection").clicked() {
                    ui.close_menu();
                    self.loop_here();
                }
                if ui.button("Clear all loops").clicked() {
                    ui.close_menu();
                    self.clear_loops();
                }
            });
            ui.menu_button("Text", |ui| {
                if ui.button("New text item").clicked() {
                    ui.close_menu();
                    self.notes.push(("Text".into(), String::new()));
                    self.notes_dirty = true;
                }
                if ui.button("Save text").clicked() {
                    ui.close_menu();
                    self.notes_save();
                }
            });
            ui.menu_button("Sound", |ui| {
                if ui.button("Record new audio...").clicked() {
                    ui.close_menu();
                    self.record_toggle();
                }
                if ui.button("Effects window (F11)").clicked() {
                    ui.close_menu();
                    self.fx_open = !self.fx_open;
                }
                if ui.button("Restart playback with new settings").clicked() {
                    ui.close_menu();
                    self.restart_playing("Sound menu");
                }
            });
            ui.menu_button("Help", |ui| {
                if ui.button("About").clicked() {
                    ui.close_menu();
                    self.say("Recreated music transcription assistant (Rust + egui)");
                }
            });

            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(10.0);
                if let Some(t) = self.track() {
                    ui.label(
                        RichText::new(format!("{:.0}s, {}ch", t.info.duration, t.info.channels))
                            .small(),
                    )
                    .on_hover_text("Loaded file");
                }
            });
        });
        let _ = C_LABEL;
    }

    pub fn toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            let ib = |ui: &mut egui::Ui, icon: &str, tip: &str| {
                ui.add(Button::new(RichText::new(icon).size(14.0)).frame(false))
                    .on_hover_text(tip)
            };
            if ib(ui, "⎘", "Open a sound file (File > Open)").clicked() {
                self.open_file();
            }
            let rec_on = self.rec.is_some();
            let rec_col = if rec_on {
                Color32::from_rgb(0xC0, 0x20, 0x20)
            } else {
                Color32::BLACK
            };
            let rec_btn = ui
                .add(Button::new(RichText::new("⏺").size(14.0).color(rec_col)).frame(false))
                .on_hover_text(if rec_on {
                    "Stop recording and load the result"
                } else {
                    "Record from the microphone"
                });
            if rec_btn.clicked() {
                self.record_toggle();
            }
            ui.separator();
            if ib(ui, "▶", "Play (Space)").clicked() {
                self.play(self.pos, "toolbar");
            }
            if ib(ui, "‖", "Stop (Space toggles)").clicked() {
                self.stop();
            }
            ui.separator();
            if self.sel_valid() {
                if ib(ui, "|◀", "Jump to selection start").clicked() {
                    self.pos = self.sel_start.min(self.sel_end);
                    self.say(format!("Cursor at {:.2}s", self.pos));
                }
                if ib(ui, "▶|", "Jump to selection end").clicked() {
                    self.pos = self.sel_start.max(self.sel_end);
                    self.say(format!("Cursor at {:.2}s", self.pos));
                }
            }
            if ib(ui, "↻", "Add a loop from the selection").clicked() {
                self.loop_here();
            }
            ui.separator();
            // spectrum-analyse button: a small 4-bar spectrum icon so it can
            // never be confused with the two-bar stop button next to it
            let (srect, sresp) =
                ui.allocate_exact_size(Vec2::new(30.0, 24.0), Sense::click());
            let sresp = sresp
                .on_hover_text("Analyse the spectrum at the play position")
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let visuals = ui.visuals();
            let bg = if sresp.hovered() || sresp.clicked() {
                visuals.widgets.hovered.bg_fill
            } else {
                visuals.widgets.inactive.bg_fill
            };
            let sp = ui.painter();
            sp.rect_filled(srect, 4.0, bg);
            for (k, bh) in [6.0f32, 10.0, 14.0, 8.0].iter().enumerate() {
                let x0 = srect.left() + 6.0 + k as f32 * 5.0;
                sp.rect_filled(
                    Rect::from_min_max(
                        Pos2::new(x0, srect.bottom() - 5.0 - bh),
                        Pos2::new(x0 + 3.5, srect.bottom() - 5.0),
                    ),
                    0.0,
                    super::state::C_ACCENT,
                );
            }
            if sresp.clicked() {
                self.request_spectrum_now();
            }
            for (i, name) in ["Loops", "Text"].iter().enumerate() {
                if ui.selectable_label(self.bottom_pane == i, *name).clicked() {
                    self.bottom_pane = i;
                }
            }
            ui.separator();
            let fx_label = if self.fx_open { "fx ●" } else { "fx" };
            if ib(ui, fx_label, "Effects window (F11)").clicked() {
                self.fx_open = !self.fx_open;
            }
        });
    }

    pub fn status_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if self.rec.is_some() {
                ui.label(
                    RichText::new("● REC")
                        .small()
                        .color(Color32::from_rgb(0xB0, 0x20, 0x20)),
                );
            }
            ui.label(RichText::new(&self.status).small());
        });
    }
}
