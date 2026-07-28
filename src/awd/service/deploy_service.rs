//! Deployment orchestration — creates Docker network, infrastructure containers,
//! GameBox instances, and WireGuard interfaces for an AWD event.
//!
//! Each step is idempotent: repeating a deployment won't create duplicate resources.

use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter,
};
use tracing::info;
use uuid::Uuid;

use crate::awd::{
    AwdError, AwdResult,
    domain::{AwdEventStatusExt, Ipv4Cidr},
    repo::{event_repo, gamebox_repo},
};
use crate::entity::{
    awd_events, awd_gamebox_instances, awd_gamebox_templates, awd_team_networks, event_teams,
    sea_orm_active_enums::{AwdEventStatus, GameboxStatus},
};
use fcmc::{AwdContainerRuntime, EventNetworkSpec};

/// Orchestrate the full deployment of an AWD event.
///
/// Steps (each idempotent):
/// 1. Create Docker network
/// 2. Create FlagServer container (later)
/// 3. Create JudgeServer container (later)
/// 4. Allocate GameBox IPs for all teams
/// 5. Create GameBox containers (later — DB rows first)
/// 6. Create WireGuard interface (later)
/// 7. Apply hardening firewall rules (later)
/// 8. Verify basic state → mark deployed
pub async fn deploy_event(
    db: &DatabaseConnection,
    containers: &dyn AwdContainerRuntime,
    event_id: Uuid,
) -> AwdResult<()> {
    let awd_event = event_repo::find_by_event_id(db, event_id)
        .await
        .map_err(|e| AwdError::Database(e.to_string()))?
        .ok_or_else(|| AwdError::NotFound("AWD event not found".into()))?;

    if !awd_event.status.is_configurable() {
        return Err(AwdError::InvalidState(format!(
            "Cannot deploy event in {:?} status",
            awd_event.status
        )));
    }

    // Mark as deploying
    event_repo::update_status(db, awd_event.id, AwdEventStatus::Deploying)
        .await
        .map_err(|e| AwdError::Database(e.to_string()))?;

    // ── Step 1: Create Docker network ──
    let mut docker_network_id = awd_event.docker_network_id.clone();
    let mut docker_network_name = awd_event.docker_network_name.clone();
    if docker_network_id.is_none() {
        info!("[Deploy] Creating Docker network for event {}", event_id);
        let net_name = format!("fctf-awd-{}", &event_id.to_string()[..8]);
        let handle = containers
            .create_event_network(EventNetworkSpec {
                event_id,
                network_name: net_name.clone(),
                subnet_cidr: awd_event.gamebox_cidr.clone(),
                internal: true,
            })
            .await
            .map_err(|e| AwdError::Docker(e.to_string()))?;

        docker_network_id = Some(handle.network_id.clone());
        docker_network_name = Some(handle.network_name.clone());

        let mut active: awd_events::ActiveModel = awd_events::ActiveModel {
            id: Set(awd_event.id),
            docker_network_id: Set(docker_network_id.clone()),
            docker_network_name: Set(docker_network_name.clone()),
            ..Default::default()
        };
        active
            .update(db)
            .await
            .map_err(|e| AwdError::Database(e.to_string()))?;
    }

    // ── Step 4: Allocate GameBox IPs ──
    // First ensure team networks are allocated
    let teams = event_teams::Entity::find()
        .filter(event_teams::Column::EventId.eq(event_id))
        .all(db)
        .await
        .map_err(|e| AwdError::Database(e.to_string()))?;

    let gamebox_cidr = Ipv4Cidr::parse(&awd_event.gamebox_cidr)
        .map_err(|e| AwdError::Validation(e.to_string()))?;

    let templates = awd_gamebox_templates::Entity::find()
        .filter(awd_gamebox_templates::Column::EventId.eq(event_id))
        .all(db)
        .await
        .map_err(|e| AwdError::Database(e.to_string()))?;

    for team in &teams {
        // Check if team network already exists
        let existing = awd_team_networks::Entity::find()
            .filter(awd_team_networks::Column::EventId.eq(event_id))
            .filter(awd_team_networks::Column::TeamId.eq(team.id))
            .one(db)
            .await
            .map_err(|e| AwdError::Database(e.to_string()))?;

        if existing.is_some() {
            continue; // already allocated
        }

        // Allocate team subnet (first team gets /24 starting at 10.0.1.0, etc.)
        let team_index = teams.iter().position(|t| t.id == team.id).unwrap_or(0) as u32;
        let subnet_base = gamebox_cidr
            .nth_host(team_index * 256 + 1)
            .ok_or_else(|| AwdError::Network("Insufficient addresses for teams".into()))?;

        let team_net = Ipv4Cidr::parse(&format!("{}.0/24", subnet_base))
            .map_err(|e| AwdError::Validation(e.to_string()))?;

        // Create team network record
        let network_model = awd_team_networks::ActiveModel {
            id: Set(Uuid::new_v4()),
            event_id: Set(event_id),
            team_id: Set(team.id),
            gamebox_subnet: Set(team_net.to_string()),
            wireguard_subnet: Set(format!("{}.0/24", team_index + 100)),
            ssh_password_ciphertext: Set(vec![0u8; 32]), // TODO: generate & encrypt
            ssh_password_nonce: Set(vec![0u8; 24]),
            key_version: Set(1),
            next_gamebox_host: Set(2),
            next_wireguard_host: Set(2),
            ..Default::default()
        };
        network_model
            .insert(db)
            .await
            .map_err(|e| AwdError::Database(e.to_string()))?;

        // ── Step 5: Create GameBox instances for each template ──
        for template in &templates {
            let next_host = 2u32; // first usable host
            let ip = team_net.nth_host(next_host).unwrap().to_string();
            let container_name = format!(
                "fctf-{}-t{}-team{}",
                &event_id.to_string()[..8],
                &template.id.to_string()[..4],
                &team.id.to_string()[..4]
            );

            let instance = awd_gamebox_instances::ActiveModel {
                id: Set(Uuid::new_v4()),
                event_id: Set(event_id),
                template_id: Set(template.id),
                team_id: Set(team.id),
                status: Set(GameboxStatus::Pending),
                container_name: Set(container_name),
                gamebox_ip: Set(ip),
                docker_network_id: Set(docker_network_id.clone()),
                health_status: Set("unknown".to_string()),
                ..Default::default()
            };

            instance
                .insert(db)
                .await
                .map_err(|e| AwdError::Database(e.to_string()))?;
        }
    }

    // Mark as deployed
    event_repo::update_status(db, awd_event.id, AwdEventStatus::Deployed)
        .await
        .map_err(|e| AwdError::Database(e.to_string()))?;

    info!("[Deploy] Event {} deployment structure prepared", event_id);

    Ok(())
}
