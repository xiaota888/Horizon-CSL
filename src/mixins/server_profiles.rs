fn server_profiles(packet: &C) {
    use horizon_csl::horizon::{diagnostics, server_profiles as profiles};
    horizon_csl::provider::install_signature_verifier(|der, message, signature| {
        horizon_protocol::rsa::RsaPublicKey::from_der(der).is_ok_and(|key| {
            key.verify(
                horizon_protocol::rsa::SignatureHash::Sha1,
                message,
                signature,
            )
        })
    });
    match packet {
        C::Login(_) => {
            profiles::clear();
            horizon_csl::horizon::hd_atlas::clear_animations();
            diagnostics::login(profiles::epoch());
        }
        C::Respawn(_) => profiles::world_changed(),
        C::PlayerInfoUpdate(p) if p.actions & 1 != 0 => {
            for entry in &p.entries {
                profiles::update(
                    p.actions,
                    entry.uuid,
                    entry.name.as_deref().unwrap_or(""),
                    entry
                        .properties
                        .iter()
                        .filter(|p| p.name == "textures")
                        .map(|p| profiles::Property {
                            name: p.name.clone(),
                            value: p.value.clone(),
                            signature: p.signature.clone(),
                        })
                        .collect(),
                );
            }
        }
        C::PlayerInfoRemove(p) => {
            for uuid in &p.uuids {
                profiles::remove(*uuid);
                horizon_csl::horizon::forget_player(*uuid);
            }
        }
        _ => {}
    }
}
