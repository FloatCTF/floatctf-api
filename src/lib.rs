//! FloatCTF — CTF competition platform library.
//!
//! This crate exposes all modules for integration testing.
//! The binary entry point (`main.rs`) calls `bootstrap::run()`.

pub mod api;
pub mod auth;
pub mod awd;
pub mod bootstrap;
pub mod config;
pub mod core;
pub mod db;
pub mod entity;
pub mod infrastructure;
pub mod log;
pub mod modules;
pub mod prelude;
pub mod scheduler;
pub mod strategies;
