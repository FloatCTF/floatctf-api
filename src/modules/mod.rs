//! Application modules.
//!
//! - `event`: unified competition types (target architecture)
//! - `events` / `instances` / `submissions`: legacy (removed after E2–E8)

pub mod event;

// Legacy modules — deleted in later phases of EVENT_MODULE_REFACTOR_PLAN
pub mod events;
pub mod instances;
pub mod submissions;
