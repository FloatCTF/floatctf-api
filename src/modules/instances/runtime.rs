//! Runtime adapter used by the instance application service.

use async_trait::async_trait;
use bollard::Docker;

#[async_trait]
pub trait InstanceRuntime: Send + Sync {
    async fn stop_and_remove(&self, identifier: &str) -> anyhow::Result<()>;
}

pub struct DockerInstanceRuntime {
    docker: Docker,
}

impl DockerInstanceRuntime {
    pub fn new(docker: Docker) -> Self {
        Self { docker }
    }
}

#[async_trait]
impl InstanceRuntime for DockerInstanceRuntime {
    async fn stop_and_remove(&self, identifier: &str) -> anyhow::Result<()> {
        fcmc::stop_and_remove(&self.docker, identifier).await
    }
}
