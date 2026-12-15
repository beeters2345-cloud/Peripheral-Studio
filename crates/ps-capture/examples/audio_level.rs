//! Prints the audio meter's loudness for a few seconds (local only, nothing is recorded).
fn main() {
    let m = ps_capture::audio::AudioMeter::default();
    let t = std::time::Instant::now();
    let mut peak = 0.0f32;
    while t.elapsed().as_secs_f32() < 6.0 {
        let l = m.level();
        peak = peak.max(l);
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    println!("running={} peak loudness={peak:.2} error={:?}", m.running(), m.error());
}
