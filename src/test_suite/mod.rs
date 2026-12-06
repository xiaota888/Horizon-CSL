mod config_tests;
mod head_tests;
pub(crate) mod http_fixture;
pub(crate) mod network_tests;
mod p0_tests;
mod provider_tests;
mod resolver_tests;
mod runtime_tests;
mod security_tests;
mod server_profile_tests;
mod stability_tests;
pub(crate) mod tempfile;
mod texture_tests;
pub(crate) fn trust_local(config: &mut crate::config::Config, address: std::net::SocketAddr) {
    config
        .horizon_security
        .trusted_hosts
        .push(crate::security::HostTrust {
            host: address.ip().to_string(),
            ports: vec![address.port()],
            allow_http: true,
            allow_private: true,
            server_textures: false,
        });
}
