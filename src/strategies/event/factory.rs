use crate::entity::sea_orm_active_enums::EventType;
use crate::strategies::event::implementations::{
    AwdEventAdapter, JeopardyPractice, JeopardySingleStrategy, JeopardyTeamStrategy,
};

use super::trait_def::EventStrategy;

pub struct EventStrategyFactory;

impl EventStrategyFactory {
    pub fn create(event_type: &EventType) -> Box<dyn EventStrategy> {
        match event_type {
            EventType::JeopardyPractice => Box::new(JeopardyPractice),
            EventType::JeopardySingle => Box::new(JeopardySingleStrategy),
            EventType::JeopardyTeam => Box::new(JeopardyTeamStrategy),
            EventType::AwdTeam => Box::new(AwdEventAdapter),
        }
    }

    pub fn list_all() -> Vec<(&'static str, EventType)> {
        vec![
            ("练习 Jeopardy", EventType::JeopardyPractice),
            ("单人 Jeopardy", EventType::JeopardySingle),
            ("团队 Jeopardy", EventType::JeopardyTeam),
            ("AWD 攻防", EventType::AwdTeam),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entity::sea_orm_active_enums::EventType;

    #[test]
    fn awd_team_does_not_panic() {
        let strategy = EventStrategyFactory::create(&EventType::AwdTeam);
        // type erasure succeeds without todo!/panic
        let _ = strategy;
    }

    #[test]
    fn all_event_types_have_strategy() {
        for et in [
            EventType::JeopardyPractice,
            EventType::JeopardySingle,
            EventType::JeopardyTeam,
            EventType::AwdTeam,
        ] {
            let _ = EventStrategyFactory::create(&et);
        }
    }
}
