//! Practice-mode entry points (thin; engine lives in `event::jeopardy`).

use bollard::Docker;
use sea_orm::DatabaseConnection;
use uuid::Uuid;

use crate::entity::users;
use crate::modules::event::jeopardy::{
    application::{common, instance_service::InstanceService},
    domain::policy::JeopardyModePolicy,
    submit_practice,
};

use super::policy::JeopardyPracticePolicy;

#[derive(Clone, Default)]
pub struct JeopardyPracticeServices;

impl JeopardyPracticeServices {
    pub fn policy(&self) -> JeopardyPracticePolicy {
        JeopardyPracticePolicy
    }

    pub async fn submit_flag(
        &self,
        db: &DatabaseConnection,
        docker: &Docker,
        user: &users::Model,
        instance_id: Uuid,
        flag: &str,
    ) -> anyhow::Result<()> {
        submit_practice(db, docker, user, instance_id, flag).await
    }

    pub async fn launch_instance(
        &self,
        db: &crate::db::WebDb,
        docker: &crate::db::WebDocker,
        challenge_id: Uuid,
        user_id: Uuid,
    ) -> anyhow::Result<crate::entity::instances::Model> {
        let policy = self.policy();
        let identifier = {
            let user_id_prefix = common::get_uuid_prefix(&user_id);
            let challenge_id_prefix = common::get_uuid_prefix(&challenge_id);
            format!("JP-{}-{}", user_id_prefix, challenge_id_prefix)
        };
        common::launch_instance(
            db,
            docker,
            challenge_id,
            identifier,
            user_id,
            policy.instance_ref_label().into(),
            None,
        )
        .await
    }

    pub fn instance_service(&self, db: DatabaseConnection, docker: Docker) -> InstanceService {
        InstanceService::with_docker(db, docker)
    }
}
