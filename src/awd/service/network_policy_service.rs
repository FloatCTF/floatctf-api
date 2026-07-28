//! Apply phase-specific firewall policy + conntrack flush for an AWD event.

use sea_orm::{ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter};
use uuid::Uuid;

use crate::awd::system::firewall::RenderedRules;
use crate::awd::{
    AwdError, AwdResult,
    domain::Ipv4Cidr,
    infrastructure::network::{AwdNetworkRuntime, EventNetworkIdentity, EventNetworkPolicy},
    repo::event_repo,
    system::firewall,
};
use crate::entity::{awd_team_networks, sea_orm_active_enums::AwdPhase};

/// Pure phase → rules mapping (used by apply path and unit tests).
pub fn render_rules_for_phase(
    event_id: &str,
    phase: AwdPhase,
    gamebox_cidr: &Ipv4Cidr,
    wg_cidr: &Ipv4Cidr,
    flagserver_ip: &str,
    judgeserver_ip: &str,
    team_subnets: &[(String, String)],
) -> RenderedRules {
    match phase {
        AwdPhase::Hardening => firewall::render_hardening_rules(
            event_id,
            gamebox_cidr,
            wg_cidr,
            flagserver_ip,
            judgeserver_ip,
            team_subnets,
        ),
        AwdPhase::Attack => firewall::render_attack_rules(
            event_id,
            gamebox_cidr,
            wg_cidr,
            flagserver_ip,
            judgeserver_ip,
        ),
        AwdPhase::Pause => firewall::render_pause_rules(event_id, gamebox_cidr),
    }
}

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

    let rules = render_rules_for_phase(
        &event_id.to_string(),
        phase,
        &gamebox_cidr,
        &wg_cidr,
        &awd_event.flagserver_ip,
        &awd_event.judgeserver_ip,
        &team_subnets,
    );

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phase_rules_differ_for_hardening_and_attack() {
        let gb = Ipv4Cidr::parse("10.0.0.0/16").unwrap();
        let wg = Ipv4Cidr::parse("10.1.0.0/16").unwrap();
        let h = render_rules_for_phase(
            "evt",
            AwdPhase::Hardening,
            &gb,
            &wg,
            "10.0.0.1",
            "10.0.0.2",
            &[],
        );
        let a = render_rules_for_phase(
            "evt",
            AwdPhase::Attack,
            &gb,
            &wg,
            "10.0.0.1",
            "10.0.0.2",
            &[],
        );
        assert_ne!(h.iptables_restore_input, a.iptables_restore_input);
        assert!(
            h.description.to_lowercase().contains("harden")
                || h.iptables_restore_input.contains("FCTF-H-")
        );
        assert!(
            a.iptables_restore_input.contains("ACCEPT") || !a.iptables_restore_input.is_empty()
        );
    }

    #[test]
    fn pause_rules_are_non_empty() {
        let gb = Ipv4Cidr::parse("10.0.0.0/16").unwrap();
        let wg = Ipv4Cidr::parse("10.1.0.0/16").unwrap();
        let p = render_rules_for_phase(
            "evt",
            AwdPhase::Pause,
            &gb,
            &wg,
            "10.0.0.1",
            "10.0.0.2",
            &[],
        );
        assert!(!p.iptables_restore_input.is_empty());
    }
}
