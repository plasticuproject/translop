// Audio engine for the Translop-style app.
//
// All audio work goes through the system ffmpeg binary (proven available on
// this machine), so no native audio libraries are needed at build time:
//  - decode any audio/video file to interleaved stereo samples (for display)
//  - playback with speed change without pitch change (atempo), pitch shift
//    (rubberband when available), tone shaping (firequalizer) and a channel
//    mixer (pan), writing straight to the sound server with `-f pulse`
//  - microphone recording via the pulse input device
//
// WAV files are parsed natively (PCM 8/16/24/32-bit and 32-bit float); any
// other format is converted to a 16-bit WAV in the system temp dir first.

use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;

pub const PLAY_RATE: u32 = 44100;

// ---------------------------------------------------------------- decoding

#[derive(Clone)]
pub struct TrackInfo {
    pub path: String,
    pub name: String,
    pub duration: f64,
    pub sample_rate: u32,
    pub channels: u32,
}

impl TrackInfo {
    fn from_samples(path: &str, sample_rate: u32, channels: u32, total_samples: u64) -> Self {
        TrackInfo {
            path: path.to_string(),
            name: std::path::Path::new(path)
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| path.to_string()),
            duration: total_samples as f64 / (sample_rate as f64 * channels.max(1) as f64),
            sample_rate,
            channels,
        }
    }
}

#[derive(Clone)]
pub struct DecodedTrack {
    pub info: TrackInfo,
    /// interleaved, `channels` channels of f32 samples
    pub samples: Vec<f32>,
    /// one peak value per column per channel, for the waveform overview
    pub peaks: Vec<[f32; 2]>,
}

/// Background job that decodes a file into display samples.
pub fn spawn_decode(path: String) -> std::sync::mpsc::Receiver<Result<DecodedTrack, String>> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let res = decode_blocking(&path);
        let _ = tx.send(res);
    });
    rx
}

fn decode_blocking(path: &str) -> Result<DecodedTrack, String> {
    // Native WAV fast path.
    if path.to_ascii_lowercase().ends_with(".wav") {
        if let Ok(t) = parse_wav(path) {
            let peaks = crate::dsp::compute_peaks(&t.samples, t.channels as usize, 960);
            return Ok(DecodedTrack {
                info: TrackInfo::from_samples(
                    path,
                    t.sample_rate,
                    t.channels as u32,
                    t.samples.len() as u64,
                ),
                samples: t.samples,
                peaks,
            });
        }
        // fall through to ffmpeg
    }

    // Everything else: convert to 16-bit stereo WAV in temp, then parse.
    let key = format!(
        "{:x}",
        path.len() as u64 ^ std::fs::metadata(path).map(|m| m.len()).unwrap_or(0).wrapping_mul(2654435761)
    );
    let stem = std::path::Path::new(path)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "audio".into());
    let safe_stem: String = stem
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    let cache = std::env::temp_dir().join(format!("translop-decode-{}-{}.wav", safe_stem, key));
    let out = Command::new("ffmpeg")
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-i",
            path,
            "-vn",
            "-ac",
            "2",
            "-ar",
            &PLAY_RATE.to_string(),
            "-c:a",
            "pcm_s16le",
        ])
        .arg(&cache)
        .stderr(Stdio::null())
        .status()
        .map_err(|e| format!("ffmpeg failed to run: {e}"))?;
    if !out.success() {
        return Err(format!(
            "ffmpeg could not read this file: {}",
            std::path::Path::new(path)
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| path.into())
        ));
    }
    let t = parse_wav(cache.to_string_lossy().as_ref()).map_err(|e| e)?;
    let peaks = crate::dsp::compute_peaks(&t.samples, t.channels as usize, 960);
    Ok(DecodedTrack {
        info: TrackInfo::from_samples(path, t.sample_rate, t.channels as u32, t.samples.len() as u64),
        samples: t.samples,
        peaks,
    })
}

struct RawWav {
    samples: Vec<f32>,
    sample_rate: u32,
    channels: usize,
}

/// Minimal RIFF/WAVE parser: PCM u8/s16/s24/s32 and IEEE float32.
fn parse_wav(path: &str) -> Result<RawWav, String> {
    let mut data = Vec::new();
    std::fs::File::open(path)
        .and_then(|mut f| f.read_to_end(&mut data))
        .map_err(|e| format!("cannot open {path}: {e}"))?;
    if data.len() < 44 || &data[0..4] != b"RIFF" || &data[8..12] != b"WAVE" {
        return Err("not a RIFF/WAVE file".into());
    }
    let mut fmt: Option<(u16, usize, u32, u16)> = None; // format, channels, rate, bits
    let mut data_range: Option<(usize, usize)> = None;
    let mut p = 12usize;
    while p + 8 <= data.len() {
        let id = &data[p..p + 4];
        let size = u32::from_le_bytes([data[p + 4], data[p + 5], data[p + 6], data[p + 7]]) as usize;
        let body = p + 8;
        match id {
            b"fmt " if body + size <= data.len() && size >= 16 => {
                let audio_format = u16::from_le_bytes([data[body], data[body + 1]]);
                let channels = u16::from_le_bytes([data[body + 2], data[body + 3]]) as usize;
                let rate = u32::from_le_bytes([
                    data[body + 4],
                    data[body + 5],
                    data[body + 6],
                    data[body + 7],
                ]);
                let bits = u16::from_le_bytes([data[body + 14], data[body + 15]]);
                fmt = Some((audio_format, channels, rate, bits));
            }
            b"data" => {
                let end = (body + size).min(data.len());
                data_range = Some((body, end));
            }
            _ => {}
        }
        p = body + size + (size & 1);
    }
    let (audio_format, channels, rate, bits) =
        fmt.ok_or_else(|| "wav has no fmt chunk".to_string())?;
    let (start, end) = data_range.ok_or_else(|| "wav has no data chunk".to_string())?;
    if channels == 0 || rate == 0 {
        return Err("wav has unusable fmt values".into());
    }
    let payload = &data[start..end];
    let bytes_per_sample = (bits / 8) as usize;
    if bytes_per_sample == 0 {
        return Err("unsupported bit depth".into());
    }
    let frames = payload.len() / (bytes_per_sample * channels);
    let mut samples = Vec::with_capacity(frames * channels);
    let is_float = audio_format == 3;
    // extensible format (0xFFFE): treat like PCM based on bit depth, float if
    // the first two subformat bytes say IEEE float
    let is_float = if audio_format == 0xFFFE {
        // subformat GUID begins just past the fmt body if it is present
        body_guid_is_float(&data, start.saturating_sub(0), bits)
    } else {
        is_float
    };
    for f in 0..frames {
        for c in 0..channels {
            let o = (f * channels + c) * bytes_per_sample;
            if o + bytes_per_sample > payload.len() {
                break;
            }
            let b = &payload[o..o + bytes_per_sample];
            let v: f32 = match (bits, is_float) {
                (8, _) => (b[0] as i16 as f32 - 128.0) / 128.0,
                (16, false) => i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0,
                (24, false) => {
                    let x = ((b[2] as i32) << 24 | (b[1] as i32) << 16 | (b[0] as i32) << 8) >> 8;
                    x as f32 / 8388608.0
                }
                (32, false) => i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32 / 2147483648.0,
                (32, true) => f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
                _ => 0.0,
            };
            samples.push(v);
        }
    }
    Ok(RawWav {
        samples,
        sample_rate: rate,
        channels,
    })
}

fn body_guid_is_float(_data: &[u8], _pos: usize, bits: u16) -> bool {
    // The extensible-format GUID is stored in the fmt chunk after the cbSize
    // field; rather than walking it precisely, rely on bit depth: 32-bit
    // extensible wavs produced by ffmpeg use float.
    bits == 32
}

// ---------------------------------------------------------------- playback

#[derive(Clone)]
pub struct PlaySettings {
    pub speed: f32,           // 1.0 = normal
    pub pitch_semitones: f32, // -12..12
    pub pitch_cents: f32,     // -100..100 fine tuning
    pub balance: f32,         // -1 = left only, 0 = center, 1 = right only
    pub bass_db: f32,
    pub mid_db: f32,
    pub treble_db: f32,
    pub master_db: f32,
    pub ch_gain_db: [f32; 2],
    pub ch_mute: [bool; 2],
    pub ch_solo: [bool; 2],
    pub channels: usize, // 1 or 2
    pub center_cut: bool,
}

impl Default for PlaySettings {
    fn default() -> Self {
        PlaySettings {
            speed: 1.0,
            pitch_semitones: 0.0,
            pitch_cents: 0.0,
            balance: 0.0,
            bass_db: 0.0,
            mid_db: 0.0,
            treble_db: 0.0,
            master_db: 0.0,
            ch_gain_db: [0.0, 0.0],
            ch_mute: [false, false],
            ch_solo: [false, false],
            channels: 2,
            center_cut: false,
        }
    }
}

impl PlaySettings {
    fn is_neutral_mixer(&self) -> bool {
        self.ch_gain_db.iter().all(|g| *g == 0.0)
            && self.ch_mute.iter().all(|m| !*m)
            && self.ch_solo.iter().all(|s| !*s)
            && !self.center_cut
            && self.master_db == 0.0
            && self.bass_db == 0.0
            && self.mid_db == 0.0
            && self.treble_db == 0.0
    }
    fn is_neutral_pitch(&self) -> bool {
        self.pitch_semitones.abs() < 0.01 && self.pitch_cents.abs() < 0.5
    }
}

/// Build the ffmpeg audio filter graph for the current settings. When
/// `rubberband_ok` is false, speed/pitch fall back to plain `atempo`
/// (pitch shift unavailable).
pub fn build_graph(s: &PlaySettings, rubberband_ok: bool) -> String {
    let mut parts: Vec<String> = Vec::new();

    // channel mixer: map input channels to stereo with gains
    let any_solo = s.ch_solo.iter().any(|x| *x);
    let gain = |i: usize| -> f32 {
        if s.channels <= i {
            return 1.0;
        }
        if any_solo && !s.ch_solo[i] {
            return 0.0;
        }
        if s.ch_mute[i] {
            return 0.0;
        }
        10.0f32.powf(s.ch_gain_db[i] / 20.0)
    };
    if !s.is_neutral_mixer() {
        let g0 = gain(0);
        let g1 = gain(if s.channels >= 2 { 1 } else { 0 });
        if s.channels >= 2 {
            if s.center_cut {
                // remove common (center) content: L-R / R-L, then a global gain;
                // ffmpeg pan syntax needs the coefficient before the channel name
                let m = (g0 + g1) * 0.5;
                parts.push(format!(
                    "pan=stereo|c0={m:.4}*c0-{m:.4}*c1|c1={m:.4}*c1-{m:.4}*c0,volume=0.5"
                ));
            } else {
                parts.push(format!("pan=stereo|c0={g0:.5}*c0|c1={g1:.5}*c1"));
            }
        } else {
            let g = (g0 + g1) * 0.5;
            parts.push(format!("pan=stereo|c0={g:.5}*c0|c1={g:.5}*c0"));
        }
    } else if s.channels < 2 {
        // still need to make mono into stereo for consistent output
        parts.push("pan=stereo|c0=c0|c1=c0".to_string());
    }

    // tone shaping
    if s.bass_db != 0.0 || s.mid_db != 0.0 || s.treble_db != 0.0 {
        parts.push(format!(
            "firequalizer=gain_entry='entry(60,{:.2});entry(800,{:.2});entry(6000,{:.2})'",
            s.bass_db, s.mid_db, s.treble_db
        ));
    }

    // ===== engine =========================================================
    // v0.2.0: when ffmpeg's rubberband filter is present, run ONE high-quality
    // rubberband stage (tempo + pitch together, formants preserved, crisp
    // transients). Rubberband is a phase-vocoder + time-domain hybrid (the
    // same class of engine the classic transcription assistants use), and a
    // single stage both sounds noticeably better than atempo+rubberband
    // stacked and tracks the selection-loop end exactly. The atempo fallback
    // keeps working whenever the rubberband filter is missing (probed into
    // rubberband_ok at startup).
    let want_speed = f64::from(s.speed).clamp(0.05, 4.0);
    let want_pitch = if s.is_neutral_pitch() {
        1.0
    } else {
        2.0f64.powf((f64::from(s.pitch_semitones) + f64::from(s.pitch_cents) / 100.0) / 12.0)
    };
    let nearly_1 = |x: f64| (x - 1.0).abs() < 1e-4;
    if rubberband_ok && (!nearly_1(want_speed) || !nearly_1(want_pitch)) {
        // rubberband's tempo parameter IS the speed multiplier: tempo=0.5
        // halves the tempo (duration doubles, slower playback). Feeding it
        // 1/speed inverts the control (that was the v0.2.0 regression).
        parts.push(format!(
            "rubberband=tempo={:.6}:pitch={:.6}:transients=crisp",
            want_speed, want_pitch
        ));
    } else {
        // fallback: plain atempo chain for speed (pitch untouched);
        // rubberband pitch-only when a shift is requested but tempo is 1.0
        let mut speed = want_speed;
        while speed < 0.5 {
            parts.push("atempo=0.5".to_string());
            speed *= 2.0;
        }
        if !nearly_1(speed) {
            parts.push(format!("atempo={speed:.6}"));
        }
        if !nearly_1(want_pitch) && rubberband_ok {
            parts.push(format!("rubberband=pitch={want_pitch:.6}:transients=crisp"));
        }
    }

    // master level
    if s.master_db != 0.0 {
        parts.push(format!("volume={:.4}", 10.0f32.powf(s.master_db / 20.0)));
    }

    // stereo balance, applied last so it survives the channel mixer
    if s.balance.abs() > 0.01 {
        let (gl, gr) = if s.balance < 0.0 {
            (1.0, 1.0 + s.balance)
        } else {
            (1.0 - s.balance, 1.0)
        };
        parts.push(format!("pan=stereo|c0={gl:.4}*c0|c1={gr:.4}*c1"));
    }

    parts.join(",")
}

fn progress_thread(
    stderr: impl Read + Send + 'static,
    position_us: Arc<AtomicU64>,
    ended: Arc<AtomicBool>,
    done_tx: std::sync::mpsc::Sender<()>,
) {
    std::thread::spawn(move || {
        use std::io::BufRead;
        let rd = std::io::BufReader::new(stderr);
        for line in rd.lines() {
            let Ok(line) = line else { break };
            if let Some(v) = line
                .strip_prefix("out_time_us=")
                .or_else(|| line.strip_prefix("out_time_ms="))
            {
                if let Ok(us) = v.trim().parse::<u64>() {
                    position_us.store(us, Ordering::Relaxed);
                }
            } else if line.trim() == "progress=end" {
                ended.store(true, Ordering::Relaxed);
                break;
            }
        }
        let _ = done_tx.send(());
    });
}

/// One spawned ffmpeg playback process.
pub struct PlayerJob {
    pub child: Child,
    pub position_us: Arc<AtomicU64>,
    pub ended: Arc<AtomicBool>,
    pub start_pos: f64,
    pub started: Instant,
    pub speed: f32,
    _done_rx: std::sync::mpsc::Receiver<()>,
    _rubberband_used: bool,
}

impl PlayerJob {
    pub fn spawn(
        path: &str,
        start_pos: f64,
        settings: &PlaySettings,
        rubberband_ok: bool,
    ) -> Result<PlayerJob, String> {
        let settings = settings.clone();
        // with rubberband available there is no need to zero out the pitch:
        // the single-stage engine handles tempo+pitch together. Without it
        // the pitch is dropped (atempo cannot shift pitch).
        let graph = build_graph(&settings, rubberband_ok);
        let graph_used_rubberband = graph.contains("rubberband");

        let mut cmd = Command::new("ffmpeg");
        cmd.arg("-hide_banner").arg("-nostats").arg("-progress").arg("pipe:2");
        if start_pos > 0.05 {
            cmd.arg("-ss").arg(format!("{start_pos:.3}"));
        }
        cmd.arg("-i").arg(path);
        if !graph.is_empty() {
            cmd.arg("-af").arg(&graph);
        }
        cmd.args(["-c:a", "pcm_s16le", "-ar"])
            .arg(PLAY_RATE.to_string())
            .args(["-ac", "2", "-f", "pulse", "default"]);
        cmd.stdout(Stdio::null()).stderr(Stdio::piped());

        let mut child = cmd.spawn().map_err(|e| format!("could not start playback: {e}"))?;
        let stderr = child.stderr.take().expect("stderr piped");
        let position_us = Arc::new(AtomicU64::new(0));
        let ended = Arc::new(AtomicBool::new(false));
        let (tx, rx) = std::sync::mpsc::channel();
        progress_thread(stderr, position_us.clone(), ended.clone(), tx);

        Ok(PlayerJob {
            child,
            position_us,
            ended,
            start_pos,
            started: Instant::now(),
            speed: settings.speed,
            _done_rx: rx,
            _rubberband_used: graph_used_rubberband,
        })
    }

    /// Best-estimate playback position (wall clock corrected by ffmpeg progress).
    /// ffmpeg reports out_time in OUTPUT time (after atempo speed scaling), so
    /// it must be rescaled back to track time (out / speed) before it can be
    /// compared with track positions.
    pub fn position(&self) -> f64 {        let est = self.start_pos + self.started.elapsed().as_secs_f64() * self.speed.max(0.01) as f64;
        let reported = self.position_us.load(Ordering::Relaxed) as f64 / 1e6;
        if reported > 0.0 {
            let reported_track = self.start_pos + reported / self.speed.max(0.01) as f64;
            if reported_track <= est + 0.75 {
                return reported_track.max(self.start_pos);
            }
        }
        est
    }

    pub fn exited(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(Some(_)))
    }

    /// Did ffmpeg reach the end of the track on its own (exit status 0)?
    pub fn ended_naturally(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(Some(st)) if st.success())
    }

    /// Stop playback: ask ffmpeg politely (SIGTERM) first so the audio device
    /// stream closes cleanly and no sound lingers, then make sure it is gone.
    pub fn halt(&mut self) {
        #[cfg(unix)]
        {
            let pid = self.child.id();
            let _ = Command::new("kill")
                .args(["-TERM", &pid.to_string()])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
        // bound the wait: if it does not exit within ~200 ms, kill hard
        for _ in 0..20 {
            match self.child.try_wait() {
                Ok(Some(_)) => return,
                Ok(None) => std::thread::sleep(std::time::Duration::from_millis(10)),
                Err(_) => return,
            }
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for PlayerJob {
    fn drop(&mut self) {
        // normally halt() already ran; belt and braces for early returns
        self.halt();
    }
}

// ---------------------------------------------------------------- recording

pub struct RecordJob {
    pub child: Child,
    pub path: String,
    pub started: Instant,
}

impl RecordJob {
    pub fn start(path: String) -> Result<RecordJob, String> {
        let child = Command::new("ffmpeg")
            .args(["-hide_banner", "-loglevel", "error"])
            .args(["-f", "pulse", "-i", "default"])
            .args(["-ac", "2", "-ar"])
            .arg(PLAY_RATE.to_string())
            .args(["-c:a", "pcm_s16le"])
            .arg(&path)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("could not start recording: {e}"))?;
        Ok(RecordJob {
            child,
            path,
            started: Instant::now(),
        })
    }

    /// Ask ffmpeg nicely to finish (SIGTERM) so the WAV header is written.
    pub fn stop(&mut self) {
        #[cfg(unix)]
        {
            let pid = self.child.id();
            let _ = Command::new("kill")
                .args(["-TERM", &pid.to_string()])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
        let _ = self.child.wait();
    }
}

// ---------------------------------------------------------------- capability probe

/// Is the rubberband pitch-shift filter available? (probed once, at startup)
pub fn spawn_capability_probe() -> std::sync::mpsc::Receiver<bool> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let ok = Command::new("ffmpeg")
            .args(["-hide_banner", "-filters"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
            .map(|o| {
                let s = String::from_utf8_lossy(&o.stdout).to_string();
                s.contains("rubberband")
            })
            .unwrap_or(false);
        let _ = tx.send(ok);
    });
    rx
}

// ---------------------------------------------------------------- file dialogs

pub fn spawn_open_dialog() -> Option<String> {
    rfd::FileDialog::new()
        .add_filter(
            "Sound and video files",
            &[
                "wav", "mp3", "ogg", "oga", "flac", "m4a", "aac", "opus", "wma", "aiff", "aif",
                "au", "mp4", "mkv", "mov", "avi", "webm",
            ],
        )
        .add_filter("All files", &["*"])
        .pick_file()
        .map(|p| p.to_string_lossy().to_string())
}

pub fn spawn_save_dialog() -> Option<String> {
    rfd::FileDialog::new()
        .add_filter("Text", &["txt"])
        .set_file_name("transcription-notes.txt")
        .save_file()
        .map(|p| p.to_string_lossy().to_string())
}

// ---------------------------------------------------------------- spectrum job

/// Decode a short window around `at` seconds and produce log-spaced spectrum
/// columns (values 0..1, indices matching dsp::log_axis_t).
pub fn spawn_spectrum(path: String, at: f64) -> std::sync::mpsc::Receiver<Result<Vec<f32>, String>> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let tmp = std::env::temp_dir().join(format!(
            "translop-spec-{}-{}.wav",
            std::process::id(),
            at.to_bits()
        ));
        let status = Command::new("ffmpeg")
            .args(["-hide_banner", "-loglevel", "error", "-y"])
            .args(["-ss", &format!("{at:.3}")])
            .args(["-t", "3.0"])
            .args(["-i", &path])
            .args(["-vn", "-ac", "1", "-ar", "22050", "-c:a", "pcm_s16le"])
            .arg(&tmp)
            .stderr(Stdio::null())
            .status();
        match status {
            Ok(st) if st.success() => {}
            _ => {
                let _ = tx.send(Err("ffmpeg could not decode a window for analysis".into()));
                return;
            }
        }
        let wav = match parse_wav(tmp.to_string_lossy().as_ref()) {
            Ok(w) => w,
            Err(e) => {
                let _ = tx.send(Err(e));
                return;
            }
        };
        let _ = std::fs::remove_file(&tmp);
        let cols = crate::dsp::spectrum_bins(&wav.samples, wav.sample_rate, 160);
        let _ = tx.send(Ok(cols));
    });
    rx
}
