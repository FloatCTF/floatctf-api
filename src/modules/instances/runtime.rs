//! Runtime adapter used by the instance application service.
//!
//! Thin façade over `fcmc::ContainerRuntime` so Jeopardy lifecycle does not
//! call bollard or free helpers directly.

use async_trait::async_trait;
use bollard::Docker;
use fcmc::{ContainerRuntime, DockerContainerRuntime, IMMEDIATE_STOP_TIMEOUT};

#[async_trait]
pub trait InstanceRuntime: Send + Sync {
    async fn stop_and_remove(&self, identifier: &str) -> anyhow::Result<()>;
}

pub struct DockerInstanceRuntime {
    runtime: DockerContainerRuntime,
}

impl DockerInstanceRuntime {
    pub fn new(docker: Docker) -> Self {
        Self {
            runtime: DockerContainerRuntime::new(docker),
        }
    }
}

#[async_trait]
impl InstanceRuntime for DockerInstanceRuntime {
    async fn stop_and_remove(&self, identifier: &str) -> anyhow::Result<()> {
        self.runtime
            .stop_and_remove(identifier, IMMEDIATE_STOP_TIMEOUT)
            .await
    }
}
