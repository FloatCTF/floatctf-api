//! Round and Judge task state machines.

use serde::{Deserialize, Serialize};

/// Round lifecycle status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoundStatus {
    Active,
    Grace,
    Completed,
    Paused,
}

impl RoundStatus {
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Completed)
    }

    pub fn valid_transitions(self) -> &'static [RoundStatus] {
        match self {
            Self::Active => &[Self::Grace, Self::Paused, Self::Completed],
            Self::Grace => &[Self::Completed],
            Self::Paused => &[Self::Active],
            Self::Completed => &[],
        }
    }
}

/// Judge task execution status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JudgeTaskStatus {
    Pending,
    Running,
    Up,
    Down,
    JudgeError,
    JudgeTimeout,
    SkippedResetting,
    SkippedBanned,
}

impl JudgeTaskStatus {
    /// Returns true if this is a terminal (non-retryable) state.
    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Up
                | Self::Down
                | Self::JudgeError
                | Self::JudgeTimeout
                | Self::SkippedResetting
                | Self::SkippedBanned
        )
    }

    /// Returns true if this status counts as a successful check.
    pub fn is_up(self) -> bool {
        matches!(self, Self::Up)
    }

    /// Returns true if this status means the service is down.
    pub fn is_down(self) -> bool {
        matches!(self, Self::Down)
    }

    pub fn valid_transitions(self) -> &'static [JudgeTaskStatus] {
        match self {
            Self::Pending => &[Self::Running, Self::SkippedResetting, Self::SkippedBanned],
            Self::Running => &[
                Self::Up,
                Self::Down,
                Self::JudgeError,
                Self::JudgeTimeout,
            ],
            Self::Up => &[],
            Self::Down => &[],
            Self::JudgeError => &[Self::Running], // retry allowed
            Self::JudgeTimeout => &[],
            Self::SkippedResetting => &[],
            Self::SkippedBanned => &[],
        }
    }
}

/// Precheck run status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrecheckStatus {
    Pending,
    Running,
    Passed,
    Failed,
    Error,
}

impl PrecheckStatus {
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Passed | Self::Failed | Self::Error)
    }
}

/// WireGuard peer status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WgPeerStatus {
    Active,
    Revoked,
    Rotating,
}

/// Ban status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BanStatus {
    Active,
    PendingUnban,
    Unbanned,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_round_lifecycle() {
        assert!(RoundStatus::Active
            .valid_transitions()
            .contains(&RoundStatus::Grace));
        assert!(RoundStatus::Active
            .valid_transitions()
            .contains(&RoundStatus::Paused));
    }

    #[test]
    fn test_round_pause_resume() {
        assert!(RoundStatus::Paused
            .valid_transitions()
            .contains(&RoundStatus::Active));
    }

    #[test]
    fn test_round_completed_is_terminal() {
        assert!(RoundStatus::Completed.valid_transitions().is_empty());
    }

    #[test]
    fn test_judge_terminal_states() {
        assert!(JudgeTaskStatus::Up.is_terminal());
        assert!(JudgeTaskStatus::Down.is_terminal());
        assert!(JudgeTaskStatus::JudgeTimeout.is_terminal());
        assert!(!JudgeTaskStatus::Pending.is_terminal());
        assert!(!JudgeTaskStatus::Running.is_terminal());
    }

    #[test]
    fn test_judge_retry_from_error() {
        assert!(JudgeTaskStatus::JudgeError
            .valid_transitions()
            .contains(&JudgeTaskStatus::Running));
    }
}
