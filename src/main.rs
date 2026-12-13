// Entry point and panel wiring for the Transcribe!-style app.
// Implementation lives in state.rs, actions.rs, jobs.rs, panels_*.rs, shot.rs.

mod actions;
mod audio;
mod dsp;
mod effects_window;
mod jobs;
mod panels_bottom;
mod panels_params;
mod panels_top;
mod panels_wave;
mod shot;
mod state;

use eframe::egui;
use state::{TranscribeApp, C_FX_BG, C_PANEL_BG, C_WAVE_BG, C_SPECTRUM_BG, C_STATUS_BG,
    C_TOOLBAR_BG, C_TOPBAR, SHOT_FRAME};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut screenshot_to: Option<String> = None;
    let mut open_path: Option<String> = None;
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--screenshot" {
            if let Some(p) = args.get(i + 1) {
                screenshot_to = Some(p.clone());
            }
            i += 2;
        } else if args[i] == "--open" {
            if let Some(p) = args.get(i + 1) {
                open_path = Some(p.clone());
            }
            i += 2;
        } else {
            i += 1;
        }
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1131.0, 688.0])
        .with_title("Translop");
    if screenshot_to.is_some() {
        // the automated check must never steal focus
        viewport = viewport.with_active(false);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    let shot = screenshot_to.clone();
    let open_path_main = open_path.clone();
    if let Err(e) = eframe::run_native(
        "Translop",
        options,
        Box::new(move |cc| {
            let mut app = TranscribeApp::new(cc, shot);
            if let Some(p) = open_path_main {
                app.load_path(p);
            }
            if screenshot_to.is_some() {
                // show the effects window in automated screenshots
                app.fx_open = true;
            }
            Ok(Box::new(app))
        }),
    ) {
        eprintln!("translop: could not start: {e}");
        std::process::exit(1);
    }
}

pub fn new_app(cc: &eframe::CreationContext<'_>, screenshot_to: Option<String>) -> TranscribeApp {
    TranscribeApp::new(cc, screenshot_to)
}

impl eframe::App for TranscribeApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // not normally visible: every pixel is painted each frame
        [0.02, 0.02, 0.03, 1.0]
    }

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if self.frames == 1 {
            // dark theme, tuned toward modern audio/artcraft tools: deep
            // neutral greys, muted orange accent (the warm wave color)
            let mut v = egui::Visuals::dark();
            v.panel_fill = egui::Color32::from_rgb(0x1B, 0x1C, 0x1F);
            v.window_fill = egui::Color32::from_rgb(0x24, 0x25, 0x29);
            v.extreme_bg_color = egui::Color32::from_rgb(0x11, 0x12, 0x14);
            v.override_text_color = Some(egui::Color32::from_rgb(0xD8, 0xD9, 0xDC));
            v.widgets.noninteractive.bg_fill = egui::Color32::from_rgb(0x1B, 0x1C, 0x1F);
            v.widgets.noninteractive.fg_stroke =
                egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(0xD8, 0xD9, 0xDC));
            v.widgets.inactive.bg_fill = egui::Color32::from_rgb(0x28, 0x2A, 0x2E);
            v.widgets.inactive.fg_stroke =
                egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(0xC2, 0xC3, 0xC7));
            v.widgets.hovered.bg_fill = egui::Color32::from_rgb(0x33, 0x35, 0x3A);
            v.widgets.hovered.fg_stroke =
                egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(0xF2, 0xF2, 0xF2));
            v.widgets.active.bg_fill = egui::Color32::from_rgb(0x3C, 0x3E, 0x44);
            v.selection.bg_fill =
                egui::Color32::from_rgba_unmultiplied(255, 154, 60, 90);
            v.selection.stroke = egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(255, 154, 60));
            ctx.set_visuals(v);
        }
        self.frames += 1;
        self.poll_jobs(ctx);

        // bottom stack, first added = bottom edge
        egui::TopBottomPanel::bottom("statusbar")
            .exact_height(22.0)
            .frame(egui::Frame::new().fill(C_STATUS_BG))
            .show(ctx, |ui| self.status_bar(ui));

        egui::TopBottomPanel::bottom("bottom_band")
            .frame(egui::Frame::new().fill(C_PANEL_BG))
            .show(ctx, |ui| self.bottom_band(ui));

        egui::TopBottomPanel::bottom("keyboard")
            .exact_height(46.0)
            .frame(egui::Frame::new().fill(egui::Color32::from_rgb(0x26, 0x27, 0x2B)))
            .show(ctx, |ui| self.keyboard_panel(ui));

        egui::TopBottomPanel::bottom("spectrum")
            .exact_height(84.0)
            .frame(egui::Frame::new().fill(C_SPECTRUM_BG))
            .show(ctx, |ui| self.spectrum_panel(ui));

        egui::TopBottomPanel::top("top_chrome")
            .exact_height(58.0)
            .frame(egui::Frame::new().fill(C_TOPBAR))
            .show(ctx, |ui| self.top_chrome(ui));

        egui::TopBottomPanel::top("toolbar")
            .exact_height(40.0)
            .frame(egui::Frame::new().fill(C_TOOLBAR_BG))
            .show(ctx, |ui| self.toolbar(ui));

        egui::SidePanel::left("params")
            .exact_width(272.0)
            .frame(egui::Frame::new().fill(C_FX_BG))
            .show(ctx, |ui| self.params_sidebar(ui));

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(C_WAVE_BG))
            .show(ctx, |ui| {
                let screen = ctx.screen_rect();
                self.central(ui);
                // AFTER central: the capture must be the last primitive of
                // this layer, or shapes painted later never make it into the
                // shot (they draw after the readback).
                self.shot_capture_ui(ctx, ui);
                let _ = screen;
            });

        self.handle_shortcuts(ctx);
        self.effects_window(ctx);

        // ---- --screenshot bookkeeping (arm / deliver / timeout) --------
        // The capture callback itself is added inside the central panel
        // below, so it runs as the LAST GL primitive of the frame: at that
        // point every panel is painted and the back buffer holds the whole
        // picture (eframe clears the framebuffer just before painting).
        if self.screenshot_to.is_some() {
            if !self.shot_requested && self.frames >= SHOT_FRAME {
                self.shot_requested = true;
                self.shot_requested_at = Some(std::time::Instant::now());
            }
            if self.shot_requested {
                if let Some(rx) = &self.shot_cb_rx {
                    if let Ok((w, h, rgba)) = rx.try_recv() {
                        let path = self.screenshot_to.clone().unwrap_or_default();
                        self.shot_saved = true;
                        let img = image::RgbaImage::from_vec(w, h, rgba)
                            .expect("capture buffer mismatch");
                        match img.save(&path) {
                            Ok(_) => {
                                // the capture can read a few stale rows at the
                                // top of the GL buffer; fix them in the file
                                let tool = std::env::current_dir()
                                    .unwrap_or_default()
                                    .join("tools/repair_top_rows.py");
                                let _ = std::process::Command::new("python3")
                                    .arg(&tool)
                                    .arg(&path)
                                    .output();
                                eprintln!("translop: screenshot saved to {path}");
                            }
                            Err(e) => eprintln!("translop: screenshot save failed: {e}"),
                        }
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        return;
                    }
                }
                if let Some(t0) = self.shot_requested_at {
                    if t0.elapsed() > std::time::Duration::from_secs(8) {
                        eprintln!("shot: paint callback timed out, using window capture");
                        let path = self.screenshot_to.clone().unwrap_or_default();
                        let (x, y, w, h) = shot::window_screen_rect(ctx);
                        let gl = frame.gl().cloned();
                        shot::save_screenshot(gl.as_ref(), (w, h), x, y, &path);
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        return;
                    }
                }
            }
        }

        ctx.request_repaint();
    }
}

impl TranscribeApp {
    // Called inside CentralPanel::show with the ui of the last-drawn panel:
    // arms the paint callback that reads the finished frame before the swap.
    fn shot_capture_ui(&mut self, ctx: &egui::Context, ui: &egui::Ui) {
        if !self.shot_requested || self.shot_cb_rx.is_some() {
            return;
        }
        let screen = ctx.screen_rect();
        let (tx, rx) = std::sync::mpsc::channel();
        self.shot_cb_rx = Some(rx);
        self.shot_cb_tx = None;
        let _ = self.shot_cb_tx;
        ui.painter().add(egui::PaintCallback {
            rect: screen,
            callback: std::sync::Arc::new(eframe::egui_glow::CallbackFn::new(
                move |info, painter| {
                    let w = info.screen_size_px[0].max(1);
                    let h = info.screen_size_px[1].max(1);
                    let mut pixels = vec![0u8; (w as usize) * (h as usize) * 4];
                    let gl = painter.gl();
                    unsafe {
                        use eframe::glow::HasContext;
                        gl.read_pixels(
                            0,
                            0,
                            w as i32,
                            h as i32,
                            eframe::glow::RGBA,
                            eframe::glow::UNSIGNED_BYTE,
                            eframe::glow::PixelPackData::Slice(Some(&mut pixels)),
                        );
                    }
                    let stride = w as usize * 4;
                    let mut flipped = Vec::with_capacity(pixels.len());
                    for row in pixels.chunks_exact(stride).rev() {
                        flipped.extend_from_slice(row);
                    }
                    let _ = tx.send((w, h, flipped));
                },
            )),
        });
    }
}
