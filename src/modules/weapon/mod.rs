//! Weapon catalog module — player listing and admin CRUD/upload.

mod api;
mod application;
mod dto;

pub use api::{configure_admin_routes, configure_player_routes};
