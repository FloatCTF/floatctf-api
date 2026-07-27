//! GameBox instance state machine.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GameBoxStatus {
    Pending,
    Creating,
    Running,
    Ready,
    Resetting,
    Missing,
    Orphan,
    Conflict,
    StartFailed,
    ResetFailed,
    Stopped,
}

impl GameBoxStatus {
    /// Returns true if the GameBox is in a healthy serving state.
    pub fn is_healthy(self) -> bool {
        matches!(self, Self::Ready | Self::Running)
    }

    /// Returns true if the GameBox needs operator attention.
    pub fn needs_attention(self) -> bool {
        matches!(
            self,
            Self::Missing
                | Self::Orphan
                | Self::Conflict
                | Self::StartFailed
                | Self::ResetFailed
        )
    }

    /// Returns true if the GameBox is in a transitional state.
    pub fn is_transitional(self) -> bool {
        matches!(self, Self::Pending | Self::Creating | Self::Resetting)
    }

    pub fn valid_transitions(self) -> &'static [GameBoxStatus] {
        match self {
            Self::Pending => &[Self::Creating],
            Self::Creating => &[Self::Running, Self::StartFailed],
            Self::Running => &[Self::Ready, Self::Missing, Self::Stopped],
            Self::Ready => &[Self::Resetting, Self::Missing, Self::Stopped, Self::Running],
            Self::Resetting => &[Self::Ready, Self::ResetFailed],
            Self::Missing => &[Self::Creating],
            Self::Orphan => &[Self::Ready, Self::Stopped],
            Self::Conflict => &[Self::Ready], // after manual resolution
            Self::StartFailed => &[Self::Creating],
            Self::ResetFailed => &[Self::Resetting],
            Self::Stopped => &[Self::Creating],
        }
    }

    pub fn can_transition_to(self, target: GameBoxStatus) -> Result<(), String> {
        if self.valid_transitions().contains(&target) {
            Ok(())
        } else {
            Err(format!(
                "Invalid GameBox transition: {:?} -> {:?}",
                self, target
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_healthy_states() {
        assert!(GameBoxStatus::Ready.is_healthy());
        assert!(GameBoxStatus::Running.is_healthy());
        assert!(!GameBoxStatus::Pending.is_healthy());
    }

    #[test]
    fn test_normal_lifecycle() {
        assert!(GameBoxStatus::Pending
            .can_transition_to(GameBoxStatus::Creating)
            .is_ok());
        assert!(GameBoxStatus::Creating
            .can_transition_to(GameBoxStatus::Running)
            .is_ok());
        assert!(GameBoxStatus::Running
            .can_transition_to(GameBoxStatus::Ready)
            .is_ok());
    }

    #[test]
    fn test_reset_cycle() {
        assert!(GameBoxStatus::Ready
            .can_transition_to(GameBoxStatus::Resetting)
            .is_ok());
        assert!(GameBoxStatus::Resetting
            .can_transition_to(GameBoxStatus::Ready)
            .is_ok());
    }

    #[test]
    fn test_invalid_transitions() {
        assert!(GameBoxStatus::Ready
            .can_transition_to(GameBoxStatus::Pending)
            .is_err());
        assert!(GameBoxStatus::Stopped
            .can_transition_to(GameBoxStatus::Resetting)
            .is_err());
    }
}
