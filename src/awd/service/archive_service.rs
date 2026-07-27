//! Archive service — clean up resources after event retention period.

use sea_orm::{ActiveModelTrait, ActiveValue::Set, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter};
use tracing::info;
use uuid::Uuid;

use crate::awd::{
    AwdError, AwdResult,
    repo::event_repo,
};
use crate::entity::{
    awd_events, awd_gamebox_instances, awd_wireguard_peers,
    sea_orm_active_enums::{AwdEventStatus, WgPeerStatus},
};

/// Full archive: destroy all Docker resources, keep DB records.
pub async fn archive_event(
    db: &DatabaseConnection,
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
        if let Some(ref container_id) = instance.container_id {
            // TODO: Call DockerRuntime.stop_container + remove_container
            info!(
                "[Archive] Would remove container {} ({})",
                container_id, instance.container_name
            );
        }
    }

    // 2. Revoke all WireGuard peers
    let peers = awd_wireguard_peers::Entity::find()
        .filter(awd_wireguard_peers::Column::EventId.eq(event_id))
        .filter(awd_wireguard_peers::Column::Status.eq(WgPeerStatus::Active))
        .all(db)
        .await
        .map_err(|e| AwdError::Database(e.to_string()))?;

    for peer in &peers {
        // TODO: Call wg set peer {pubkey} remove
        info!("[Archive] Would remove WireGuard peer {}", peer.public_key);
    }

    // 3. Remove WireGuard interface
    // TODO: Call ip link delete {interface_name}

    // 4. Remove Docker network
    if let Some(ref network_id) = awd_event.docker_network_id {
        // TODO: Call DockerRuntime.remove_event_network
        info!("[Archive] Would remove Docker network {}", network_id);
    }

    // 5. Remove AWD firewall chains
    // TODO: Call firewall_cmd to flush and delete chains

    // 6. Mark as archived
    event_repo::update_status(db, awd_event.id, AwdEventStatus::Archived)
        .await
        .map_err(|e| AwdError::Database(e.to_string()))?;

    info!("[Archive] Event {} archived (resources marked for cleanup)", event_id);
    Ok(())
}

/// Quick archive: just mark as archived without cleaning Docker (manual cleanup).
pub async fn quick_archive(
    db: &DatabaseConnection,
    event_id: Uuid,
) -> AwdResult<()> {
    event_repo::update_status(db, event_id, AwdEventStatus::Archived)
        .await
        .map_err(|e| AwdError::Database(e.to_string()))?;
    Ok(())
}
