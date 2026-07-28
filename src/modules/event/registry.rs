//! Competition mode registry (replaces EventStrategyFactory long-term).

use crate::entity::sea_orm_active_enums::EventType;

use super::common::domain::capability::EventCapabilities;
use super::jeopardy_practice::JeopardyPracticeServices;
use super::jeopardy_single::JeopardySingleServices;
use super::jeopardy_team::JeopardyTeamServices;

/// Mode service entry points for Jeopardy (and placeholders for AWD wiring).
#[derive(Clone, Default)]
pub struct EventModuleRegistry {
    pub jeopardy_practice: JeopardyPracticeServices,
    pub jeopardy_single: JeopardySingleServices,
    pub jeopardy_team: JeopardyTeamServices,
}

impl EventModuleRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn capabilities_for(event_type: &EventType) -> EventCapabilities {
        EventCapabilities::for_event_type(event_type)
    }

    /// Resolve Jeopardy mode services by event type (AWD is separate stack).
    pub fn for_event_type(&self, event_type: &EventType) -> Option<JeopardyModeHandle<'_>> {
        match event_type {
            EventType::JeopardyPractice => {
                Some(JeopardyModeHandle::Practice(&self.jeopardy_practice))
            }
            EventType::JeopardySingle => Some(JeopardyModeHandle::Single(&self.jeopardy_single)),
            EventType::JeopardyTeam => Some(JeopardyModeHandle::Team(&self.jeopardy_team)),
            EventType::AwdTeam => None,
        }
    }
}

/// Borrowed handle to a Jeopardy mode service bag.
pub enum JeopardyModeHandle<'a> {
    Practice(&'a JeopardyPracticeServices),
    Single(&'a JeopardySingleServices),
    Team(&'a JeopardyTeamServices),
}

/// Alias used by plan §6.
pub type EventServices = EventModuleRegistry;
