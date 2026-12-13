// The left parameter sidebar: knobs, speed, pitch, tone, mixer, tuning aid.

use super::state::{TranscribeApp, C_ACCENT, C_LABEL, C_MUTED};
use eframe::egui;
use egui::{Color32, RichText};

impl TranscribeApp {
    pub fn params_sidebar(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical()
            .id_salt("params_scroll")
            .show(ui, |ui| self.params_body(ui));
    }

    fn params_body(&mut self, ui: &mut egui::Ui) {
        ui.add_space(5.0);
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            ui.label(RichText::new("Speed / Pitch / Tone").strong().color(C_LABEL));
            ui.separator();
            if ui.small_button("FX window…").clicked() {
                self.fx_open = true;
            }
        });
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            ui.label(RichText::new("Speed").color(C_LABEL).small());
            let before = self.settings.speed;
            ui.add(
                egui::Slider::new(&mut self.settings.speed, 0.1..=2.0)
                    .show_value(true)
                    .custom_formatter(|v, _| format!("{:.0}%", v * 100.0)),
            );
            if (self.settings.speed - before).abs() > 1e-6 {
                self.restart_playing("speed slider");
            }
            for (lbl, v) in [("½", 0.5), ("1", 1.0), ("2", 2.0)] {
                if ui.small_button(lbl).clicked() {
                    self.settings.speed = v;
                    self.restart_playing("speed preset");
                }
            }
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            ui.label(RichText::new("Presets").color(C_LABEL).small());
            for (lbl, v) in [("Slow ½", 0.5), ("Slow ¾", 0.75), ("Normal", 1.0)] {
                if ui.small_button(lbl).clicked() {
                    self.settings.speed = v;
                    self.restart_playing("speed preset");
                }
            }
        });

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            ui.label(RichText::new("Pitch").strong().color(C_LABEL));
            ui.separator();
            ui.label(RichText::new("fine ±100 cents in the FX window").color(C_MUTED).small());
        });
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            ui.label(RichText::new("Semitones").color(C_LABEL).small());
            let before = self.settings.pitch_semitones;
            ui.add(
                egui::Slider::new(&mut self.settings.pitch_semitones, -12.0..=12.0)
                    .show_value(true)
                    .fixed_decimals(1),
            );
            if (self.settings.pitch_semitones - before).abs() > 1e-6 {
                self.restart_playing("semitones");
            }
        });
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            ui.label(RichText::new("Presets").color(C_LABEL).small());
            for (lbl, v) in [("Oct ↓", -12.0), ("None", 0.0), ("Oct ↑", 12.0)] {
                if ui.small_button(lbl).clicked() {
                    self.settings.pitch_semitones = v;
                    self.restart_playing("pitch preset");
                }
            }
        });

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            ui.label(RichText::new("Equalizer / tone").strong().color(C_LABEL));
        });
        for (label, which) in [("Bass", 0usize), ("Mid", 1), ("Treble", 2)] {
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(RichText::new(label).color(C_LABEL).small());
                let mut v =
                    [self.settings.bass_db, self.settings.mid_db, self.settings.treble_db][which];
                let before = v;
                ui.add(egui::Slider::new(&mut v, -15.0..=15.0).fixed_decimals(0));
                if (v - before).abs() > 1e-6 {
                    match which {
                        0 => self.settings.bass_db = v,
                        1 => self.settings.mid_db = v,
                        _ => self.settings.treble_db = v,
                    }
                    self.restart_playing("tone");
                }
            });
        }

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            ui.label(RichText::new("Mixer (channels)").strong().color(C_LABEL));
        });
        for ch in 0..2 {
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(RichText::new(format!("Ch {}", ch + 1)).color(C_LABEL).small());
                let mut g = self.mixer.gain[ch];
                let before = g;
                ui.add(egui::Slider::new(&mut g, -24.0..=12.0).fixed_decimals(0));
                if (g - before).abs() > 1e-6 {
                    self.mixer.gain[ch] = g;
                    self.restart_playing("mixer gain");
                }
                if ui.toggle_value(&mut self.mixer.mute[ch], "M").changed() {
                    self.restart_playing("mixer mute");
                }
                if ui.toggle_value(&mut self.mixer.solo[ch], "S").changed() {
                    self.restart_playing("mixer solo");
                }
            });
        }
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            let before = self.mixer.center_cut;
            ui.checkbox(&mut self.mixer.center_cut, "Center cut (remove common)");
            if before != self.mixer.center_cut {
                self.restart_playing("center cut");
            }
        });

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            ui.label(RichText::new("Tuning aid").strong().color(C_LABEL));
        });
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            self.tuner_row(ui);
        });
    }

    fn tuner_row(&mut self, ui: &mut egui::Ui) {
        match self.tuner {
            Some((f, conf)) if conf > 0.15 => match crate::dsp::note_name(f, 440.0) {
                Some((name, cents)) => {
                    let col = if cents.abs() <= 10 {
                        Color32::from_rgb(0x20, 0x70, 0x30)
                    } else {
                        C_ACCENT
                    };
                    ui.label(
                        RichText::new(format!("♪ {name} {f:.1} Hz ({cents:+}¢)"))
                            .strong()
                            .color(col),
                    );
                }
                None => {
                    ui.label(RichText::new("♪ ...").weak());
                }
            },
            _ => {
                ui.label(RichText::new("♪ — play or move the cursor").weak().small());
            }
        }
    }
}
