//! Compatibility adapters — implementation lives under `modules::event::jeopardy`.
//! Prefer mode services / registry for new code paths.

pub mod dynamic_score;
pub mod factory;
pub mod implementations;
pub mod trait_def;

// Thin re-exports of shared Jeopardy engine (was local modules).
pub mod common {
    pub use crate::modules::event::jeopardy::application::common::*;
}
pub mod jeopardy_core {
    pub use crate::modules::event::jeopardy::application::core::*;
    pub use crate::modules::event::jeopardy::domain::solve::SolveSubject;
}
pub mod scoreboard {
    pub use crate::modules::event::jeopardy::domain::scoreboard::*;
}
pub mod trend {
    pub use crate::modules::event::jeopardy::domain::trend::*;
}

pub use factory::EventStrategyFactory;
pub use scoreboard::ScoreboardItem;
pub use trait_def::{EventContextBuilder, EventStrategy, SubmitFlagRequest};
pub use trend::{TrendItem, TrendPoint};
