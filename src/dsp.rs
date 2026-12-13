// Small analysis helpers for the Transcribe!-style app.

/// Peak amplitude per pixel column, per channel: `peaks[col] = [left, right]`.
pub fn compute_peaks(samples: &[f32], channels: usize, columns: usize) -> Vec<[f32; 2]> {
    let ch = channels.max(1);
    let frames = samples.len() / ch;
    let mut peaks = vec![[0.0f32, 0.0f32]; columns];
    if frames == 0 || columns == 0 {
        return peaks;
    }
    let step = (frames as f32 / columns as f32).max(1.0);
    for col in 0..columns {
        let start = (col as f32 * step) as usize;
        let end = (((col + 1) as f32 * step) as usize).min(frames);
        if end <= start {
            continue;
        }
        let mut l = 0.0f32;
        let mut r = 0.0f32;
        let inner = ((end - start) / 32).max(1);
        let mut i = start;
        while i < end {
            let lv = samples[i * ch].abs();
            if lv > l {
                l = lv;
            }
            if ch > 1 {
                let rv = samples[i * ch + 1].abs();
                if rv > r {
                    r = rv;
                }
            }
            i += inner;
        }
        if ch == 1 {
            r = l;
        }
        peaks[col] = [l, r];
    }
    peaks
}

/// Frequency axis for the spectrum display (musical, log-spaced).
#[allow(dead_code)] // kept for future spectrum ruler spacing
pub fn log_frequencies(count: usize, f_low: f32, f_high: f32) -> Vec<f32> {
    if count == 0 {
        return vec![];
    }
    let (a, b) = (f_low.max(20.0), f_high.max(f_low.max(20.0) + 1.0));
    let (la, lb) = (a.ln(), b.ln());
    (0..count)
        .map(|i| {
            let t = i as f32 / (count - 1).max(1) as f32;
            (la + (lb - la) * t).exp()
        })
        .collect()
}

/// Frequency -> 0..1 position on the spectrum display's log axis (matches
/// spectrum_bins below). None when outside the shown range.
pub fn log_axis_t(hz: f32) -> Option<f32> {
    const F_LO: f32 = 30.0;
    const F_HI: f32 = 18000.0;
    if hz < F_LO || hz > F_HI {
        return None;
    }
    let t = (hz / F_LO).ln() / (F_HI / F_LO).ln();
    Some(t.clamp(0.0, 1.0))
}

/// Whole-file spectrum summary: `cols` log-spaced columns (values 0..1),
/// averaging magnitude with a musical weighting so the display shows the
/// notes that matter, not just the loudest low bin.
pub fn spectrum_bins(samples: &[f32], rate: u32, cols: usize) -> Vec<f32> {
    // analyse up to 12 seconds spread over the file, 8192-sample windows
    let _ = cols;
    let step = 8192.min(samples.len().max(1));
    let mut mags_sum = vec![0.0f32; 8192 / 2];
    let mut windows = 0usize;
    let mut off = 0usize;
    let mut guard = 0usize;
    while off + step <= samples.len() && windows < 12 && guard < 64 {
        let win = &samples[off..off + step];
        let mags = fft_magnitudes(win);
        for (i, m) in mags.iter().enumerate() {
            mags_sum[i] += *m;
        }
        windows += 1;
        // jump ~10% of the file each time
        off += ((samples.len() - step) / 10).max(step);
        guard += 1;
    }
    if windows == 0 {
        return vec![0.0; cols];
    }
    let bin_hz = rate as f32 / 8192.0;
    // map each display column to a frequency band and average bins within it
    let mut out = vec![0.0f32; cols];
    let f_lo = 30.0f32;
    let f_hi = 18000.0f32.min(bin_hz * (8192.0 / 2.0 - 1.0));
    let ln_lo = f_lo.ln();
    let ln_hi = f_hi.ln();
    for (ci, out_v) in out.iter_mut().enumerate() {
        let t0 = ci as f32 / cols as f32;
        let t1 = (ci + 1) as f32 / cols as f32;
        let f0 = (ln_lo + (ln_hi - ln_lo) * t0).exp();
        let f1 = (ln_lo + (ln_hi - ln_lo) * t1).exp();
        let b0 = (f0 / bin_hz).floor() as usize;
        let b1 = ((f1 / bin_hz).ceil() as usize).min(mags_sum.len());
        if b1 <= b0 {
            continue;
        }
        let n = (b1 - b0) as f32;
        let mean: f32 = mags_sum[b0..b1].iter().sum::<f32>() / n;
        *out_v = mean;
    }
    // normalise into 0..1 with a soft curve
    let maxv = out.iter().cloned().fold(1e-6_f32, f32::max);
    for v in out.iter_mut() {
        *v = (*v / maxv).sqrt().clamp(0.0, 1.0);
    }
    out
}

/// Nearest musical note name (e.g. "A4") for a frequency, plus cents offset
/// from the equal-tempered pitch.
pub fn note_name(freq: f32, reference: f32) -> Option<(&'static str, i32)> {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    if freq <= 0.0 || !freq.is_finite() {
        return None;
    }
    let midi = 69.0 + 12.0 * (freq / reference).log2();
    let n = midi.round();
    let cents = ((midi - n) * 100.0).round() as i32;
    let idx = n.rem_euclid(12.0) as usize;
    let octave = (n / 12.0).floor() as i32 - 1;
    let _ = octave;
    Some((NAMES[idx], cents))
}

/// Iterative radix-2 FFT over real input, returning magnitude bins.
pub fn fft_magnitudes(input: &[f32]) -> Vec<f32> {
    let n = input.len();
    if n == 0 || !n.is_power_of_two() {
        return vec![];
    }
    let mut re: Vec<f32> = input.to_vec();
    let mut im: Vec<f32> = vec![0.0; n];
    // bit-reversal permutation (reverse_bits flips all 64 bits of usize,
    // so shift down to keep only the low `bits` bits reversed)
    let bits = n.trailing_zeros();
    for i in 0..n {
        let rev = (i.reverse_bits() >> (usize::BITS - bits)) as usize;
        if rev > i {
            re.swap(i, rev);
            im.swap(i, rev);
        }
    }
    let mut len = 2usize;
    while len <= n {
        let ang = -2.0 * std::f32::consts::PI / len as f32;
        for start in (0..n).step_by(len) {
            let mut w_re = 1.0f32;
            let mut w_im = 0.0f32;
            let half = len / 2;
            for k in 0..half {
                let i0 = start + k;
                let i1 = i0 + half;
                let tr = re[i1] * w_re - im[i1] * w_im;
                let ti = re[i1] * w_im + im[i1] * w_re;
                re[i1] = re[i0] - tr;
                im[i1] = im[i0] - ti;
                re[i0] += tr;
                im[i0] += ti;
                let (nw_re, nw_im) = (w_re * ang.cos() - w_im * ang.sin(), w_re * ang.sin() + w_im * ang.cos());
                w_re = nw_re;
                w_im = nw_im;
            }
        }
        len <<= 1;
    }
    (0..n / 2)
        .map(|i| (re[i] * re[i] + im[i] * im[i]).sqrt())
        .collect()
}

/// Pitch of the audio near `center` seconds: returns (frequency, confidence 0..1).
pub fn dominant_frequency(
    samples: &[f32],
    rate: u32,
    channels: usize,
    center: f64,
) -> Option<(f32, f32)> {
    const N: usize = 16384;
    let ch = channels.max(1);
    let frames = samples.len() / ch;
    if frames < 512 {
        return None;
    }
    let center_frame = (center * rate as f64) as i64;
    let half = (N / 2) as i64;
    let from = (center_frame - half).clamp(0, frames as i64 - 1) as usize;
    let to = (center_frame + half).clamp((from + 512) as i64, frames as i64) as usize;
    let mut win: Vec<f32> = Vec::with_capacity(2 * (to - from));
    let m = (to - from) as f32;
    for (k, f) in (from..to).enumerate() {
        let t = k as f32 / m;
        let h = 0.5 - 0.5 * (2.0 * std::f32::consts::PI * t).cos();
        win.push(samples[f * ch] * h);
    }
    // zero-pad to the next power of two (N or 2*N)
    let n = if win.len() <= N { N } else { N * 2 };
    win.resize(n, 0.0);
    let rms: f32 = (win.iter().map(|x| x * x).sum::<f32>() / n as f32).sqrt();
    if rms < 5e-4 {
        return None;
    }
    let mags = fft_magnitudes(&win);
    if mags.is_empty() {
        return None;
    }
    let bin_hz = rate as f32 / n as f32;
    let i_lo = (40.0 / bin_hz).max(1.0) as usize;
    let i_hi = ((4200.0 / bin_hz) as usize).min(mags.len() - 2);
    let mut best = i_lo;
    for i in i_lo..=i_hi {
        if mags[i] > mags[best] {
            best = i;
        }
    }
    if best == 0 || best + 1 >= mags.len() {
        return None;
    }
    // parabolic interpolation around the peak bin
    let (y1, y2, y3) = (mags[best - 1], mags[best], mags[best + 1]);
    let denom = y1 - 2.0 * y2 + y3;
    let delta = if denom.abs() > 1e-12 {
        (0.5 * (y1 - y3) / denom).clamp(-0.5, 0.5)
    } else {
        0.0
    };
    let freq = (best as f32 + delta) * bin_hz;
    let peak = y2.max(1e-9);
    let confidence = (peak / (rms * (n as f32).sqrt())).clamp(0.0, 1.0);
    Some((freq, confidence))
}
