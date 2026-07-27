//! AWD system layer — encapsulates all privileged command execution.
//!
//! # Safety
//!
//! This module is the ONLY place where system commands (iptables, wg, ip, conntrack)
//! may be executed. All external command parameters must use structured argument
//! passing — never shell string concatenation.

// Phase 5 sub-modules will be added here:
// pub mod command;
// pub mod wireguard;
// pub mod firewall;
// pub mod conntrack;
