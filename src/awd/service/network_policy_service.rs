//! Apply phase-specific firewall policy + conntrack flush for an AWD event.

use sea_orm::{ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter};
use uuid::Uuid;

use crate::awd::{
    AwdError, AwdResult,
    domain::Ipv4Cidr,
    infrastructure::network::{AwdNetworkRuntime, EventNetworkIdentity, EventNetworkPolicy},
    repo::event_repo,
    system::firewall,
};
use crate::entity::{awd_team_networks, sea_orm_active_enums::AwdPhase};

/// Render and apply the network policy for the event's current (or given) phase.
pub async fn apply_phase_policy(
    db: &DatabaseConnection,
    network: &dyn AwdNetworkRuntime,
    event_id: Uuid,
    phase: AwdPhase,
) -> AwdResult<()> {
    let awd_event = event_repo::find_by_event_id(db, event_id)
        .await
        .map_err(|e| AwdError::Database(e.to_string()))?
        .ok_or_else(|| AwdError::NotFound("AWD event not found".into()))?;

    let gamebox_cidr = Ipv4Cidr::parse(&awd_event.gamebox_cidr)
        .map_err(|e| AwdError::Validation(e.to_string()))?;
    let wg_cidr = Ipv4Cidr::parse(&awd_event.wireguard_cidr)
        .map_err(|e| AwdError::Validation(e.to_string()))?;

    let team_nets = awd_team_networks::Entity::find()
        .filter(awd_team_networks::Column::EventId.eq(event_id))
        .all(db)
        .await
        .map_err(|e| AwdError::Database(e.to_string()))?;
    let team_subnets: Vec<(String, String)> = team_nets
        .into_iter()
        .map(|t| (t.team_id.to_string(), t.gamebox_subnet))
        .collect();

    let rules = match phase {
        AwdPhase::Hardening => firewall::render_hardening_rules(
            &event_id.to_string(),
            &gamebox_cidr,
            &wg_cidr,
            &awd_event.flagserver_ip,
            &awd_event.judgeserver_ip,
            &team_subnets,
        ),
        AwdPhase::Attack => firewall::render_attack_rules(
            &event_id.to_string(),
            &gamebox_cidr,
            &wg_cidr,
            &awd_event.flagserver_ip,
            &awd_event.judgeserver_ip,
        ),
        AwdPhase::Pause => firewall::render_pause_rules(&event_id.to_string(), &gamebox_cidr),
    };

    if let Err(e) = network
        .apply_policy(EventNetworkPolicy {
            event_id,
            rules,
            dry_run: false,
        })
        .await
    {
        // On failure, keep previous rules (HostNetworkRuntime rolls back) and surface error.
        return Err(e);
    }

    // Conntrack flush on phase change so established flows cannot bypass new policy.
    let _ = network
        .clear_event_connections(EventNetworkIdentity {
            event_id,
            gamebox_cidr: awd_event.gamebox_cidr.clone(),
        })
        .await;

    Ok(())
}
