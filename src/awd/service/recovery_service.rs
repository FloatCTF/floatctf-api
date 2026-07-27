//! Startup recovery — reconcile platform state with Docker after restart.
//!
//! # Recovery sequence
//!
//! 1. Find all active AWD events
//! 2. For each: list Docker containers with AWD labels
//! 3. Compare with DB instances
//!    - DB has + Docker has → update container_id, mark ready
//!    - DB has + Docker missing → mark missing (auto-recreate if possible)
//!    - DB missing + Docker has → record orphan
//! 4. Restore WireGuard interfaces from DB
//! 5. Restore firewall rules from DB
//! 6. Mark runtime as healthy
//!
//! # Network error handling
//!
//! If firewall rule application fails:
//! - Keep existing rules
//! - Set event to `network_error`
//! - Auto-pause the event
//! - Stop FlagServer, JudgeServer, submissions
//! - Notify admin

use sea_orm::{ActiveModelTrait, ActiveValue::Set, ColumnTrait, DatabaseConnection, EntityTrait, PaginatorTrait, QueryFilter};
use tracing::{info, warn, error};
use uuid::Uuid;

use crate::awd::{
    AwdError, AwdResult,
    domain::AwdEventStatusExt,
    repo::event_repo,
};
use crate::entity::{
    awd_events, awd_gamebox_instances,
    sea_orm_active_enums::{AwdEventStatus, GameboxStatus},
};

/// Run recovery for all active AWD events on startup.
pub async fn recover_all(db: &DatabaseConnection) -> AwdResult<u32> {
    let active_events = event_repo::find_active_events(db)
        .await
        .map_err(|e| AwdError::Database(e.to_string()))?;

    let mut recovered = 0u32;

    for event in &active_events {
        match recover_event(db, event).await {
            Ok(n) => {
                recovered += n;
                info!(
                    "[Recovery] Event {} recovered {} resources",
                    event.event_id, n
                );
            }
            Err(e) => {
                error!(
                    "[Recovery] Failed to recover event {}: {}",
                    event.event_id, e
                );
                // Don't stop other events from recovering
            }
        }
    }

    info!(
        "[Recovery] Complete. {}/{} events processed, {} resources recovered.",
        recovered,
        active_events.len(),
        recovered
    );

    Ok(recovered)
}

/// Recover a single AWD event's resources.
async fn recover_event(
    db: &DatabaseConnection,
    event: &awd_events::Model,
) -> AwdResult<u32> {
    let mut recovered = 0u32;

    // ── Step 1: Reconcile GameBox instances ──
    // In production, this would:
    // - Call DockerRuntime.list_event_containers(event.event_id)
    // - Compare with DB instances
    // - Auto-recreate missing containers
    // - Record orphan containers

    // For now, check DB instances and update container_id if missing
    let instances = crate::awd::repo::gamebox_repo::find_instances_by_event(db, event.event_id)
        .await
        .map_err(|e| AwdError::Database(e.to_string()))?;

    for instance in &instances {
        match instance.status {
            GameboxStatus::Creating | GameboxStatus::Running | GameboxStatus::Pending => {
                // These should have been ready at startup — mark as missing
                // TODO: actually check Docker and recreate if possible
                warn!(
                    "[Recovery] Instance {} ({}) was {:?} — marking missing",
                    instance.id, instance.container_name, instance.status
                );
                crate::awd::repo::gamebox_repo::update_instance_status(
                    db,
                    instance.id,
                    GameboxStatus::Missing,
                )
                .await
                .map_err(|e| AwdError::Database(e.to_string()))?;
                recovered += 1;
            }
            GameboxStatus::Ready | GameboxStatus::Running => {
                // Healthy instance — verify Docker agrees
                // TODO: inspect container in Docker
                recovered += 1;
            }
            _ => {
                // Other states: leave as-is
            }
        }
    }

    // ── Step 2: Recover WireGuard interfaces ──
    // TODO: Read all active peers from DB, add to WireGuard interface

    // ── Step 3: Recover firewall rules ──
    // TODO: Render rules from DB state, apply via iptables-restore

    Ok(recovered)
}

/// Handle a network error: pause event, record error state.
pub async fn handle_network_error(
    db: &DatabaseConnection,
    event_id: Uuid,
    error_msg: &str,
) -> AwdResult<()> {
    warn!(
        "[Recovery] Network error for event {}: {}",
        event_id, error_msg
    );

    event_repo::update_status(db, event_id, AwdEventStatus::NetworkError)
        .await
        .map_err(|e| AwdError::Database(e.to_string()))?;

    // Also pause the active round if any
    if let Some(round) = crate::awd::repo::round_repo::find_active_round(db, event_id)
        .await
        .map_err(|e| AwdError::Database(e.to_string()))?
    {
        use crate::entity::sea_orm_active_enums::RoundStatus;
        crate::awd::repo::round_repo::update_round_status(db, round.id, RoundStatus::Paused)
            .await
            .map_err(|e| AwdError::Database(e.to_string()))?;
    }

    Ok(())
}
