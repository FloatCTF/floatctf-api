//! Extension methods for AWD event status and phase transitions.

use crate::entity::sea_orm_active_enums::{AwdEventStatus, AwdPhase};

pub trait AwdEventStatusExt {
    fn is_terminal(&self) -> bool;
    fn is_active(&self) -> bool;
    fn is_configurable(&self) -> bool;
    fn valid_transitions(&self) -> &'static [AwdEventStatus];
    fn can_transition_to(&self, target: AwdEventStatus) -> Result<(), String>;
}

impl AwdEventStatusExt for AwdEventStatus {
    fn is_terminal(&self) -> bool {
        matches!(self, Self::Finished | Self::Archived)
    }

    fn is_active(&self) -> bool {
        matches!(self, Self::Running | Self::Paused)
    }

    fn is_configurable(&self) -> bool {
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

    fn valid_transitions(&self) -> &'static [AwdEventStatus] {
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

    fn can_transition_to(&self, target: AwdEventStatus) -> Result<(), String> {
        if self.valid_transitions().contains(&target) {
            Ok(())
        } else {
            Err(format!("Invalid transition: {:?} -> {:?}", self, target))
        }
    }
}

pub trait AwdPhaseExt {
    fn allows_flag_issue(&self) -> bool;
    fn allows_flag_submission(&self) -> bool;
    fn allows_judge(&self) -> bool;
}

impl AwdPhaseExt for AwdPhase {
    fn allows_flag_issue(&self) -> bool {
        matches!(self, Self::Attack)
    }

    fn allows_flag_submission(&self) -> bool {
        matches!(self, Self::Attack)
    }

    fn allows_judge(&self) -> bool {
        matches!(self, Self::Attack | Self::Hardening)
    }
}
