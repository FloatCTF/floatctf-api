//! Response DTOs for HTTP handlers — decoupled from SeaORM entity Models.
//!
//! Field names and serde shapes match the entity Models so frontend JSON stays identical.

mod announcements;
mod challenge_sets;
mod challenge_writeup;
mod challenges;
mod discussion_comments;
mod discussions;
mod event_announcements;
mod event_challenges;
mod event_logs;
mod event_team_members;
mod event_teams;
mod event_users;
mod event_writeup;
mod events;
mod instances;
mod logs;
mod scheduled_tasks;
mod settings;
mod super_admin;
mod users;
mod weapons;

pub use announcements::*;
pub use challenge_sets::*;
pub use challenge_writeup::*;
pub use challenges::*;
pub use discussion_comments::*;
pub use discussions::*;
pub use event_announcements::*;
pub use event_challenges::*;
pub use event_logs::*;
pub use event_team_members::*;
pub use event_teams::*;
pub use event_users::*;
pub use event_writeup::*;
pub use events::*;
pub use instances::*;
pub use logs::*;
pub use scheduled_tasks::*;
pub use settings::*;
pub use super_admin::*;
pub use users::*;
pub use weapons::*;

/// Map a `Vec` of models into response DTOs.
pub fn map_dto_vec<M, D>(items: Vec<M>) -> Vec<D>
where
    D: From<M>,
{
    items.into_iter().map(Into::into).collect()
}
