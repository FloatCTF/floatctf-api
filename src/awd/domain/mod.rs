//! AWD domain models.
//!
//! State machines, CIDR parsing, flag generation, and score idempotency.
//! Uses SeaORM-generated enums as the authoritative representation.

pub mod flag;
pub mod network;
pub mod score;

// Re-export SeaORM generated enums as the canonical types
pub use crate::entity::sea_orm_active_enums::{
    AwdEventStatus, AwdPhase, BanStatus, GameboxStatus, JudgeTaskStatus, PrecheckStatus,
    RoundStatus, ScoreEventType, WgPeerStatus,
};

// Extension methods for state transition logic
mod event_ext;
mod gamebox_ext;
mod round_ext;

pub use event_ext::*;
pub use flag::{generate_flag, hash_flag, verify_flag};
pub use gamebox_ext::*;
pub use network::Ipv4Cidr;
pub use round_ext::*;
pub use score::{IdempotencyKey, TeamScore};
