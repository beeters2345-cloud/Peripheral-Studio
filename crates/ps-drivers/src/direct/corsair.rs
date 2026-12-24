//! Corsair: the older `07` command set, Bragi (`08`), and Void headsets.
//! Facts: OpenRGB (CorsairPeripheralController, CorsairPeripheralV2Controller,
//! CorsairVoidController), ckb-next and SignalRGB's plugins.

use std::time::{Duration, Instant};

use ps_core::{Connection, Error, Result};
use ps_devices::{Definition, DirectParams};

use super::{ANY, Guard, Px, Rule, Wire, out};

const LEGACY: &[Rule] = &[
    // Special keys and lighting under software (02) or device (01) control.
    out(65, &[0, 0x07, 0x04, ANY, 0, 0]),
    out(65, &[0, 0x07, 0x05, ANY, 0]),
    // Which keys still type while software control is on (volatile).
    out(65, &[0, 0x07, 0x40, ANY, 0]),
    // Colours.
    out(65, &[0, 0x7F, ANY, ANY, 0]),
    out(65, &[0, 0x07, 0x28, ANY, 0x03, ANY]),
    out(65, &[0, 0x07, 0x22, ANY]),
    out(65, &[0, 0x07, 0x25, 0, 0]),
    // Read: firmware, device type and key layout.
    out(65, &[0, 0x0E, 0x01, 0, 0]),
];

const SOFTWARE: u8 = 2;
const DEVICE: u8 = 1;

fn lighting(io: &mut Guard, who: u8, kind: u8) -> Result<()> {
    io.write(65, &[0, 0x07, 0x05, who, 0, kind])
}

/// Key codes with no key on ANSI and ISO boards; the rest are listed so they keep typing.
const NO_KEY_ANSI: [u8; 12] = [0x31, 0x3F, 0x41, 0x42, 0x51, 0x53, 0x55, 0x6F, 0x7E, 0x7F, 0x80, 0x81];
const NO_KEY_ISO: [u8; 12] = [0x3F, 0x41, 0x42, 0x50, 0x53, 0x55, 0x6F, 0x78, 0x7E, 0x7F, 0x80, 0x81];

/// Newer boards need special-key control and the typing map when software takes the lighting.
fn take_keyboard(io: &mut Guard, special: bool) -> Result<()> {
    if special {
        io.write(65, &[0, 0x07, 0x04, SOFTWARE])?;
    }
    lighting(io, SOFTWARE, 3)?;
    if !special {
        return Ok(());
    }
    // Layout byte of the firmware reply: 0 ANSI, 1 ISO. Asking first keeps every key typing.
    io.write(65, &[0, 0x0E, 0x01])?;
    let mut iso = false;
    for _ in 0..4 {
        match io.read(50)? {
            Some(r) if r.len() > 0x17 && r[0] == 0x0E && r[0x14] == 0xC0 => {
                iso = r[0x17] == 1;
                break;
            }
            Some(_) => {}
            None => break,
        }
    }
    io.write(65, &[0, 0x07, 0x05, 0x08, 0, 0x01])?;
    let skip = if iso { NO_KEY_ISO } else { NO_KEY_ANSI };
    let ids: Vec<u8> = (0..=0x83).filter(|i| !skip.contains(i)).collect();
    for chunk in ids.chunks(30) {
        let mut r = vec![0, 0x07, 0x40, 0x1E, 0];
        for id in chunk {
            r.extend([*id, 0xC0]);
        }
        io.write(65, &r)?;
    }
    Ok(())
}

fn give_back_keyboard(io: &mut Guard, special: bool) -> Result<()> {
    if special {
        io.write(65, &[0, 0x07, 0x04, DEVICE])?;
    }
    lighting(io, DEVICE, 3)
}

/// Per-key boards: three colour planes, each in three data packets and a commit.
/// Options: `special` (1 for boards with the typing map), `tail` (bytes in the third packet).
pub struct LegacyKeyboard {
    special: bool,
    tail: usize,
}

impl LegacyKeyboard {
    pub fn new(p: &DirectParams) -> Self {
        Self { special: p.opt("special", 0) != 0, tail: p.opt("tail", 24).clamp(24, 48) as usize }
    }
}

impl Wire for LegacyKeyboard {
    fn rules(&self) -> &'static [Rule] {
        LEGACY
    }
    fn begin(&mut self, io: &mut Guard) -> Result<()> {
        take_keyboard(io, self.special)
    }
    fn frame(&mut self, io: &mut Guard, c: &[Px]) -> Result<()> {
        for ch in 0..3 {
            let mut plane = [0u8; 168];
            for (p, px) in plane.iter_mut().zip(c) {
                *p = px[ch];
            }
            for (n, len) in [60, 60, self.tail].into_iter().enumerate() {
                let mut r = vec![0, 0x7F, n as u8 + 1, len as u8, 0];
                r.extend(&plane[n * 60..n * 60 + len]);
                io.write(65, &r)?;
            }
            io.write(65, &[0, 0x07, 0x28, ch as u8 + 1, 0x03, if ch == 2 { 2 } else { 1 }])?;
        }
        Ok(())
    }
    fn release(&mut self, io: &mut Guard) -> Result<()> {
        give_back_keyboard(io, self.special)
    }
}

/// K55 RGB: three areas in one packet.
#[derive(Default)]
pub struct K55 {}

impl Wire for K55 {
    fn rules(&self) -> &'static [Rule] {
        LEGACY
    }
    fn begin(&mut self, io: &mut Guard) -> Result<()> {
        take_keyboard(io, true)
    }
    fn frame(&mut self, io: &mut Guard, c: &[Px]) -> Result<()> {
        let mut r = vec![0, 0x07, 0x25, 0, 0];
        r.extend(c.iter().take(3).flatten());
        io.write(65, &r)
    }
    fn release(&mut self, io: &mut Guard) -> Result<()> {
        give_back_keyboard(io, true)
    }
}

/// Mice: records of zone id and colour. LED numbers are the zone ids.
pub struct LegacyMouse {
    pub leds: Vec<u16>,
}

impl Wire for LegacyMouse {
    fn rules(&self) -> &'static [Rule] {
        LEGACY
    }
    fn begin(&mut self, io: &mut Guard) -> Result<()> {
        lighting(io, SOFTWARE, 1)
    }
    fn frame(&mut self, io: &mut Guard, c: &[Px]) -> Result<()> {
        let mut r = vec![0, 0x07, 0x22, self.leds.len() as u8, 0];
        for l in &self.leds {
            r.push(*l as u8);
            r.extend(c[usize::from(*l)]);
        }
        io.write(65, &r)
    }
    fn release(&mut self, io: &mut Guard) -> Result<()> {
        lighting(io, DEVICE, 1)
    }
}

/// MM800 mat (`kind` 4) and ST100 stand (`kind` 3): colours in light order.
/// The sources disagree on the count byte; the number of lights drawn is sent.
pub struct LegacyStrip {
    pub kind: u8,
    pub count: u8,
}

impl Wire for LegacyStrip {
    fn rules(&self) -> &'static [Rule] {
        LEGACY
    }
    fn begin(&mut self, io: &mut Guard) -> Result<()> {
        lighting(io, SOFTWARE, self.kind)
    }
    fn frame(&mut self, io: &mut Guard, c: &[Px]) -> Result<()> {
        let mut r = vec![0, 0x07, 0x22, self.count, 0];
        r.extend(c.iter().take(20).flatten());
        io.write(65, &r)
    }
    fn release(&mut self, io: &mut Guard) -> Result<()> {
        lighting(io, DEVICE, self.kind)
    }
}

/// Bragi devices. Options: `packet` (report length, default 65), `endpoint` (1 or 34; 0 asks the device), `lights`
/// (lights per frame when the device expects more than the drawing shows).
pub struct Bragi {
    packet: usize,
    /// 8 the device itself, 9 the device paired with its receiver.
    slot: u8,
    endpoint: u8,
    lights: usize,
    pids: Vec<u16>,
}

/// Lighting endpoints: 01 takes one plane per colour, 22 takes `12 00` and R,G,B triplets.
const PLANES: u8 = 0x01;
const TRIPLETS: u8 = 0x22;

impl Bragi {
    pub fn new(def: &Definition, p: &DirectParams, connection: Connection) -> Result<Self> {
        let packet = p.opt("packet", 65);
        if ![65, 129, 1025].contains(&packet) {
            return Err(Error::Unsupported(format!("Bragi packet length {packet}")));
        }
        Ok(Self {
            packet: packet as usize,
            slot: if connection == Connection::Receiver { 9 } else { 8 },
            endpoint: p.opt("endpoint", 0) as u8,
            lights: (p.opt("lights", 0) as usize).max(usize::from(super::slots(def))),
            pids: def.usb.iter().filter_map(|u| u.ids()).map(|i| i.1).collect(),
        })
    }

    /// Sends a command and returns its reply (`[_, command, error, data…]`), if one came.
    fn ask(&self, io: &mut Guard, cmd: &[u8]) -> Result<Option<Vec<u8>>> {
        let mut r = vec![0, self.slot];
        r.extend(cmd);
        io.write(self.packet, &r)?;
        io.read(50)
    }

    fn payload(&self, c: &[Px]) -> Vec<u8> {
        let mut c = c.to_vec();
        c.resize(self.lights, [0; 3]);
        if self.endpoint == TRIPLETS {
            let mut d = vec![0x12, 0x00];
            d.extend(c.iter().flatten());
            d
        } else {
            (0..3).flat_map(|ch| c.iter().map(move |px| px[ch])).collect()
        }
    }
}

macro_rules! bragi_rules {
    ($len:literal) => {
        &[
            // Mode: 1 device, 2 software.
            out($len, &[0, ANY, 0x01, 0x03, 0, ANY]),
            // Read a property.
            out($len, &[0, ANY, 0x02, ANY, 0]),
            // Close and open the lighting handle; write colours to it.
            out($len, &[0, ANY, 0x05, 0x01, 0]),
            out($len, &[0, ANY, 0x0D, 0, ANY]),
            out($len, &[0, ANY, 0x06, 0]),
            out($len, &[0, ANY, 0x07, 0]),
        ]
    };
}

impl Wire for Bragi {
    fn rules(&self) -> &'static [Rule] {
        const S: &[Rule] = bragi_rules!(65);
        const M: &[Rule] = bragi_rules!(129);
        const L: &[Rule] = bragi_rules!(1025);
        match self.packet {
            65 => S,
            129 => M,
            _ => L,
        }
    }
    fn begin(&mut self, io: &mut Guard) -> Result<()> {
        // Read-only first: on a cable, the device must name a product id of this definition.
        if self.slot == 8
            && let Some(r) = self.ask(io, &[0x02, 0x12])?
            && r.len() > 4
            && r[1] == 0x02
            && r[2] == 0
        {
            let pid = u16::from_le_bytes([r[3], r[4]]);
            if pid != 0 && !self.pids.contains(&pid) {
                return Err(Error::Reply(format!("the device calls itself {pid:04X}")));
            }
        }
        self.ask(io, &[0x01, 0x03, 0, 0x02])?;
        self.ask(io, &[0x05, 0x01, 0])?;
        if self.endpoint == 0 {
            // An error to opening endpoint 22 means the device uses endpoint 01.
            let r = self.ask(io, &[0x0D, 0, TRIPLETS])?;
            if r.is_some_and(|r| r.len() > 2 && r[2] == 0) {
                self.endpoint = TRIPLETS;
                return Ok(());
            }
            self.endpoint = PLANES;
        }
        self.ask(io, &[0x0D, 0, self.endpoint])?;
        Ok(())
    }
    fn frame(&mut self, io: &mut Guard, c: &[Px]) -> Result<()> {
        let data = self.payload(c);
        let (first, rest) = data.split_at(data.len().min(self.packet - 8));
        let [lo, hi] = (data.len() as u16).to_le_bytes();
        let mut cmd = vec![0x06, 0, lo, hi, 0, 0];
        cmd.extend(first);
        self.ask(io, &cmd)?;
        for part in rest.chunks(self.packet - 4) {
            let mut cmd = vec![0x07, 0];
            cmd.extend(part);
            self.ask(io, &cmd)?;
        }
        Ok(())
    }
    fn release(&mut self, io: &mut Guard) -> Result<()> {
        self.ask(io, &[0x05, 0x01, 0])?;
        self.ask(io, &[0x01, 0x03, 0, 0x01])?;
        Ok(())
    }
}

/// Void headsets: the two ear cups, with software control renewed every second.
#[derive(Default)]
pub struct Void {
    renewed: Option<Instant>,
}

impl Wire for Void {
    fn rules(&self) -> &'static [Rule] {
        const R: &[Rule] = &[out(3, &[0xC8, ANY, 0]), out(20, &[0xCB, 0x06, 0x1C])];
        R
    }
    fn begin(&mut self, _io: &mut Guard) -> Result<()> {
        self.renewed = None;
        Ok(())
    }
    fn frame(&mut self, io: &mut Guard, c: &[Px]) -> Result<()> {
        if self.renewed.is_none_or(|t| t.elapsed() >= Duration::from_secs(1)) {
            io.write(3, &[0xC8, 1])?;
            self.renewed = Some(Instant::now());
        }
        let (l, r) = (c[0], c.get(1).copied().unwrap_or(c[0]));
        io.write(20, &[0xCB, 0x06, 0x1C, l[0], 0x16, l[1], 0x17, l[2], 0x1D, r[0], 0x18, r[1], 0x19, r[2]])
    }
    fn release(&mut self, io: &mut Guard) -> Result<()> {
        io.write(3, &[0xC8, 0])
    }
}
