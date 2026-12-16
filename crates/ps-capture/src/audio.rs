//! Loudness of what the computer plays, for Audio Meter layers.
//!
//! On Windows this is a **WASAPI loopback** stream on the default playback device (the documented
//! way to read the mixed output, `AUDCLNT_STREAMFLAGS_LOOPBACK`). Every packet is reduced to one
//! RMS value at once; samples are never kept, stored, sent anywhere or passed to the user
//! interface. Only one smoothed number leaves this module.
//!
//! The meter runs on demand: [`AudioMeter::level`] starts the capture thread, which stops by
//! itself two seconds after the last request (no Audio Meter layer shown → no capture at all).

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[cfg_attr(not(windows), allow(dead_code))]
const LINGER: Duration = Duration::from_secs(2);
/// Envelope: fast rise, slower fall (seconds), so beats read as pulses.
const ATTACK: f32 = 0.025;
const RELEASE: f32 = 0.15;
/// dBFS shown as silence (0) and full scale (1).
const DB_FLOOR: f32 = -60.0;

/// Maps an RMS amplitude (0..1 full scale) to loudness 0..1 on a dB scale.
pub fn loudness(rms: f32) -> f32 {
    if rms.is_nan() || rms <= 0.0 {
        return 0.0;
    }
    ((20.0 * rms.log10() - DB_FLOOR) / -DB_FLOOR).clamp(0.0, 1.0)
}

/// Envelope follower step: `prev` towards `target` over `dt` seconds.
pub fn follow(prev: f32, target: f32, dt: f32) -> f32 {
    let tau = if target > prev { ATTACK } else { RELEASE };
    let k = 1.0 - (-dt.max(0.0) / tau).exp();
    prev + (target - prev) * k
}

/// State shared with the capture thread.
struct Shared {
    level: AtomicU32,
    wanted: Mutex<Instant>,
    running: AtomicBool,
    error: Mutex<Option<String>>,
}

/// One process-wide meter.
pub struct AudioMeter {
    shared: Arc<Shared>,
}

impl Default for AudioMeter {
    fn default() -> Self {
        Self { shared: Arc::new(Shared { level: AtomicU32::new(0), wanted: Mutex::new(Instant::now()), running: AtomicBool::new(false), error: Mutex::new(None) }) }
    }
}

impl AudioMeter {
    /// Current smoothed loudness 0..1; starts or keeps the capture running.
    pub fn level(&self) -> f32 {
        if let Ok(mut w) = self.shared.wanted.lock() {
            *w = Instant::now();
        }
        if !self.shared.running.swap(true, Ordering::AcqRel) {
            let sh = self.shared.clone();
            let spawned = std::thread::Builder::new().name("audio-meter".into()).spawn(move || {
                let r = run(&sh);
                if let Ok(mut e) = sh.error.lock() {
                    *e = r.err();
                }
                sh.level.store(0f32.to_bits(), Ordering::Relaxed);
                sh.running.store(false, Ordering::Release);
            });
            if spawned.is_err() {
                self.shared.running.store(false, Ordering::Release);
            }
        }
        f32::from_bits(self.shared.level.load(Ordering::Relaxed))
    }

    /// Why the last capture attempt ended, if it failed.
    pub fn error(&self) -> Option<String> {
        self.shared.error.lock().ok().and_then(|e| e.clone())
    }

    pub fn running(&self) -> bool {
        self.shared.running.load(Ordering::Acquire)
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
fn wanted(sh: &Shared) -> bool {
    sh.wanted.lock().map(|w| w.elapsed() < LINGER).unwrap_or(false)
}

#[cfg(windows)]
fn run(sh: &Shared) -> Result<(), String> {
    use windows::Win32::Media::Audio::*;
    use windows::Win32::System::Com::*;

    fn e(what: &'static str) -> impl Fn(windows::core::Error) -> String { move |err| format!("{what}: {err}") }
    // SAFETY: COM calls on this thread only; buffers are read inside GetBuffer/ReleaseBuffer and
    // the mix format is freed once.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(e("audio devices"))?;
        let dev = en.GetDefaultAudioEndpoint(eRender, eConsole).map_err(e("default playback device"))?;
        let client: IAudioClient = dev.Activate(CLSCTX_ALL, None).map_err(e("audio client"))?;
        let fmt = client.GetMixFormat().map_err(e("mix format"))?;
        let (channels, bits, tag) = ((*fmt).nChannels.max(1) as usize, (*fmt).wBitsPerSample, (*fmt).wFormatTag);
        let init = client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 200_000, 0, fmt, None);
        CoTaskMemFree(Some(fmt as *const _));
        init.map_err(e("loopback stream"))?;
        let cap: IAudioCaptureClient = client.GetService().map_err(e("capture service"))?;
        client.Start().map_err(e("start"))?;
        // Shared-mode mix formats are 32-bit float (WAVE_FORMAT_IEEE_FLOAT or EXTENSIBLE); 16-bit
        // integer is handled too, anything else reads as silence.
        let float = bits == 32 && (tag == 3 || tag == 0xFFFE);
        let int16 = bits == 16;
        let mut env = 0.0f32;
        let mut last = Instant::now();
        while wanted(sh) {
            std::thread::sleep(Duration::from_millis(10));
            let mut sum = 0.0f64;
            let mut count = 0usize;
            let mut n = cap.GetNextPacketSize().map_err(e("packet size"))?;
            while n > 0 {
                let mut data: *mut u8 = std::ptr::null_mut();
                let mut frames = 0u32;
                let mut flags = 0u32;
                cap.GetBuffer(&mut data, &mut frames, &mut flags, None, None).map_err(e("buffer"))?;
                let samples = frames as usize * channels;
                let silent = flags & (AUDCLNT_BUFFERFLAGS_SILENT.0 as u32) != 0;
                if !silent && !data.is_null() {
                    if float {
                        for v in std::slice::from_raw_parts(data as *const f32, samples) {
                            sum += f64::from(*v) * f64::from(*v);
                        }
                    } else if int16 {
                        for v in std::slice::from_raw_parts(data as *const i16, samples) {
                            let x = f64::from(*v) / 32768.0;
                            sum += x * x;
                        }
                    }
                }
                count += samples;
                cap.ReleaseBuffer(frames).map_err(e("release"))?;
                n = cap.GetNextPacketSize().map_err(e("packet size"))?;
            }
            // No packets: nothing is playing (loopback delivers no data during silence).
            let rms = if count > 0 { (sum / count as f64).sqrt() as f32 } else { 0.0 };
            let dt = last.elapsed().as_secs_f32();
            last = Instant::now();
            env = follow(env, loudness(rms), dt);
            sh.level.store(env.to_bits(), Ordering::Relaxed);
        }
        let _ = client.Stop();
        CoUninitialize();
    }
    Ok(())
}

#[cfg(not(windows))]
fn run(_: &Shared) -> Result<(), String> {
    Err("audio-reactive effects are not available on Linux yet (Linux support is a beta); they need PipeWire or PulseAudio capture, which is planned".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loudness_is_a_db_scale() {
        assert_eq!(loudness(0.0), 0.0);
        assert_eq!(loudness(f32::NAN), 0.0);
        assert!((loudness(1.0) - 1.0).abs() < 1e-6);
        assert!((loudness(0.001) - 0.0).abs() < 1e-6, "-60 dBFS is silence");
        assert!((loudness(0.0316) - 0.5).abs() < 0.01, "-30 dBFS is half");
    }

    #[test]
    fn envelope_rises_fast_and_falls_slowly() {
        let up = follow(0.0, 1.0, 0.05);
        let down = follow(1.0, 0.0, 0.05);
        assert!(up > 0.8, "{up}");
        // 150 ms release: after 50 ms about 72 % remains, far more than the rise leaves behind.
        assert!(down > 0.65 && down > 1.0 - up + 0.5, "{down}");
        assert_eq!(follow(0.3, 0.3, 1.0), 0.3);
    }
}
