//! Application service coordinating instance persistence and container cleanup.

use std::sync::Arc;

use anyhow::{Context, anyhow};
use fcmc::ChallengeMeta;
use sea_orm::{DatabaseConnection, ModelTrait};
use tracing::warn;
use uuid::Uuid;

use crate::entity::{challenges, instances, sea_orm_active_enums::InstanceStatus};

use super::{
    domain::{CleanupFailure, CleanupReport},
    repo,
    runtime::{DockerInstanceRuntime, InstanceRuntime},
};

#[derive(Clone)]
pub struct InstanceService {
    db: DatabaseConnection,
    runtime: Arc<dyn InstanceRuntime>,
}

impl InstanceService {
    pub fn new(db: DatabaseConnection, runtime: Arc<dyn InstanceRuntime>) -> Self {
        Self { db, runtime }
    }

    pub fn with_docker(db: DatabaseConnection, docker: bollard::Docker) -> Self {
        Self::new(db, Arc::new(DockerInstanceRuntime::new(docker)))
    }

    /// Destroy a running instance owned by `user_id`.
    ///
    /// Returns `Ok(false)` when no matching running instance exists (idempotent).
    /// Runtime is removed before the DB status becomes `Completed`.
    pub async fn destroy_owned(&self, instance_id: Uuid, user_id: Uuid) -> anyhow::Result<bool> {
        let Some(instance) = repo::find_owned_running(&self.db, instance_id, user_id).await? else {
            return Ok(false);
        };
        self.destroy_model(instance).await?;
        Ok(true)
    }

    pub async fn cleanup_running(&self) -> anyhow::Result<CleanupReport> {
        let instances = repo::list_cleanup_candidates(&self.db).await?;
        let mut report = CleanupReport::default();

        for instance in instances {
            let instance_id = instance.id;
            match self.destroy_model(instance).await {
                Ok(()) => report.completed.push(instance_id),
                Err(error) => report.failed.push(CleanupFailure {
                    instance_id,
                    message: error.to_string(),
                    retryable: true,
                }),
            }
        }

        Ok(report)
    }

    async fn destroy_model(&self, instance: instances::Model) -> anyhow::Result<()> {
        let previous_status = instance.status.clone();
        let result = self.remove_runtime_if_needed(&instance).await;
        match result {
            Ok(()) => {
                repo::transition_status(
                    &self.db,
                    instance.id,
                    previous_status,
                    InstanceStatus::Completed,
                )
                .await?;
                Ok(())
            }
            Err(error) => {
                let instance_id = instance.id;
                if previous_status == InstanceStatus::Running {
                    if let Err(status_error) = repo::transition_status(
                        &self.db,
                        instance_id,
                        InstanceStatus::Running,
                        InstanceStatus::Failed,
                    )
                    .await
                    {
                        warn!(
                            instance_id = %instance_id,
                            error = %status_error,
                            "failed to persist instance cleanup failure"
                        );
                    }
                }
                Err(error)
            }
        }
    }

    async fn remove_runtime_if_needed(&self, instance: &instances::Model) -> anyhow::Result<()> {
        let challenge = instance
            .find_related(challenges::Entity)
            .one(&self.db)
            .await?
            .ok_or_else(|| anyhow!("challenge not found for instance {}", instance.id))?;
        let metadata = ChallengeMeta::from_toml_str(&challenge.toml_str)
            .context("failed to parse challenge metadata")?;

        if metadata.docker.is_some() {
            self.runtime.stop_and_remove(&instance.identifier).await?;
        }
        Ok(())
    }
}
