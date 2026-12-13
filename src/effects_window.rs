// Floating FX window (F11 / Sound menu / toolbar button): all audio effect
// controls in one panel — speed, pitch (semitones + cents), balance, tone
// (bass/mid/treble) and master level. Every change restarts playback so the
// ffmpeg filter graph is rebuilt with the new values.

use super::state::{TranscribeApp, C_MUTED};
use eframe::egui;
use egui::RichText;

const C_LABEL: eframe::egui::Color32 = eframe::egui::Color32::from_rgb(0xB9, 0xBB, 0xC0);

impl TranscribeApp {
    pub fn effects_window(&mut self, ctx: &eframe::egui::Context) {
        if !self.fx_open {
            return;
        }
        // egui::Window borrows the open flag mutably while showing, so work
        // on a copy and write it back afterwards
        let mut open_flag = self.fx_open;
        {
            let window = egui::Window::new("FX — audio effects")
                .open(&mut open_flag)
                .resizable(false)
                .collapsible(false)
                .default_width(320.0);
            window.show(ctx, |ui| {
                self.fx_speed_row(ui);
                ui.add_space(4.0);
                ui.separator();
                self.fx_pitch_rows(ui);
                ui.add_space(4.0);
                ui.separator();
                self.fx_balance_row(ui);
                ui.add_space(4.0);
                ui.separator();
                self.fx_tone_rows(ui);
                ui.add_space(4.0);
                ui.separator();
                self.fx_master_row(ui);
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("changes restart playback to apply")
                            .small()
                            .color(C_MUTED),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("Reset all").clicked() {
                            let sp = self.settings.speed;
                            self.settings = crate::audio::PlaySettings::default();
                            self.settings.speed = sp;
                            self.restart_playing("FX reset all");
                        }
                    });
                });
            });
        }
        self.fx_open = open_flag;
    }

    fn fx_speed_row(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Speed (no pitch change)").strong().color(C_LABEL));
        ui.horizontal(|ui| {
            let before = self.settings.speed;
            ui.add(
                egui::Slider::new(&mut self.settings.speed, 0.1..=2.0)
                    .show_value(true)
                    .custom_formatter(|v, _| format!("{:.0}%", v * 100.0)),
            );
            if (self.settings.speed - before).abs() > 1e-6 {
                self.restart_playing("FX speed");
            }
        });
        ui.horizontal(|ui| {
            for (lbl, v) in [
                ("¼", 0.25),
                ("½", 0.5),
                ("¾", 0.75),
                ("1×", 1.0),
                ("1½", 1.5),
                ("2×", 2.0),
            ] {
                if ui.small_button(lbl).clicked() {
                    self.settings.speed = v;
                    self.restart_playing("FX speed preset");
                }
            }
        });
    }

    fn fx_pitch_rows(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Pitch").strong().color(C_LABEL));
        ui.horizontal(|ui| {
            let before = self.settings.pitch_semitones;
            ui.add(
                egui::Slider::new(&mut self.settings.pitch_semitones, -12.0..=12.0)
                    .show_value(true)
                    .fixed_decimals(1)
                    .custom_formatter(|v, _| format!("{v:+.1} st")),
            );
            if (self.settings.pitch_semitones - before).abs() > 1e-6 {
                self.restart_playing("FX pitch");
            }
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new("cents").color(C_LABEL));
            let before = self.settings.pitch_cents;
            ui.add(
                egui::Slider::new(&mut self.settings.pitch_cents, -100.0..=100.0)
                    .show_value(true)
                    .fixed_decimals(0),
            );
            if (self.settings.pitch_cents - before).abs() > 1e-6 {
                self.restart_playing("FX cents");
            }
        });
        ui.horizontal(|ui| {
            for (lbl, st) in [("-1 st", -1.0), ("0", 0.0), ("+1 st", 1.0), ("Oct↓", -12.0), ("Oct↑", 12.0)] {
                if ui.small_button(lbl).clicked() {
                    self.settings.pitch_semitones = st;
                    self.restart_playing("FX pitch preset");
                }
            }
        });
    }

    fn fx_balance_row(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Balance (left ↔ right)").strong().color(C_LABEL));
        ui.horizontal(|ui| {
            let before = self.settings.balance;
            ui.add(
                egui::Slider::new(&mut self.settings.balance, -1.0..=1.0)
                    .show_value(true)
                    .custom_formatter(|v, _| {
                        if v.abs() < 0.01 {
                            "center".into()
                        } else if v < 0.0 {
                            format!("L {:.0}%", -v * 100.0)
                        } else {
                            format!("R {:.0}%", v * 100.0)
                        }
                    }),
            );
            if (self.settings.balance - before).abs() > 1e-6 {
                self.restart_playing("FX balance");
            }
        });
    }

    fn fx_tone_rows(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Tone (equalizer)").strong().color(C_LABEL));
        for (label, which) in [("Bass", 0usize), ("Mid", 1), ("Treble", 2)] {
            ui.horizontal(|ui| {
                ui.label(RichText::new(label).color(C_LABEL));
                ui.add_space(6.0);
                let mut v =
                    [self.settings.bass_db, self.settings.mid_db, self.settings.treble_db][which];
                let before = v;
                ui.add(egui::Slider::new(&mut v, -15.0..=15.0).fixed_decimals(1).show_value(true));
                if (v - before).abs() > 1e-6 {
                    match which {
                        0 => self.settings.bass_db = v,
                        1 => self.settings.mid_db = v,
                        _ => self.settings.treble_db = v,
                    }
                    self.restart_playing("FX tone");
                }
                if ui.small_button("0").clicked() {
                    match which {
                        0 => self.settings.bass_db = 0.0,
                        1 => self.settings.mid_db = 0.0,
                        _ => self.settings.treble_db = 0.0,
                    }
                    self.restart_playing("FX tone reset");
                }
            });
        }
    }

    fn fx_master_row(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Master level").strong().color(C_LABEL));
        ui.horizontal(|ui| {
            let before = self.settings.master_db;
            ui.add(
                egui::Slider::new(&mut self.settings.master_db, -30.0..=12.0)
                    .show_value(true)
                    .fixed_decimals(1)
                    .custom_formatter(|v, _| format!("{v:+.1} dB")),
            );
            if (self.settings.master_db - before).abs() > 1e-6 {
                self.restart_playing("FX master");
            }
            if ui.small_button("0 dB").clicked() {
                self.settings.master_db = 0.0;
                self.restart_playing("FX master reset");
            }
        });
    }
}
