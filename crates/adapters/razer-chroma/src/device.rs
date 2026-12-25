//! Allow-listed I/O with a Razer mouse or mousepad: transactions with status checks, frame
//! splitting into rows, a frame limiter and duplicate-frame elimination.

use std::time::{Duration, Instant};

use ps_core::{Error, Result};
use ps_devices::{RazerFrame, RazerParams, parse_hex};

use crate::protocol::{self as p, Command, Group, MAX_ROW_LEDS, REPORT_LEN, Status};

/// Feature-report transport (the HID channel, or a simulated device in tests).
pub trait Io: Send {
    fn set_feature(&mut self, report: &[u8]) -> Result<()>;
    /// `buf[0]` holds the report id on entry.
    fn get_feature(&mut self, buf: &mut [u8]) -> Result<usize>;
}

impl Io for Box<dyn Io> {
    fn set_feature(&mut self, report: &[u8]) -> Result<()> {
        (**self).set_feature(report)
    }
    fn get_feature(&mut self, buf: &mut [u8]) -> Result<usize> {
        (**self).get_feature(buf)
    }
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
    pub reply_wait: Duration,
    pub frame_interval: Duration,
    /// An unchanged frame is re-sent after this long (keeps the device in step after a reset).
    pub keepalive: Duration,
}

impl Timing {
    pub fn for_params(r: &RazerParams, connection: ps_core::Connection) -> Self {
        let wired = connection == ps_core::Connection::Wired;
        let reply_us = r.reply_wait_us.unwrap_or(if wired { 800 } else { 31_000 });
        let frame_ms = r.frame_ms.map(u64::from).unwrap_or(if wired { 33 } else { 46 });
        Self { reply_wait: Duration::from_micros(reply_us.into()), frame_interval: Duration::from_millis(frame_ms), keepalive: Duration::from_secs(1) }
    }

    pub fn instant() -> Self {
        Self { reply_wait: Duration::ZERO, frame_interval: Duration::ZERO, keepalive: Duration::from_secs(1) }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameResult {
    Sent,
    Unchanged,
    TooSoon,
}

pub struct Razer<IO: Io> {
    io: IO,
    params: RazerParams,
    tid: u8,
    timing: Timing,
    live: bool,
    last: Option<(Vec<[u8; 3]>, Instant)>,
    pub sent: u64,
    pub busy: u64,
}

impl<IO: Io> Razer<IO> {
    pub fn new(io: IO, params: RazerParams, timing: Timing) -> Self {
        let tid = parse_hex(&params.transaction_id).unwrap_or(0x1F);
        Self { io, params, tid, timing, live: false, last: None, sent: 0, busy: 0 }
    }

    pub fn into_io(self) -> IO {
        self.io
    }

    pub fn params(&self) -> &RazerParams {
        &self.params
    }

    /// Number of LED slots in a frame.
    pub fn leds(&self) -> usize {
        usize::from(self.params.rows) * usize::from(self.params.cols)
    }

    fn tid_for(&self, g: Group) -> u8 {
        self.params.tid_overrides.get(g.key()).and_then(|t| parse_hex(t)).unwrap_or(self.tid)
    }

    pub fn transact(&mut self, c: &Command) -> Result<Vec<u8>> {
        if !c.allowed() {
            return Err(Error::NotAllowed(c.id));
        }
        let tid = self.tid_for(c.group);
        let report = c.encode(tid);
        let mut out = Vec::with_capacity(REPORT_LEN + 1);
        out.push(0);
        out.extend_from_slice(&report);
        self.io.set_feature(&out)?;
        self.sent += 1;
        for attempt in 0..5u32 {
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
                Status::Timeout => return Err(Error::NotResponding(format!("the device {}", ps_core::OFFLINE))),
                s => return Err(Error::Reply(format!("device answered {s:?} to {:02X}/{:02X}", c.class, c.id))),
            }
        }
        Err(Error::Reply("device stayed busy".into()))
    }

    /// Read-only identity check. When the sources disagree on the transaction id, the second
    /// one is tried too (a read cannot change anything) and kept if it answers.
    pub fn firmware(&mut self) -> Result<String> {
        match self.transact(&p::get_firmware()) {
            Ok(a) => Ok(format!("v{}.{:02}", a[0], a[1])),
            Err(e) => {
                let Some(alt) = self.params.alt_transaction_id.as_deref().and_then(parse_hex) else { return Err(e) };
                let keep = self.tid;
                self.tid = alt;
                match self.transact(&p::get_firmware()) {
                    Ok(a) => Ok(format!("v{}.{:02}", a[0], a[1])),
                    Err(_) => {
                        self.tid = keep;
                        Err(e)
                    }
                }
            }
        }
    }

    /// The unit's serial number, where it has one.
    pub fn serial(&mut self) -> Option<String> {
        p::parse_serial(&self.transact(&p::get_serial()).ok()?)
    }

    /// The transaction id in use (after the identity check).
    pub fn transaction_id(&self) -> u8 {
        self.tid
    }

    /// Battery percentage and charging state (devices that report them).
    pub fn battery(&mut self) -> Result<(u8, bool)> {
        let level = self.transact(&p::get_battery())?;
        let charging = self.transact(&p::get_charging())?;
        Ok(((u16::from(level[1]) * 100 / 255) as u8, charging[1] == 1))
    }

    pub fn dpi(&mut self) -> Result<(u16, u16)> {
        let a = self.transact(&p::get_dpi())?;
        p::parse_dpi(&a).ok_or_else(|| Error::Reply("DPI reply was empty".into()))
    }

    /// Sets the DPI. Only on an explicit user action; validated against the sensor's range.
    pub fn set_dpi(&mut self, x: u16, y: u16) -> Result<()> {
        let max = self.params.max_dpi.min(u32::from(u16::MAX)) as u16;
        if max == 0 {
            return Err(Error::Unsupported("DPI is not controlled on this device".into()));
        }
        if !(100..=max).contains(&x) || !(100..=max).contains(&y) {
            return Err(Error::Unsupported(format!("DPI must be between 100 and {max}")));
        }
        self.transact(&p::set_dpi(x, y)).map(|_| ())
    }

    pub fn polling(&mut self) -> Result<u32> {
        if self.params.hyperpolling {
            let a = self.transact(&p::get_hyperpolling())?;
            p::hyper_hz(a[1]).or_else(|| p::hyper_hz(a[0])).ok_or_else(|| Error::Reply(format!("unknown polling code {:02X}", a[1])))
        } else {
            let a = self.transact(&p::get_polling())?;
            p::poll_hz(a[0]).ok_or_else(|| Error::Reply(format!("unknown polling code {:02X}", a[0])))
        }
    }

    /// Sets the polling rate. Only rates listed for this device are accepted.
    pub fn set_polling(&mut self, hz: u32) -> Result<()> {
        if !self.params.polling.contains(&hz) {
            return Err(Error::Unsupported(format!("{hz} Hz is not offered on this device")));
        }
        if self.params.hyperpolling {
            let code = p::hyper_code(hz).ok_or_else(|| Error::Unsupported(format!("{hz} Hz")))?;
            self.transact(&p::set_hyperpolling(0, code))?;
            self.transact(&p::set_hyperpolling(1, code)).map(|_| ())
        } else {
            let code = p::poll_code(hz).ok_or_else(|| Error::Unsupported(format!("{hz} Hz")))?;
            self.transact(&p::set_polling(code)).map(|_| ())
        }
    }

    /// Sends one frame (`colors` has one entry per LED slot, row by row). Rate-limited; an
    /// unchanged frame is skipped unless the keep-alive is due. The mode switch to the volatile
    /// custom frame is sent once, after the first frame.
    pub fn frame(&mut self, colors: &[[u8; 3]]) -> Result<FrameResult> {
        if self.params.frame == RazerFrame::None {
            return Err(Error::Unsupported("this device has no software-controlled lighting".into()));
        }
        let leds = self.leds();
        let mut c = colors.to_vec();
        c.resize(leds, [0, 0, 0]);
        let now = Instant::now();
        if let Some((prev, at)) = &self.last {
            let age = now.duration_since(*at);
            if age < self.timing.frame_interval {
                return Ok(FrameResult::TooSoon);
            }
            if *prev == c && self.live && age < self.timing.keepalive {
                return Ok(FrameResult::Unchanged);
            }
        }
        if self.params.frame == RazerFrame::PerLed {
            let ids = self.led_ids();
            if !self.live {
                for id in &ids {
                    self.transact(&p::led_on(*id))?;
                    self.transact(&p::led_static(*id))?;
                }
            }
            for (i, id) in ids.iter().enumerate() {
                // Only LEDs whose colour changed (and all of them on the first frame and the keep-alive).
                let changed = self.last.as_ref().is_none_or(|(prev, at)| prev.get(i) != c.get(i) || now.duration_since(*at) >= self.timing.keepalive);
                if changed || !self.live {
                    self.transact(&p::led_rgb(*id, c[i]))?;
                }
            }
            self.live = true;
            self.last = Some((c, now));
            return Ok(FrameResult::Sent);
        }
        let cols = usize::from(self.params.cols);
        for row in 0..usize::from(self.params.rows) {
            let line = &c[row * cols..(row + 1) * cols];
            for (chunk_i, chunk) in line.chunks(MAX_ROW_LEDS).enumerate() {
                let first = (chunk_i * MAX_ROW_LEDS) as u8;
                let cmd = match self.params.frame {
                    RazerFrame::Extended => p::extended_row(row as u8, first, chunk),
                    RazerFrame::Standard => p::standard_row(row as u8, first, chunk),
                    RazerFrame::StandardOneRow => p::one_row(first, chunk),
                    RazerFrame::None | RazerFrame::PerLed => unreachable!(),
                };
                self.transact(&cmd)?;
            }
        }
        if !self.live {
            let mode = match self.params.frame {
                RazerFrame::Extended => p::extended_custom_mode(),
                _ => p::standard_custom_mode(),
            };
            self.transact(&mode)?;
            self.live = true;
        }
        self.last = Some((c, now));
        Ok(FrameResult::Sent)
    }

    /// The LED ids of a `per_led` device, in frame order.
    fn led_ids(&self) -> Vec<u8> {
        self.params.led_ids.iter().filter_map(|s| u8::from_str_radix(s.trim_start_matches("0x").trim_start_matches("0X"), 16).ok()).collect()
    }

    /// Forget the live state (after a reconnect the mode switch is sent again).
    pub fn reset(&mut self) {
        self.live = false;
        self.last = None;
    }
}
