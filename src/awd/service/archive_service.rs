//! Archive service — clean up resources after event retention period.

use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter,
};
use tracing::info;
use uuid::Uuid;

use crate::awd::{AwdError, AwdResult, repo::event_repo};
use crate::entity::{
    awd_events, awd_gamebox_instances, awd_wireguard_peers,
    sea_orm_active_enums::{AwdEventStatus, WgPeerStatus},
};

/// Full archive: destroy all Docker resources, keep DB records.
pub async fn archive_event(
    db: &DatabaseConnection,
    containers: &dyn fcmc::AwdContainerRuntime,
    event_id: Uuid,
) -> AwdResult<()> {
    let awd_event = event_repo::find_by_event_id(db, event_id)
        .await
        .map_err(|e| AwdError::Database(e.to_string()))?
        .ok_or_else(|| AwdError::NotFound("AWD event not found".into()))?;

    if awd_event.status != AwdEventStatus::Finished {
        return Err(AwdError::InvalidState(
            "Can only archive a finished event".into(),
        ));
    }

    // 1. Stop and remove all GameBox containers
    let instances = awd_gamebox_instances::Entity::find()
        .filter(awd_gamebox_instances::Column::EventId.eq(event_id))
        .all(db)
        .await
        .map_err(|e| AwdError::Database(e.to_string()))?;

    for instance in &instances {
        let target = instance
            .container_id
            .as_deref()
            .unwrap_or(instance.container_name.as_str());
        if let Err(e) = containers.stop_container(target).await {
            info!(
                "[Archive] stop {} ({}): {} — continuing remove",
                target, instance.container_name, e
            );
        }
        if let Err(e) = containers.remove_container(target).await {
            info!(
                "[Archive] remove {} ({}): {} — continuing",
                target, instance.container_name, e
            );
        }
    }

    // 2. Revoke all WireGuard peers (host WG still TODO — DB mark only)
    let peers = awd_wireguard_peers::Entity::find()
        .filter(awd_wireguard_peers::Column::EventId.eq(event_id))
        .filter(awd_wireguard_peers::Column::Status.eq(WgPeerStatus::Active))
        .all(db)
        .await
        .map_err(|e| AwdError::Database(e.to_string()))?;

    for peer in &peers {
        info!(
            "[Archive] Marking WireGuard peer {} revoked (host wg not yet wired)",
            peer.public_key
        );
        let mut active: awd_wireguard_peers::ActiveModel = peer.clone().into();
        active.status = Set(WgPeerStatus::Revoked);
        active
            .update(db)
            .await
            .map_err(|e| AwdError::Database(e.to_string()))?;
    }

    // 3. Remove Docker network
    if let Some(ref network_id) = awd_event.docker_network_id {
        if let Err(e) = containers.remove_event_network(network_id).await {
            info!("[Archive] remove network {}: {}", network_id, e);
        }
    }

    // 4. Mark as archived
    event_repo::update_status(db, awd_event.id, AwdEventStatus::Archived)
        .await
        .map_err(|e| AwdError::Database(e.to_string()))?;

    info!("[Archive] Event {} archived", event_id);
    Ok(())
}

/// Quick archive: just mark as archived without cleaning Docker (manual cleanup).
pub async fn quick_archive(db: &DatabaseConnection, event_id: Uuid) -> AwdResult<()> {
    event_repo::update_status(db, event_id, AwdEventStatus::Archived)
        .await
        .map_err(|e| AwdError::Database(e.to_string()))?;
    Ok(())
}
