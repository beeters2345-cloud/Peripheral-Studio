//! A pretend device: records everything a driver sends and answers with scripted reports.
//! Used by tests only; nothing here proves that a real device behaves the same way.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ps_core::{Error, Result};

use crate::HidIo;

/// One recorded report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sent {
    Feature(Vec<u8>),
    Output(Vec<u8>),
}

impl Sent {
    pub fn bytes(&self) -> &[u8] {
        match self {
            Sent::Feature(b) | Sent::Output(b) => b,
        }
    }
}

type Reply = Box<dyn FnMut(&[u8]) -> Option<Vec<u8>> + Send>;

#[derive(Default)]
struct State {
    sent: Vec<Sent>,
    input: VecDeque<Vec<u8>>,
    reply: Option<Reply>,
    unplugged: bool,
}

/// Cloning gives another handle to the same pretend device.
#[derive(Clone, Default)]
pub struct Mock(Arc<Mutex<State>>);

impl Mock {
    pub fn new() -> Self {
        Self::default()
    }
    /// Answers each output report with the input report `f` returns.
    pub fn replying(f: impl FnMut(&[u8]) -> Option<Vec<u8>> + Send + 'static) -> Self {
        let m = Self::default();
        m.0.lock().unwrap().reply = Some(Box::new(f));
        m
    }
    /// Everything sent since the last call.
    pub fn take(&self) -> Vec<Sent> {
        std::mem::take(&mut self.0.lock().unwrap().sent)
    }
    /// From now on every call fails, as after the cable is pulled.
    pub fn unplug(&self) {
        self.0.lock().unwrap().unplugged = true;
    }
    fn with<T>(&self, f: impl FnOnce(&mut State) -> T) -> Result<T> {
        let mut s = self.0.lock().unwrap();
        if s.unplugged { Err(Error::Hid("device not connected".into())) } else { Ok(f(&mut s)) }
    }
}

impl HidIo for Mock {
    fn set_feature(&mut self, report: &[u8]) -> Result<()> {
        self.with(|s| s.sent.push(Sent::Feature(report.to_vec())))
    }
    fn get_feature(&mut self, buf: &mut [u8]) -> Result<usize> {
        let n = buf.len();
        self.with(|_| n)
    }
    fn write(&mut self, report: &[u8]) -> Result<()> {
        self.with(|s| {
            s.sent.push(Sent::Output(report.to_vec()));
            if let Some(r) = s.reply.as_mut().and_then(|f| f(report)) {
                s.input.push_back(r);
            }
        })
    }
    fn read(&mut self, buf: &mut [u8], _timeout: Duration) -> Result<usize> {
        self.with(|s| match s.input.pop_front() {
            Some(r) => {
                let n = r.len().min(buf.len());
                buf[..n].copy_from_slice(&r[..n]);
                n
            }
            None => 0,
        })
    }
}
