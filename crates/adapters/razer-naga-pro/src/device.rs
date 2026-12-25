//! Allow-listed I/O with a Naga Pro: transactions with status checks, a frame limiter and
//! deduplication. Only volatile lighting commands and read-only queries pass.

use std::time::{Duration, Instant};

use ps_core::{Error, Result};

use crate::protocol::{self as p, Command, Status, LEDS, REPORT_LEN};

/// Feature-report transport (the HID channel, or a simulated mouse in tests).
pub trait Io: Send {
    fn set_feature(&mut self, report: &[u8]) -> Result<()>;
    /// `buf[0]` holds the report id on entry.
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
    /// Wait between sending a command and reading its reply.
    pub reply_wait: Duration,
    /// Minimum time between two live frames.
    pub frame_interval: Duration,
    /// An unchanged frame is re-sent after this long (keeps the mouse in step if it reset).
    pub keepalive: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Self { reply_wait: Duration::from_micros(800), frame_interval: Duration::from_millis(p::FRAME_INTERVAL_MS), keepalive: Duration::from_secs(1) }
    }
}

impl Timing {
    pub fn instant() -> Self {
        Self { reply_wait: Duration::ZERO, frame_interval: Duration::ZERO, keepalive: Duration::from_secs(1) }
    }
}

pub struct Naga<IO: Io> {
    io: IO,
    timing: Timing,
    live: bool,
    last_frame: Option<([[u8; 3]; LEDS], Instant)>,
    /// Commands sent (for status lines and tests).
    pub sent: u64,
    /// Replies that said the mouse was still busy (it then took the command on a re-read).
    pub busy: u64,
}

/// What a frame call did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameResult {
    Sent,
    /// Same colours as the last frame, sent recently: nothing sent.
    Unchanged,
    /// Too soon after the previous frame: try again later.
    TooSoon,
}

impl<IO: Io> Naga<IO> {
    pub fn new(io: IO, timing: Timing) -> Self {
        Self { io, timing, live: false, last_frame: None, sent: 0, busy: 0 }
    }

    /// Minimum time between two frames (see `protocol::FRAME_INTERVAL_MS`).
    pub fn set_frame_interval(&mut self, d: Duration) {
        self.timing.frame_interval = d;
    }

    pub fn into_io(self) -> IO {
        self.io
    }

    /// One transaction: allow-list check, send, read the reply, verify status and echo.
    pub fn transact(&mut self, c: &Command) -> Result<Vec<u8>> {
        if !c.allowed() {
            return Err(Error::NotAllowed(c.id));
        }
        let report = c.encode(p::TRANSACTION_ID);
        let mut out = Vec::with_capacity(REPORT_LEN + 1);
        out.push(0); // report id 0
        out.extend_from_slice(&report);
        self.io.set_feature(&out)?;
        self.sent += 1;
        for attempt in 0..5 {
            if !self.timing.reply_wait.is_zero() {
                std::thread::sleep(self.timing.reply_wait * (attempt + 1));
            }
            let mut buf = [0u8; REPORT_LEN + 1];
            let n = self.io.get_feature(&mut buf)?;
            let Some(r) = p::decode(&buf[1..n.max(1)]) else {
                return Err(Error::Reply(format!("short reply ({n} bytes)")));
            };
            match r.status {
                Status::Busy => {
                    self.busy += 1;
                    continue;
                }
                Status::Ok if r.class == c.class && r.id == c.id => return Ok(r.args),
                Status::Ok => return Err(Error::Reply(format!("reply for {:02X}/{:02X}, expected {:02X}/{:02X}", r.class, r.id, c.class, c.id))),
                Status::Timeout => return Err(Error::NotResponding(format!("the mouse {}", ps_core::OFFLINE))),
                s => return Err(Error::Reply(format!("mouse answered {s:?} to {:02X}/{:02X}", c.class, c.id))),
            }
        }
        Err(Error::Reply("mouse stayed busy".into()))
    }

    /// Read-only identity check: the firmware version query must answer.
    pub fn firmware(&mut self) -> Result<String> {
        let a = self.transact(&p::get_firmware())?;
        Ok(format!("v{}.{:02}", a[0], a[1]))
    }

    /// The unit's serial number, where it has one.
    pub fn serial(&mut self) -> Option<String> {
        p::parse_serial(&self.transact(&p::get_serial()).ok()?)
    }

    /// Stored brightness 0–255 (read-only).
    pub fn brightness(&mut self) -> Result<u8> {
        Ok(self.transact(&p::get_brightness())?[2])
    }

    /// Battery percentage and charging (read-only; wireless use).
    pub fn battery(&mut self) -> Result<(u8, bool)> {
        let level = self.transact(&p::get_battery())?[1];
        let charging = self.transact(&p::get_charging())?[1] != 0;
        Ok(((level as u32 * 100 / 255) as u8, charging))
    }

    /// Enters custom-frame mode once (volatile: the mouse forgets it at power off).
    pub fn enter_live(&mut self) -> Result<()> {
        if !self.live {
            self.transact(&p::custom_frame_mode())?;
            self.live = true;
            self.last_frame = None;
        }
        Ok(())
    }

    pub fn is_live(&self) -> bool {
        self.live
    }

    /// Sends a frame (wheel, logo, side) when it differs from the last one or the keepalive is
    /// due, and never faster than the frame interval.
    pub fn frame(&mut self, colors: [[u8; 3]; LEDS]) -> Result<FrameResult> {
        if !self.live {
            self.enter_live()?;
        }
        let now = Instant::now();
        if let Some((last, at)) = self.last_frame {
            let age = now.duration_since(at);
            if age < self.timing.frame_interval {
                return Ok(FrameResult::TooSoon);
            }
            if last == colors && age < self.timing.keepalive {
                return Ok(FrameResult::Unchanged);
            }
        }
        match self.transact(&p::frame(&colors)) {
            Ok(_) => {
                self.last_frame = Some((colors, now));
                Ok(FrameResult::Sent)
            }
            Err(e) => {
                // Next frame starts again with the mode switch.
                self.live = false;
                Err(e)
            }
        }
    }
}
