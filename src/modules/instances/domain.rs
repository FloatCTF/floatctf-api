//! Domain results produced by instance lifecycle operations.

use uuid::Uuid;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct CleanupReport {
    pub completed: Vec<Uuid>,
    pub failed: Vec<(Uuid, String)>,
}
