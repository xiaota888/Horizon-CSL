// SPDX-License-Identifier: GPL-3.0-only
use crate::security::public_ip;
use std::net::{IpAddr, Ipv6Addr, SocketAddr};

/// Numeric addresses bypass the host's SRV lookup. The session exposes no
/// connected peer for DNS names, so this path never resolves or shares names.
pub(super) fn public_connection_address(address: &str) -> bool {
    if address.contains('%') {
        return false;
    }
    if let Ok(socket) = address.parse::<SocketAddr>() {
        return socket.port() != 0 && public_ip(socket.ip());
    }
    if let Ok(ip) = address.parse::<IpAddr>() {
        return public_ip(ip);
    }
    address
        .strip_prefix('[')
        .and_then(|value| value.strip_suffix(']'))
        .and_then(|value| value.parse::<Ipv6Addr>().ok())
        .is_some_and(|ip| public_ip(IpAddr::V6(ip)))
}
