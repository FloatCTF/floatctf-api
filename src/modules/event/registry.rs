//! Competition mode registry (replaces EventStrategyFactory long-term).

use crate::entity::sea_orm_active_enums::EventType;

use super::common::domain::capability::EventCapabilities;

/// Placeholder services bag — populated as modes migrate in.
#[derive(Clone, Default)]
pub struct EventModuleRegistry;

impl EventModuleRegistry {
    pub fn new() -> Self {
        Self
    }

    pub fn capabilities_for(event_type: &EventType) -> EventCapabilities {
        EventCapabilities::for_event_type(event_type)
    }
}

/// Alias used by plan §6.
pub type EventServices = EventModuleRegistry;
