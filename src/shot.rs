// --screenshot support: capture the window and save it as a PNG, then the
// app closes cleanly. See the notes at the top of main.rs for why this is
// not eframe's built-in screenshot.
//
// Primary path: ffmpeg x11grab of the window's desktop region (works on X11
// desktops; the app cannot see where its own window is on this GNOME Wayland
// session, so the position defaults to the top-left, which matches where the
// check opens the window).
// Fallback: GL back-buffer read from inside the app (may be black after a
// swap on some drivers).

use eframe::egui;

/// Window size in native screen pixels (best effort). Position is (0,0)
/// because the compositor does not report it to the app here.
pub fn window_screen_rect(ctx: &egui::Context) -> (i32, i32, u32, u32) {
    let ppp_outer = ctx.pixels_per_point();
    let (rect, ppp_opt) = ctx.input(|i| {
        let v = i.viewport();
        (v.inner_rect, v.native_pixels_per_point)
    });
    let ppp = ppp_opt.unwrap_or(ppp_outer).max(0.1);
    let (pw, ph) = match rect {
        Some(r) => (r.width(), r.height()),
        None => (1131.0, 688.0),
    };
    let w = ((pw * ppp).round().max(1.0)).min(8192.0) as u32;
    let h = ((ph * ppp).round().max(1.0)).min(8192.0) as u32;
    let (x, y) = match rect {
        Some(r) => ((r.left() * ppp).round() as i32, (r.top() * ppp).round() as i32),
        None => (0, 0),
    };
    (x, y, w, h)
}

pub fn save_screenshot(
    gl: Option<&std::sync::Arc<eframe::glow::Context>>,
    (w, h): (u32, u32),
    x: i32,
    y: i32,
    path: &str,
) {
    let display = std::env::var("DISPLAY").unwrap_or_else(|_| ":0".into());
    let dst = std::path::PathBuf::from(path);
    let tmp = dst.with_extension("part.png");
    let tmp_s = tmp.to_string_lossy().to_string();
    let disp_fmt = format!("{display}+{x},{y}");
    let size = format!("{w}x{h}");
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let st = std::process::Command::new("ffmpeg")
            .args(["-hide_banner", "-loglevel", "error"])
            .args(["-f", "x11grab"])
            .args(["-framerate", "2", "-video_size", &size])
            .args(["-i", &disp_fmt])
            .args(["-frames:v", "1", "-y"])
            .arg(&tmp_s)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|s| s.success());
        let _ = tx.send(st);
    });
    let grabbed = match rx.recv_timeout(std::time::Duration::from_secs(6)) {
        Ok(Ok(true)) => tmp.exists(),
        _ => {
            eprintln!("shot: x11grab failed, falling back to GL read");
            false
        }
    };
    if grabbed {
        let saved = std::fs::rename(&tmp, path).or_else(|_| std::fs::copy(&tmp, path).map(|_| ()));
        match saved {
            Ok(_) => {
                eprintln!("translop: screenshot saved to {path} (x11grab)");
                return;
            }
            Err(e) => eprintln!("shot: could not move capture: {e}"),
        }
    }
    let _ = std::fs::remove_file(&tmp);
    if let Some(gl) = gl {
        if let Some(rgba) = gl_backbuffer_pixels(gl, (w, h)) {
            let img = image::RgbaImage::from_vec(w, h, rgba).expect("capture buffer mismatch");
            match img.save(path) {
                Ok(_) => {
                    eprintln!("translop: screenshot saved to {path} (GL fallback, may be blank)");
                    return;
                }
                Err(e) => eprintln!("shot: GL fallback save failed: {e}"),
            }
        }
    }
    eprintln!("translop: screenshot: all capture methods failed");
}

fn gl_backbuffer_pixels(
    gl: &std::sync::Arc<eframe::glow::Context>,
    (w, h): (u32, u32),
) -> Option<Vec<u8>> {
    use eframe::glow::HasContext;
    let mut pixels = vec![0u8; (w as usize) * (h as usize) * 4];
    unsafe {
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
    Some(flipped)
}
