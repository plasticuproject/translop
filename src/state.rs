// Palette, shared types and application state for the Transcribe!-style app.

#![allow(dead_code)]

use std::sync::mpsc::Receiver;
use std::time::Instant;

// Dark-mode palette, matching modern audio/artcraft tools (per the person's
// request to deviate from the original's light style).
pub const C_TOPBAR: eframe::egui::Color32 = eframe::egui::Color32::from_rgb(0x14, 0x15, 0x18);
pub const C_TOOLBAR_BG: eframe::egui::Color32 = eframe::egui::Color32::from_rgb(0x1E, 0x1F, 0x23);
pub const C_FX_BG: eframe::egui::Color32 = eframe::egui::Color32::from_rgb(0x24, 0x25, 0x29);
pub const C_SIDEBAR_BG: eframe::egui::Color32 = eframe::egui::Color32::from_rgb(0x24, 0x25, 0x29);
pub const C_WAVE_BG: eframe::egui::Color32 = eframe::egui::Color32::from_rgb(0x13, 0x14, 0x17);
pub const C_LABEL: eframe::egui::Color32 = eframe::egui::Color32::from_rgb(0xB9, 0xBB, 0xC0);
pub const C_MUTED: eframe::egui::Color32 = eframe::egui::Color32::from_rgb(0x77, 0x7A, 0x82);
pub const C_SPECTRUM_BG: eframe::egui::Color32 = eframe::egui::Color32::from_rgb(0x11, 0x12, 0x14);
pub const C_SPECTRUM_BAR: eframe::egui::Color32 = eframe::egui::Color32::from_rgb(0xFF, 0xA5, 0x3C);
pub const C_SPECTRUM_LINE: eframe::egui::Color32 =
    eframe::egui::Color32::from_rgb(0x55, 0x58, 0x60);
pub const C_STATUS_BG: eframe::egui::Color32 = eframe::egui::Color32::from_rgb(0x1A, 0x1B, 0x1E);
pub const C_PANEL_BG: eframe::egui::Color32 = eframe::egui::Color32::from_rgb(0x1F, 0x20, 0x24);
pub const C_ACCENT: eframe::egui::Color32 = eframe::egui::Color32::from_rgb(0xFF, 0xA5, 0x3C);
pub const C_WAVE_IN: eframe::egui::Color32 = eframe::egui::Color32::from_rgb(0x64, 0xB6, 0xF0);
pub const C_WAVE_OUT: eframe::egui::Color32 = eframe::egui::Color32::from_rgb(0x8A, 0x62, 0x28);
pub const C_LOOP_ON: eframe::egui::Color32 = eframe::egui::Color32::from_rgb(0xFF, 0xA5, 0x3C);

pub fn c_sel() -> eframe::egui::Color32 {
    eframe::egui::Color32::from_rgba_unmultiplied(255, 154, 60, 56)
}

pub const LOOP_MIN: f64 = 0.25;
pub const LOOP_NAMES: [&str; 12] = ["A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L"];
pub const SHOT_FRAME: u64 = 60;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Knob {
    Mono,
    Speed,
    PitchSemis,
    PitchCents,
}

#[derive(Clone, Copy, Default)]
pub struct MixerState {
    pub gain: [f32; 2],
    pub mute: [bool; 2],
    pub solo: [bool; 2],
    pub center_cut: bool,
}

pub struct Loop {
    pub on: bool,
    pub name: String,
    pub start: f64,
    pub end: f64,
}

pub enum LoadState {
    Empty,
    Loading {
        rx: Receiver<Result<crate::audio::DecodedTrack, String>>,
    },
    Ready {
        track: Box<crate::audio::DecodedTrack>,
    },
    Failed {
        msg: String,
    },
}

pub struct TranscribeApp {
    pub state: LoadState,
    pub settings: crate::audio::PlaySettings,
    pub player: Option<crate::audio::PlayerJob>,
    pub rubberband_ok: bool,
    pub rb_rx: Option<Receiver<bool>>,
    pub screenshot_to: Option<String>,
    pub frames: u64,
    pub shot_saved: bool,
    pub shot_requested: bool,
    pub shot_cb_tx: Option<std::sync::Arc<std::sync::mpsc::Sender<(u32, u32, Vec<u8>)>>>,
    pub shot_cb_rx: Option<std::sync::mpsc::Receiver<(u32, u32, Vec<u8>)>>,
    pub shot_requested_at: Option<Instant>,
    pub sel_start: f64,
    pub sel_end: f64,
    pub dragging: bool,
    pub loops: Vec<Loop>,
    pub active_loop: usize,
    pub loop_round_start: Option<(Instant, f64)>,
    pub bottom_pane: usize,
    pub mixer: MixerState,
    pub notes: Vec<(String, String)>,
    pub notes_dirty: bool,
    pub notes_path: Option<String>,
    pub pitch_knob: Knob,
    pub knob_vals: [f32; 4],
    pub spectrum: Option<Vec<f32>>,
    pub spec_rx: Option<Receiver<Result<Vec<f32>, String>>>,
    pub spec_request: Option<(String, f64)>,
    pub tuner: Option<(f32, f32)>,
    pub tuner_at: Instant,
    pub pos: f64,
    pub view_start: f64,   // left edge of the visible wave window (seconds)
    pub view_span: f64,    // visible time span; 0 = show the whole track
    pub follow_cursor: bool, // auto-scroll the zoomed view while playing
    pub shown_title: String,
    pub rec: Option<crate::audio::RecordJob>,
    pub rec_path: Option<String>,
    pub status: String,
    pub fx_open: bool,
}

impl TranscribeApp {
    pub fn new(_cc: &eframe::CreationContext<'_>, screenshot_to: Option<String>) -> Self {
        use crate::audio::PlaySettings;
        TranscribeApp {
            state: LoadState::Empty,
            settings: PlaySettings::default(),
            player: None,
            rubberband_ok: false,
            rb_rx: Some(crate::audio::spawn_capability_probe()),
            screenshot_to,
            frames: 0,
            shot_saved: false,
            shot_requested: false,
            shot_cb_tx: None,
            shot_cb_rx: None,
            shot_requested_at: None,
            sel_start: 0.0,
            sel_end: 0.0,
            dragging: false,
            loops: Vec::new(),
            active_loop: usize::MAX,
            loop_round_start: None,
            bottom_pane: 0,
            mixer: MixerState::default(),
            notes: vec![("Notes".into(), String::new())],
            notes_dirty: false,
            notes_path: None,
            pitch_knob: Knob::PitchSemis,
            knob_vals: [5.0; 4],
            spectrum: None,
            spec_rx: None,
            spec_request: None,
            tuner: None,
            tuner_at: std::time::Instant::now(),
            pos: 0.0,
            view_start: 0.0,
            view_span: 0.0, // 0 = fit the whole track
            follow_cursor: true,
            shown_title: String::new(),
            rec: None,
            rec_path: None,
            status: "Open a sound file to begin (File > Open, or the folder button)".into(),
            fx_open: false,
        }
    }
}

