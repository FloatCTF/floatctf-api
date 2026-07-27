//! AWD domain models, state machines, and pure logic.
//! No I/O, no database access — only domain rules.

pub mod event;
pub mod network;
pub mod gamebox;
pub mod round;
pub mod flag;
pub mod score;
// Future phases:
// pub mod team;
// pub mod wireguard;
// pub mod judge;
// pub mod precheck;

pub use event::{AwdEventStatus, AwdPhase};
pub use network::Ipv4Cidr;
pub use gamebox::GameBoxStatus;
pub use round::{BanStatus, JudgeTaskStatus, PrecheckStatus, RoundStatus, WgPeerStatus};
pub use flag::{generate_flag, hash_flag, verify_flag};
pub use score::{IdempotencyKey, ScoreEventType, TeamScore};
