//! Button assignments and on-board settings of programmable mice.
//!
//! * [`action`]: what a button can do, independent of any mouse.
//! * [`registry`]: which controls each model has, where that knowledge comes from and how far it
//!   is proven, per connection. Data (`models.json`), not code: a new model is a new entry.
//! * [`protocol`]: the Razer reports for bindings, sensitivity stages, polling, power and the
//!   side plate, with their own strict allow-list. The lighting drivers keep theirs unchanged.
//! * [`session`]: reads, backs up, writes, reads back and rolls back.
//! * [`store`]: named button profiles of one physical device, import, export and app rules.
//! * [`sim`]: a simulated mouse for tests. Passing there proves nothing about real hardware.
//!
//! Protocol facts and their sources: `research/devices/razer-remapping.md`.

pub mod action;
pub mod protocol;
pub mod registry;
pub mod session;
pub mod sim;
pub mod store;

pub use action::{Action, DpiOp, Layer, MediaKey, MouseButton, ProfileOp, SystemKey};
pub use registry::{Evidence, Model, Panel, model};
pub use session::{Remapper, Report};
pub use store::{Buttons, ButtonProfile, ButtonStore};
