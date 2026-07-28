//! Unified competition / event module (`modules/event`).
//!
//! Modes: jeopardy_practice, jeopardy_single, jeopardy_team, awd_team.
//! Shared Jeopardy engine lives in `jeopardy` (not a DB event_type).

pub mod common;
pub mod registry;

pub mod awd_team;
pub mod jeopardy_practice;
pub mod jeopardy_single;
pub mod jeopardy_team;

pub(crate) mod jeopardy;

mod error;

pub use error::{EventError, EventResult};
pub use registry::{EventModuleRegistry, EventServices};
