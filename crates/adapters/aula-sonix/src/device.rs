//! Sending the F75 Max's live frames, with the command sequence enforced at the transport.

use std::time::{Duration, Instant};

use ps_core::{Error, Result};

use crate::protocol::{self as p, op, Clock};

/// Feature-report transport (report id 0: the report on the wire is `[0x00] + 64 bytes`).
pub trait Io: Send {
    fn set_feature(&mut self, report: &[u8]) -> Result<()>;
    fn get_feature(&mut self, buf: &mut [u8]) -> Result<usize>;
}

impl Io for ps_hid::FeatureChannel {
    fn set_feature(&mut self, report: &[u8]) -> Result<()> {
        ps_hid::FeatureChannel::set_feature(self, report)
    }
    fn get_feature(&mut self, buf: &mut [u8]) -> Result<usize> {
        ps_hid::FeatureChannel::get_feature(self, buf)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Timing {
    /// After each command report, before draining its reply (driver: 7 ms).
    pub after_command: Duration,
    /// Between frame pages (driver: 3 ms).
    pub between_pages: Duration,
    /// After the last frame page (driver: 6 ms).
    pub after_pages: Duration,
    /// After the begin sequence (driver: 200 ms).
    pub after_begin: Duration,
    /// Frame pace (driver: one frame every 50 ms).
    pub frame_interval: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            after_command: Duration::from_millis(7),
            between_pages: Duration::from_millis(3),
            after_pages: Duration::from_millis(6),
            after_begin: Duration::from_millis(200),
            frame_interval: Duration::from_millis(50),
        }
    }
}

impl Timing {
    pub fn instant() -> Self {
        Self { after_command: Duration::ZERO, between_pages: Duration::ZERO, after_pages: Duration::ZERO, after_begin: Duration::ZERO, frame_interval: Duration::ZERO }
    }
}

/// What [`Sonix::frame`] did with a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameResult {
    /// Sent to the keyboard.
    Sent,
    /// The same colours as the last frame sent (resent at most once a second as a keepalive).
    Unchanged,
    /// The previous frame started less than one frame interval ago. Nothing was sent: keep the
    /// frame and offer the newest one again shortly.
    TooSoon,
}

/// What the next report may be. Data pages are accepted only right after the command that
/// announces them, in the announced number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Expect {
    Command,
    Pages(u8),
}

/// A live-lighting session on the F75 Max.
pub struct Sonix<IO: Io> {
    io: IO,
    timing: Timing,
    expect: Expect,
    begun: bool,
    leds: Vec<u8>,
    /// When the last frame sent started: frames are paced start to start, so the frame time
    /// is the interval (or the transaction time, if that is longer), not the two added up.
    last_frame: Option<Instant>,
    last_sent: Vec<[u8; 3]>,
    /// Reused for every frame: no allocation per frame.
    body: Box<[u8; p::FRAME_PAGES as usize * p::LEN]>,
}

impl<IO: Io> Sonix<IO> {
    /// `leds` lists the keyboard's LED indexes, in the order frames carry them.
    pub fn new(io: IO, timing: Timing, leds: Vec<u8>) -> Result<Self> {
        if leds.is_empty() || leds.len() > p::MAX_LEDS {
            return Err(Error::Unsupported(format!("{} LEDs do not fit the live frame", leds.len())));
        }
        Ok(Self { io, timing, expect: Expect::Command, begun: false, leds, last_frame: None, last_sent: Vec::new(), body: Box::new([0; p::FRAME_PAGES as usize * p::LEN]) })
    }

    fn send(&mut self, report: &[u8; p::LEN]) -> Result<()> {
        match self.expect {
            Expect::Command => {
                if report[0] != 0x04 || !p::ALLOWED.contains(&report[1]) {
                    return Err(Error::NotAllowed(report[1]));
                }
                self.expect = match report[1] {
                    op::CLOCK if report[8] == 1 => Expect::Pages(1),
                    op::FRAME if report[8] == p::FRAME_PAGES => Expect::Pages(p::FRAME_PAGES),
                    op::CLOCK | op::FRAME => return Err(Error::NotAllowed(report[1])),
                    _ => Expect::Command,
                };
            }
            Expect::Pages(n) => self.expect = if n > 1 { Expect::Pages(n - 1) } else { Expect::Command },
        }
        let mut buf = [0u8; p::LEN + 1];
        buf[1..].copy_from_slice(report);
        self.io.set_feature(&buf)
    }

    /// A command report: sent, then its reply drained (the driver ignores live replies).
    fn command(&mut self, report: &[u8; p::LEN]) -> Result<()> {
        self.send(report)?;
        sleep(self.timing.after_command);
        let mut reply = [0u8; p::LEN + 1];
        let _ = self.io.get_feature(&mut reply);
        Ok(())
    }

    /// Starts live lighting: 04 18, 04 28 with the clock, 04 02. Also sets the keyboard's clock.
    pub fn begin(&mut self, now: Clock) -> Result<()> {
        self.command(&p::command(op::BEGIN, 0))?;
        self.command(&p::command(op::CLOCK, 1))?;
        self.command(&p::clock_page(now))?;
        self.command(&p::command(op::END, 0))?;
        sleep(self.timing.after_begin);
        self.begun = true;
        Ok(())
    }

    /// Sends one frame; `colors[i]` belongs to `leds[i]` (missing colours are off). An unchanged
    /// frame is resent at most once a second.
    pub fn frame(&mut self, colors: &[[u8; 3]]) -> Result<FrameResult> {
        if !self.begun {
            return Err(Error::Unsupported("live lighting has not begun".into()));
        }
        let since = self.last_frame.map(|t| t.elapsed());
        if since.is_some_and(|e| e < self.timing.frame_interval) {
            return Ok(FrameResult::TooSoon);
        }
        let n = self.leds.len();
        let color = |i: usize| colors.get(i).copied().unwrap_or([0; 3]);
        let keepalive = since.is_some_and(|e| e >= Duration::from_secs(1));
        if self.last_sent.len() == n && (0..n).all(|i| self.last_sent[i] == color(i)) && !keepalive {
            return Ok(FrameResult::Unchanged);
        }
        let started = Instant::now();
        self.body.fill(0);
        for (i, led) in self.leds.iter().enumerate() {
            let [r, g, b] = color(i);
            self.body[4 * i..4 * i + 4].copy_from_slice(&[*led, r, g, b]);
        }
        self.command(&p::command(op::FRAME, p::FRAME_PAGES))?;
        let body = *self.body;
        for (i, page) in body.as_chunks::<{ p::LEN }>().0.iter().enumerate() {
            if i > 0 {
                sleep(self.timing.between_pages);
            }
            self.send(page)?;
        }
        sleep(self.timing.after_pages);
        self.command(&p::command(op::END, 0))?;
        self.last_frame = Some(started);
        self.last_sent.clear();
        self.last_sent.extend((0..n).map(color));
        Ok(FrameResult::Sent)
    }

    pub fn leds(&self) -> &[u8] {
        &self.leds
    }

    pub fn into_io(self) -> IO {
        self.io
    }
}

fn sleep(d: Duration) {
    if !d.is_zero() {
        std::thread::sleep(d);
    }
}

/// Records every report, for tests.
#[derive(Default)]
pub struct Recorder {
    pub sent: Vec<Vec<u8>>,
}

impl Io for Recorder {
    fn set_feature(&mut self, report: &[u8]) -> Result<()> {
        self.sent.push(report.to_vec());
        Ok(())
    }
    fn get_feature(&mut self, buf: &mut [u8]) -> Result<usize> {
        buf.fill(0);
        Ok(buf.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: Clock = Clock { year: 2026, month: 12, day: 18, hour: 12, minute: 0, second: 0, weekday: 5 };

    #[test]
    fn begin_then_one_frame_is_the_reference_sequence() {
        let mut s = Sonix::new(Recorder::default(), Timing::instant(), vec![1, 2, 103]).unwrap();
        s.begin(NOW).unwrap();
        assert_eq!(s.frame(&[[255, 0, 0], [0, 255, 0], [0, 0, 255]]).unwrap(), FrameResult::Sent);
        let r = s.into_io().sent;
        // Every report is report id 0 + 64 bytes.
        assert!(r.iter().all(|x| x.len() == 65 && x[0] == 0));
        let heads: Vec<(u8, u8)> = r.iter().map(|x| (x[1], x[2])).collect();
        assert_eq!(&heads[..4], &[(0x04, 0x18), (0x04, 0x28), (0x00, 0x01), (0x04, 0x02)]);
        assert_eq!(heads[4], (0x04, 0x20));
        assert_eq!(r[4][9], 8, "eight pages announced");
        assert_eq!(&r[5][1..13], &[1, 255, 0, 0, 2, 0, 255, 0, 103, 0, 0, 255]);
        assert_eq!(heads[13], (0x04, 0x02));
        assert_eq!(r.len(), 14);
    }

    #[test]
    fn unchanged_frames_are_not_resent_within_a_second() {
        let mut s = Sonix::new(Recorder::default(), Timing::instant(), vec![1]).unwrap();
        s.begin(NOW).unwrap();
        assert_eq!(s.frame(&[[1, 2, 3]]).unwrap(), FrameResult::Sent);
        assert_eq!(s.frame(&[[1, 2, 3]]).unwrap(), FrameResult::Unchanged);
        assert_eq!(s.frame(&[[1, 2, 4]]).unwrap(), FrameResult::Sent);
    }

    #[test]
    fn stored_settings_commands_and_stray_pages_are_refused() {
        let mut s = Sonix::new(Recorder::default(), Timing::instant(), vec![1]).unwrap();
        for stored in [0x13, 0x23, 0xF0, 0x11, 0x19] {
            assert!(matches!(s.send(&p::command(stored, 1)), Err(Error::NotAllowed(_))));
        }
        // A frame command must announce exactly 8 pages, the clock exactly one.
        assert!(s.send(&p::command(op::FRAME, 9)).is_err());
        assert!(s.send(&p::command(op::CLOCK, 9)).is_err());
        // A data page without a command before it is read as a command and refused.
        let mut page = [0u8; p::LEN];
        page[0] = 0x0B;
        assert!(s.send(&page).is_err());
        assert!(s.into_io().sent.is_empty(), "nothing reached the keyboard");
    }

    #[test]
    fn frames_need_the_begin_sequence_first() {
        let mut s = Sonix::new(Recorder::default(), Timing::instant(), vec![1]).unwrap();
        assert!(s.frame(&[[1, 1, 1]]).is_err());
    }

    #[test]
    fn a_frame_offered_too_soon_is_reported_as_such_not_as_unchanged() {
        let t = Timing { frame_interval: Duration::from_millis(40), ..Timing::instant() };
        let mut s = Sonix::new(Recorder::default(), t, vec![1]).unwrap();
        s.begin(NOW).unwrap();
        assert_eq!(s.frame(&[[9, 9, 9]]).unwrap(), FrameResult::Sent);
        // A new colour within the interval: not sent, and not mistaken for "unchanged".
        assert_eq!(s.frame(&[[1, 1, 1]]).unwrap(), FrameResult::TooSoon);
        std::thread::sleep(Duration::from_millis(45));
        assert_eq!(s.frame(&[[1, 1, 1]]).unwrap(), FrameResult::Sent);
    }

    #[test]
    fn frames_are_paced_from_the_start_of_the_previous_frame() {
        // A 30 ms transaction with a 40 ms interval: the next frame is due 40 ms after the last
        // one started (10 ms after it ended), not 40 ms after it ended.
        let t = Timing { after_pages: Duration::from_millis(30), frame_interval: Duration::from_millis(40), ..Timing::instant() };
        let mut s = Sonix::new(Recorder::default(), t, vec![1]).unwrap();
        s.begin(NOW).unwrap();
        assert_eq!(s.frame(&[[9, 9, 9]]).unwrap(), FrameResult::Sent);
        std::thread::sleep(Duration::from_millis(15));
        assert_eq!(s.frame(&[[1, 1, 1]]).unwrap(), FrameResult::Sent);
    }
}
