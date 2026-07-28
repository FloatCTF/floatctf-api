//! Jeopardy flag submission and scoring workflow.

pub mod dto;
pub mod repo;
pub mod scoring;
pub mod service;

pub use dto::{JeopardySubmitRequest, SolveSubject};
pub use service::{JeopardySubmissionService, submit_practice};
