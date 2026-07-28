//! Application modules.
//!
//! - `event`: unified competition types (common / jeopardy / modes / awd_team)
//! - `challenge`: challenge catalog, sets, writeups, build/import
//! - `community`: discussions, comments, likes
//! - `weapon`: weapon catalog
//! - `identity`: authentication, users, administrators

pub mod challenge;
pub mod community;
pub mod event;
pub mod identity;
pub mod weapon;
