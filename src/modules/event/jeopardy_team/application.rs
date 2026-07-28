//! Team formal Jeopardy entry points.

use crate::modules::event::jeopardy::{
    application::core,
    domain::policy::JeopardyModePolicy,
    domain::solve::SolveSubject,
};
use crate::strategies::event::trait_def::EventContext;
use uuid::Uuid;

use super::policy::JeopardyTeamPolicy;

#[derive(Clone, Default)]
pub struct JeopardyTeamServices;

impl JeopardyTeamServices {
    pub fn policy(&self) -> JeopardyTeamPolicy {
        JeopardyTeamPolicy
    }

    pub async fn submit_flag(
        &self,
        ctx: &EventContext,
        instance_id: Uuid,
        flag: &str,
    ) -> anyhow::Result<()> {
        let _ = self.policy();
        core::jeopardy_submit(ctx, instance_id, flag, SolveSubject::Team).await
    }

    pub async fn launch_instance(
        &self,
        ctx: &EventContext,
        challenge_id: Uuid,
    ) -> anyhow::Result<crate::entity::instances::Model> {
        debug_assert_eq!(
            self.policy().instance_ref_label(),
            "JeopardyTeam",
            "team mode ref label"
        );
        core::jeopardy_launch(ctx, challenge_id, SolveSubject::Team).await
    }

    pub async fn challenge_solve_status(
        &self,
        db: &sea_orm::DatabaseConnection,
        event_id: Uuid,
        challenge_id: Uuid,
        user_id: Uuid,
    ) -> anyhow::Result<(bool, u64)> {
        core::challenge_solve_status(db, event_id, challenge_id, user_id, SolveSubject::Team).await
    }
}
