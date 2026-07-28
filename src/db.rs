//! Compatibility shims for database / Docker / storage init.
//!
//! Prefer `crate::infrastructure::{database,docker,storage}` and typed
//! `AppConfig` for new code. These helpers remain so existing callers compile.

use actix_web::web;
use anyhow::Result;
use bollard::Docker;
use sea_orm::DbConn;

use crate::core::config::{DatabaseConfig, DockerConfig, StorageConfig};
use crate::core::secret::Secret;
use crate::infrastructure::{database, docker, storage};

pub type WebDb = web::Data<DbConn>;
pub type WebDocker = web::Data<Docker>;
pub type WebRustfs = web::Data<aws_sdk_s3::Client>;

/// Connect using `DATABASE_URL` from the environment (legacy entry).
pub async fn init_db() -> Result<DbConn> {
    let url = std::env::var("DATABASE_URL")?;
    database::connect(&DatabaseConfig {
        url: Secret::new(url),
    })
    .await
}

pub async fn init_db_with(config: &DatabaseConfig) -> Result<DbConn> {
    database::connect(config).await
}

pub async fn init_docker() -> Result<Docker> {
    docker::connect(&DockerConfig { use_defaults: true }).await
}

pub async fn init_docker_with(config: &DockerConfig) -> Result<Docker> {
    docker::connect(config).await
}

pub async fn init_rustfs() -> Result<aws_sdk_s3::Client> {
    let config = StorageConfig {
        endpoint_url: std::env::var("RUSTFS_ENDPOINT_URL")?,
        access_key_id: std::env::var("RUSTFS_ACCESS_KEY_ID")?,
        secret_access_key: Secret::new(std::env::var("RUSTFS_SECRET_ACCESS_KEY")?),
        region: std::env::var("RUSTFS_REGION")?,
    };
    storage::connect(&config).await
}

pub async fn init_rustfs_with(config: &StorageConfig) -> Result<aws_sdk_s3::Client> {
    storage::connect(config).await
}

/// Bucket bootstrap (re-exported for callers that need it).
pub async fn __init_buckets(client: &aws_sdk_s3::Client) -> Result<()> {
    storage::ensure_buckets(client).await
}
