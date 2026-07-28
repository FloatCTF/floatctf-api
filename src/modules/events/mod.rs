//! Events module — shared event operations and application services.

pub mod admin_service;
pub mod player_service;
pub mod repo;
pub mod team_service;

pub use admin_service as admin;
pub use player_service as player;
