//! The drivers that existed before the shared layer, unchanged, behind [`LightingDriver`].
//! Their reports are recorded in `tests/golden` and must not change.

use ps_core::{Collection, Connection, Error, Result, Rgb};
use ps_hid::FeatureChannel;

use crate::{FrameResult, LightingDriver, Options};

pub fn is_existing(adapter: &str) -> bool {
    adapter == razer_naga_pro::ADAPTER || razer_chroma::is_model(adapter) || aula_f75::is_live_model(adapter) || aula_sonix::is_model(adapter) || bloody::is_model(adapter)
}

macro_rules! result_from {
    ($t:ty) => {
        impl From<$t> for FrameResult {
            fn from(r: $t) -> Self {
                match r {
                    <$t>::Sent => Self::Sent,
                    <$t>::Unchanged => Self::Unchanged,
                    <$t>::TooSoon => Self::TooSoon,
                }
            }
        }
    };
}
result_from!(razer_naga_pro::FrameResult);
result_from!(razer_chroma::FrameResult);
result_from!(aula_sonix::FrameResult);
result_from!(bloody::FrameResult);

/// `c` cut or filled with black to exactly `n` LEDs.
fn fit(c: &[[u8; 3]], n: usize) -> Vec<[u8; 3]> {
    let mut v = c[..c.len().min(n)].to_vec();
    v.resize(n, [0; 3]);
    v
}

/// See [`ps_hid::bus`].
pub type Bus = std::sync::Arc<std::sync::Mutex<()>>;

struct Naga<T: razer_naga_pro::Io> {
    dev: razer_naga_pro::Naga<T>,
    side_lit: bool,
    bus: Bus,
}

/// The Naga Pro behind any transport (the app's tests use the simulated one).
pub fn naga<T: razer_naga_pro::Io + 'static>(dev: razer_naga_pro::Naga<T>, side_lit: bool, bus: Bus) -> Box<dyn LightingDriver> {
    Box::new(Naga { dev, side_lit, bus })
}

/// Any other Razer device behind any transport.
pub fn razer<T: razer_chroma::Io + 'static>(dev: razer_chroma::Razer<T>, bus: Bus) -> Box<dyn LightingDriver> {
    Box::new(Razer { dev, bus })
}

impl<T: razer_naga_pro::Io> LightingDriver for Naga<T> {
    fn frame(&mut self, colours: &[[u8; 3]]) -> Result<FrameResult> {
        use razer_naga_pro::protocol::{LED_SIDE, LEDS};
        let mut c = [[0u8; 3]; LEDS];
        for (to, from) in c.iter_mut().zip(colours) {
            *to = *from;
        }
        if !self.side_lit {
            c[LED_SIDE] = [0; 3];
        }
        let _bus = self.bus.lock();
        self.dev.frame(c).map(Into::into)
    }
    fn live_message(&self) -> &'static str {
        "Live: the mouse acknowledges every frame."
    }
    fn set_options(&mut self, o: &Options) {
        self.side_lit = o.naga_side_lit;
    }
}

struct Razer<T: razer_chroma::Io> {
    dev: razer_chroma::Razer<T>,
    bus: Bus,
}

impl<T: razer_chroma::Io> LightingDriver for Razer<T> {
    fn frame(&mut self, colours: &[[u8; 3]]) -> Result<FrameResult> {
        let c = fit(colours, self.dev.leds());
        let _bus = self.bus.lock();
        self.dev.frame(&c).map(Into::into)
    }
    fn live_message(&self) -> &'static str {
        "Live: the device acknowledges every frame."
    }
}

struct AulaLive(aula_f75::live::LiveKeyboard<FeatureChannel>);

impl LightingDriver for AulaLive {
    fn frame(&mut self, colours: &[[u8; 3]]) -> Result<FrameResult> {
        let c: Vec<Rgb> = fit(colours, aula_f75::protocol::SLOTS).into_iter().map(|[r, g, b]| Rgb::new(r, g, b)).collect();
        // Every frame is sent, changed or not: without frames the keyboard returns to its effect.
        self.0.stream(&c).map(|()| FrameResult::Sent)
    }
    fn live_message(&self) -> &'static str {
        "Live: frames reach the keyboard (it returns to its own effect when they stop)."
    }
}

struct Sonix {
    dev: aula_sonix::Sonix<FeatureChannel>,
    bus: Bus,
}

impl LightingDriver for Sonix {
    fn frame(&mut self, colours: &[[u8; 3]]) -> Result<FrameResult> {
        let c: Vec<[u8; 3]> = self.dev.leds().iter().map(|led| colours.get(usize::from(*led)).copied().unwrap_or([0; 3])).collect();
        let _bus = self.bus.lock();
        self.dev.frame(&c).map(Into::into)
    }
    fn live_message(&self) -> &'static str {
        "Live: frames reach the keyboard."
    }
}

struct Bloody {
    dev: bloody::Bloody<FeatureChannel>,
    bus: Bus,
}

impl LightingDriver for Bloody {
    fn frame(&mut self, colours: &[[u8; 3]]) -> Result<FrameResult> {
        let c = fit(colours, self.dev.leds());
        let _bus = self.bus.lock();
        self.dev.frame(&c).map(Into::into)
    }
    fn live_message(&self) -> &'static str {
        "Live: colours sent (direct mode; the device returns to its stored lighting when reconnected)."
    }
}

pub fn open(adapter: &str, connection: Connection, cols: &[Collection], o: &Options) -> Result<Box<dyn LightingDriver>> {
    let bus = ps_hid::bus(cols.first().map_or("", |c| &c.physical_id));
    let def = || ps_devices::get(adapter).ok_or_else(|| Error::Unsupported("unknown model".into()));
    if adapter == razer_naga_pro::ADAPTER {
        let (mut dev, _) = razer_naga_pro::open_verified(cols)?;
        dev.set_frame_interval(razer_naga_pro::frame_interval(connection));
        Ok(naga(dev, o.naga_side_lit, bus))
    } else if razer_chroma::is_model(adapter) {
        Ok(razer(razer_chroma::open_verified(def()?, connection, cols)?.0, bus))
    } else if aula_f75::is_live_model(adapter) {
        Ok(Box::new(AulaLive(aula_f75::open_live(def()?, cols)?)))
    } else if aula_sonix::is_model(adapter) {
        let clock = o.clock.ok_or_else(|| Error::Unsupported("the keyboard needs the time to start live lighting".into()))?;
        let held = bus.lock();
        let mut s = aula_sonix::open(def()?, cols)?;
        s.begin(clock)?;
        drop(held);
        Ok(Box::new(Sonix { dev: s, bus: bus.clone() }))
    } else if bloody::is_model(adapter) {
        Ok(Box::new(Bloody { dev: bloody::open(def()?, cols)?, bus }))
    } else {
        Err(Error::Unsupported("no output path for this device".into()))
    }
}
