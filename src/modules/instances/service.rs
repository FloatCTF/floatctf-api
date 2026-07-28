//! Application service coordinating instance persistence and container cleanup.

use std::sync::Arc;

use anyhow::{anyhow, Context};
use fcmc::ChallengeMeta;
use sea_orm::{DatabaseConnection, ModelTrait};
use tracing::warn;
use uuid::Uuid;

use crate::entity::{challenges, instances, sea_orm_active_enums::InstanceStatus};

use super::{
    domain::CleanupReport,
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

    pub async fn destroy_owned(&self, instance_id: Uuid, user_id: Uuid) -> anyhow::Result<()> {
        let instance = repo::find_owned_running(&self.db, instance_id, user_id)
            .await?
            .ok_or_else(|| anyhow!("running instance not found"))?;
        self.destroy_model(instance).await
    }

    pub async fn cleanup_running(&self) -> anyhow::Result<CleanupReport> {
        let instances = repo::list_running(&self.db).await?;
        let mut report = CleanupReport::default();

        for instance in instances {
            let instance_id = instance.id;
            match self.destroy_model(instance).await {
                Ok(()) => report.completed.push(instance_id),
                Err(error) => report.failed.push((instance_id, error.to_string())),
            }
        }

        Ok(report)
    }

    async fn destroy_model(&self, instance: instances::Model) -> anyhow::Result<()> {
        let result = self.remove_runtime_if_needed(&instance).await;
        match result {
            Ok(()) => {
                repo::set_status(&self.db, instance, InstanceStatus::Completed).await?;
                Ok(())
            }
            Err(error) => {
                let instance_id = instance.id;
                if let Err(status_error) =
                    repo::set_status(&self.db, instance, InstanceStatus::Failed).await
                {
                    warn!(
                        instance_id = %instance_id,
                        error = %status_error,
                        "failed to persist instance cleanup failure"
                    );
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
