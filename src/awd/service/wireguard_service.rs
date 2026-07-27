//! WireGuard interface and peer management.
//!
//! # Key architecture
//!
//! - One WireGuard interface per AWD event
//! - Peers are per-user (each team member gets their own peer)
//! - Client config uses split tunneling (GameBox CIDR + team WireGuard subnet)
//! - Database is the authoritative source — platform recovers from DB on restart

use crate::awd::{
    AwdError, AwdResult,
    domain::Ipv4Cidr,
    repo::wireguard_repo,
};
use sea_orm::DatabaseConnection;
use uuid::Uuid;

/// Generate a complete WireGuard client configuration.
pub fn build_client_config(
    peer_ip: &str,
    peer_private_key: &str,
    server_public_key: &str,
    server_endpoint: &str,
    server_port: u16,
    gamebox_cidr: &str,
    team_wg_subnet: &str,
) -> String {
    format!(
        r#"[Interface]
Address = {peer_ip}/32
PrivateKey = {peer_private_key}

[Peer]
PublicKey = {server_public_key}
Endpoint = {server_endpoint}:{server_port}
AllowedIPs = {gamebox_cidr}, {team_wg_subnet}
PersistentKeepalive = 25
"#
    )
}

/// Allocate the next available host address from a team's WireGuard subnet.
/// Returns the /32 address string.
pub fn allocate_peer_ip(
    wireguard_subnet: &Ipv4Cidr,
    next_host: u32,
) -> AwdResult<(String, u32)> {
    let ip = wireguard_subnet
        .nth_host(next_host)
        .ok_or_else(|| AwdError::Network(format!(
            "WireGuard subnet {} exhausted at host index {}",
            wireguard_subnet.to_string(), next_host
        )))?;
    Ok((format!("{}/32", ip), next_host + 1))
}

/// Load all active peers for an event from DB and return their configs.
pub async fn load_active_peers(
    db: &DatabaseConnection,
    event_id: Uuid,
) -> AwdResult<Vec<crate::entity::awd_wireguard_peers::Model>> {
    wireguard_repo::find_active_peers_by_event(db, event_id)
        .await
        .map_err(|e| AwdError::Database(e.to_string()))
}

/// Revoke a peer (disables the WireGuard tunnel for that user).
pub async fn revoke_peer(
    db: &DatabaseConnection,
    peer_id: Uuid,
) -> AwdResult<()> {
    wireguard_repo::revoke_peer(db, peer_id)
        .await
        .map_err(|e| AwdError::Database(e.to_string()))
}

/// Rotate a peer's keys while preserving the assigned IP.
pub async fn rotate_peer_keys(
    db: &DatabaseConnection,
    peer_id: Uuid,
    new_public_key: &str,
    private_key_ciphertext: &[u8],
    private_key_nonce: &[u8],
) -> AwdResult<()> {
    wireguard_repo::rotate_peer(
        db,
        peer_id,
        new_public_key,
        private_key_ciphertext,
        private_key_nonce,
    )
    .await
    .map_err(|e| AwdError::Database(e.to_string()))
}
