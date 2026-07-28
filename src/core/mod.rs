//! Core primitives shared across modules: config, secrets, errors (later).

pub mod config;
pub mod secret;

pub use config::AppConfig;
pub use secret::Secret;
