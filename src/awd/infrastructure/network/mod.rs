//! AWD host networking: WireGuard, firewall, conntrack.

pub mod runtime;

pub use runtime::{
    AwdNetworkRuntime, EventNetworkIdentity, EventNetworkPolicy, HostNetworkRuntime,
    NetworkObservedState, NoopNetworkRuntime, PeerIdentity, TeamNetworkIdentity,
    WireGuardDesiredState,
};

// Compatibility re-exports of the system command layer.
pub use crate::awd::system::{command, conntrack, firewall, wireguard};
