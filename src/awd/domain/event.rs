//! AWD event state machine.
//!
//! Models the lifecycle of an AWD event from draft through archived.

use serde::{Deserialize, Serialize};

/// AWD event lifecycle status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AwdEventStatus {
    Draft,
    Configuring,
    Deploying,
    Deployed,
    Prechecking,
    Verified,
    Running,
    Paused,
    NetworkError,
    StartBlocked,
    Finished,
    Archived,
    DeployFailed,
    VerificationFailed,
}

/// AWD event phase (determines network access rules).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AwdPhase {
    Hardening,
    Attack,
    Pause,
}

impl AwdEventStatus {
    /// Returns true if the event is in a terminal state.
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Finished | Self::Archived)
    }

    /// Returns true if the event is in an active/running state.
    pub fn is_active(self) -> bool {
        matches!(self, Self::Running | Self::Paused)
    }

    /// Returns true if the event is in a pre-running configuration state.
    pub fn is_configurable(self) -> bool {
        matches!(
            self,
            Self::Draft
                | Self::Configuring
                | Self::Deployed
                | Self::Prechecking
                | Self::Verified
                | Self::StartBlocked
                | Self::DeployFailed
                | Self::VerificationFailed
        )
    }

    /// List all valid transitions from this status.
    pub fn valid_transitions(self) -> &'static [AwdEventStatus] {
        match self {
            Self::Draft => &[Self::Configuring],
            Self::Configuring => &[Self::Deploying, Self::Draft],
            Self::Deploying => &[Self::Deployed, Self::DeployFailed],
            Self::Deployed => &[Self::Prechecking, Self::Configuring],
            Self::Prechecking => &[Self::Verified, Self::VerificationFailed, Self::Deployed],
            Self::Verified => &[Self::Running, Self::StartBlocked, Self::Configuring],
            Self::Running => &[Self::Paused, Self::Finished, Self::NetworkError],
            Self::Paused => &[Self::Running, Self::Finished],
            Self::NetworkError => &[Self::Paused, Self::Finished],
            Self::StartBlocked => &[Self::Prechecking, Self::Configuring],
            Self::Finished => &[Self::Archived],
            Self::Archived => &[],
            Self::DeployFailed => &[Self::Configuring],
            Self::VerificationFailed => &[Self::Prechecking, Self::Configuring],
        }
    }

    /// Validate and describe a transition. Returns Ok(()) if valid, Err with description if not.
    pub fn can_transition_to(self, target: AwdEventStatus) -> Result<(), String> {
        if self.valid_transitions().contains(&target) {
            Ok(())
        } else {
            Err(format!(
                "Invalid transition: {:?} -> {:?}",
                self, target
            ))
        }
    }

    /// Attempt a transition, returning the new status or an error.
    pub fn transition(self, target: AwdEventStatus) -> Result<AwdEventStatus, String> {
        self.can_transition_to(target)?;
        Ok(target)
    }
}

impl AwdPhase {
    /// Returns true if flag issuing is allowed in this phase.
    pub fn allows_flag_issue(self) -> bool {
        matches!(self, Self::Attack)
    }

    /// Returns true if flag submission is allowed in this phase.
    pub fn allows_flag_submission(self) -> bool {
        matches!(self, Self::Attack)
    }

    /// Returns true if judge checks should run in this phase.
    pub fn allows_judge(self) -> bool {
        matches!(self, Self::Attack | Self::Hardening)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_draft_to_configuring_is_valid() {
        assert!(AwdEventStatus::Draft
            .can_transition_to(AwdEventStatus::Configuring)
            .is_ok());
    }

    #[test]
    fn test_finished_to_draft_is_invalid() {
        assert!(AwdEventStatus::Finished
            .can_transition_to(AwdEventStatus::Draft)
            .is_err());
    }

    #[test]
    fn test_archived_has_no_transitions() {
        assert!(AwdEventStatus::Archived
            .valid_transitions()
            .is_empty());
    }

    #[test]
    fn test_configuration_change_clears_verified() {
        // Any config change should move from Verified back to Configuring
        assert!(AwdEventStatus::Verified
            .can_transition_to(AwdEventStatus::Configuring)
            .is_ok());
    }

    #[test]
    fn test_phase_flag_issuing() {
        assert!(AwdPhase::Attack.allows_flag_issue());
        assert!(!AwdPhase::Hardening.allows_flag_issue());
        assert!(!AwdPhase::Pause.allows_flag_issue());
    }

    #[test]
    fn test_terminal_states() {
        assert!(AwdEventStatus::Finished.is_terminal());
        assert!(AwdEventStatus::Archived.is_terminal());
        assert!(!AwdEventStatus::Running.is_terminal());
    }

    #[test]
    fn test_active_states() {
        assert!(AwdEventStatus::Running.is_active());
        assert!(AwdEventStatus::Paused.is_active());
        assert!(!AwdEventStatus::Draft.is_active());
    }

    #[test]
    fn test_all_valid_transitions_are_reflexive_valid() {
        for &target in AwdEventStatus::Draft.valid_transitions() {
            assert!(AwdEventStatus::Draft.can_transition_to(target).is_ok());
        }
    }
}
