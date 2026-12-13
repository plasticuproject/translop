// Probe: play a 0.35 s 440 Hz sine through libpulse-simple, loaded at
// runtime (dlopen) so no system headers are needed to build.
use libloading::Library;

const PA_SAMPLE_FLOAT32LE: i32 = 3;
const PA_STREAM_PLAYBACK: i32 = 1;

#[repr(C)]
#[derive(Clone, Copy)]
struct PaSampleSpec {
    format: i32,
    rate: u32,
    channels: u8,
}

type PaSimpleNewFn = unsafe extern "C" fn(
    server: *const u8,
    client_name: *const u8,
    dir: i32,
    dev: *const u8,
    stream_name: *const u8,
    spec: *const PaSampleSpec,
    channel_map: *const u8,
    buffer_attr: *const u8,
    error: *mut i32,
) -> *mut u8;

type PaSimpleWriteFn =
    unsafe extern "C" fn(s: *mut u8, data: *const u8, bytes: usize, error: *mut i32) -> i32;
type PaSimpleOpFn = unsafe extern "C" fn(s: *mut u8, error: *mut i32) -> i32;
type PaSimpleFreeFn = unsafe extern "C" fn(s: *mut u8);

fn main() {
    let lib = unsafe { Library::new("libpulse-simple.so.0") };
    let lib = match lib {
        Ok(l) => l,
        Err(e) => {
            println!("AUDIO_FAIL dlopen: {e}");
            std::process::exit(1);
        }
    };

    unsafe {
        let new_fn: Result<libloading::Symbol<PaSimpleNewFn>, _> = lib.get(b"pa_simple_new");
        let new_fn = match new_fn {
            Ok(f) => f,
            Err(e) => {
                println!("AUDIO_FAIL symbol pa_simple_new_with_proplist: {e}");
                std::process::exit(1);
            }
        };
        let write_fn: libloading::Symbol<PaSimpleWriteFn> = lib.get(b"pa_simple_write").unwrap();
        let drain_fn: libloading::Symbol<PaSimpleOpFn> = lib.get(b"pa_simple_drain").unwrap();
        let free_fn: libloading::Symbol<PaSimpleFreeFn> = lib.get(b"pa_simple_free").unwrap();

        let spec = PaSampleSpec {
            format: PA_SAMPLE_FLOAT32LE,
            rate: 44100,
            channels: 2,
        };
        let mut err: i32 = 0;
        let s: *mut u8 = new_fn(
            std::ptr::null(),
            b"transcribe-probe\0".as_ptr(),
            PA_STREAM_PLAYBACK,
            std::ptr::null(),
            std::ptr::null(),
            &spec,
            std::ptr::null(),
            std::ptr::null(),
            &mut err,
        );
        if s.is_null() {
            println!("AUDIO_FAIL pa_simple_new err={err}");
            std::process::exit(1);
        }

        let rate = 44100usize;
        let secs = 0.35f64;
        let n = rate * 2 * secs as usize;
        let mut data = Vec::with_capacity(n);
        for i in 0..(rate * secs as usize) {
            let t = i as f64 / rate as f64;
            let v = (2.0 * std::f64::consts::PI * 440.0 * t).sin() as f32 * 0.25;
            data.push(v);
            data.push(v);
        }
        let w = write_fn(
            s,
            data.as_ptr() as *const u8,
            data.len() * 4,
            &mut err,
        );
        let d = drain_fn(s, &mut err);
        free_fn(s);
        if w == 0 && d == 0 {
            println!("AUDIO_OK played {} frames", rate * secs as usize);
        } else {
            println!("AUDIO_FAIL write={w} drain={d} err={err}");
            std::process::exit(1);
        }
    }
}
