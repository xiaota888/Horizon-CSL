// SPDX-License-Identifier: GPL-3.0-only
#[cfg(not(target_arch = "wasm32"))]
pub mod diagnostics;
pub mod hd_atlas;
pub mod hd_face;
#[cfg(not(target_arch = "wasm32"))]
pub mod head;
pub mod live_geometry;
#[cfg(not(target_arch = "wasm32"))]
pub mod pack_wings;
#[cfg(not(target_arch = "wasm32"))]
mod runtime;
pub mod server_profiles;
pub mod skin_geometry;
pub mod spectator;
pub mod state;
#[cfg(not(target_arch = "wasm32"))]
pub use runtime::{
    active_animations, cached, forget_player, java_provider_status, known_name, poll, poll_players, roster_head_skin,
    policy_frame, stop, texture_is_current,
};
use std::sync::Arc;
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Identity {
    pub uuid: u128,
    pub name: String,
    pub server: crate::profile::Profile,
    pub texture_property: Option<String>,
    pub texture_signature: Option<String>,
    pub revision: u64,
    pub epoch: u64,
    pub player: bool,
    pub head: bool,
    pub server_address: Option<String>,
}
impl Identity {
    pub fn new(uuid: u128, name: String) -> Self {
        Self {
            uuid,
            name,
            server: Default::default(),
            texture_property: None,
            texture_signature: None,
            revision: 0,
            epoch: server_profiles::epoch(),
            player: false,
            head: false,
            server_address: None,
        }
    }
}
#[cfg(not(target_arch = "wasm32"))]
impl Identity {
    pub(crate) fn uuid_only_head(&self) -> bool {
        self.head && self.name.is_empty() && self.texture_property.is_none()
    }

    pub fn texture_property(mut self, value: Option<&str>) -> crate::error::Result<Self> {
        if value.is_some_and(|s| s.len() > 65536) {
            return Err(crate::error::Error::Invalid(
                "textures 属性超过 64 KiB".into(),
            ));
        }
        self.texture_property = value.map(str::to_owned);
        Ok(self)
    }
}
#[derive(Clone)]
pub struct Texture {
    pub location: String,
    pub rgba: Arc<Vec<u8>>,
    pub hd: Option<Arc<hd_atlas::HdImage>>,
    pub animation: Option<Arc<crate::texture::cape_animation::Animation>>,
    pub elytra_pixels: bool,
}
#[derive(Clone)]
pub struct Ready {
    pub uuid: u128,
    pub skin: state::Change<Texture>,
    pub cape: state::Change<Texture>,
    pub elytra: state::Change<Texture>,
    pub slim: bool,
    pub ttl: u64,
    pub failures: [Option<state::TextureFailure>; 3],
    pub signed_skin: bool,
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) access: [Option<crate::profile::TextureAccess>; 3],
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) rejections: [Vec<crate::profile::Rejection>; 3],
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) rejected_server: [bool; 3],
}
impl Ready {
    pub fn empty(uuid: u128, ttl: u64) -> Self {
        Self {
            uuid,
            skin: state::Change::Clear,
            cape: state::Change::Clear,
            elytra: state::Change::Clear,
            slim: false,
            ttl,
            failures: [None, None, None],
            signed_skin: false,
            #[cfg(not(target_arch = "wasm32"))]
            access: Default::default(),
            #[cfg(not(target_arch = "wasm32"))]
            rejections: Default::default(),
            #[cfg(not(target_arch = "wasm32"))]
            rejected_server: [false; 3],
        }
    }
    pub fn merge(&mut self, next: Self) {
        use state::{Change, LoadResult, PlayerState};
        #[cfg(not(target_arch = "wasm32"))]
        let mut next = next;
        #[cfg(not(target_arch = "wasm32"))]
        for (index, (current, change)) in [
            (&mut self.skin, &mut next.skin),
            (&mut self.cape, &mut next.cape),
            (&mut self.elytra, &mut next.elytra),
        ].into_iter().enumerate() {
            let rejected = self.access[index].as_ref().is_some_and(|access| {
                (next.rejected_server[index] && access.purpose == crate::security::Purpose::ServerTexture)
                    || next.rejections[index].iter().any(|rejection| access.rejected_by(rejection))
            });
            if !rejected && matches!(change, Change::Set(_))
                && let (Some(previous), Some(incoming)) =
                    (self.access[index].as_ref(), next.access[index].as_mut())
                && previous.same_request(incoming, index == 1)
            {
                if index == 1 && let Some(frame) = incoming.inherit_revoked_cape_frame(previous) {
                    *change = Change::Set(frame);
                } else if (incoming.sidecar_unavailable && (previous.animation_fallback()
                    || current.as_ref().is_some_and(|texture| texture.animation.is_some())))
                    || (previous.would_restore_uncropped_sheet(incoming)
                        && change.as_ref().is_some_and(|texture| texture.animation.is_none()))
                {
                    // Keep a trusted animation on outage, or its previously cropped safe frame.
                    *change = Change::Keep;
                }
            }
            if matches!(change, Change::Keep) {
                if rejected {
                    *current = Change::Clear;
                    self.access[index] = None;
                    if index == 0 {
                        self.slim = false;
                        self.signed_skin = false;
                    }
                }
            } else {
                self.access[index] = next.access[index].clone();
            }
        }
        let skin_changed = !matches!(next.skin, Change::Keep);
        let mut state = PlayerState {
            slots: [
                self.skin.as_ref().cloned(),
                self.cape.as_ref().cloned(),
                self.elytra.as_ref().cloned(),
            ],
        };
        state.apply(LoadResult::Textures([next.skin, next.cape, next.elytra]));
        let [skin, cape, elytra] = state.slots;
        self.skin = skin.map_or(Change::Clear, Change::Set);
        self.cape = cape.map_or(Change::Clear, Change::Set);
        self.elytra = elytra.map_or(Change::Clear, Change::Set);
        if skin_changed {
            self.slim = next.slim;
            self.signed_skin = next.signed_skin;
        }
        self.ttl = next.ttl;
        self.failures = next.failures;
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn revalidate(
        &mut self,
        sources: &std::collections::HashSet<[u8; 32]>,
        game_profile: bool,
        enable_cape: bool,
        policy: &crate::security::Policy,
    ) -> [bool; 3] {
        use state::Change;
        let mut removed = [false; 3];
        for (index, slot) in [&mut self.skin, &mut self.cape, &mut self.elytra].into_iter().enumerate() {
            if slot.as_ref().is_some() && (!self.access[index].as_ref()
                .is_some_and(|access| access.allowed(sources, game_profile, policy)) || (index == 1 && !enable_cape))
            {
                *slot = Change::Clear;
                self.access[index] = None;
                removed[index] = true;
            } else if let Some(static_texture) = self.access[index].as_mut()
                .and_then(|access| access.revoke_sidecar(policy))
            {
                *slot = Change::Set(static_texture);
                removed[index] = true;
            }
        }
        if removed[0] {
            self.slim = false;
            self.signed_skin = false;
        }
        removed
    }
}

pub fn note_item_head(ready: bool) {
    static SEEN: std::sync::Once = std::sync::Once::new();
    static READY: std::sync::Once = std::sync::Once::new();
    SEEN.call_once(|| log::info!("物品头颅 Hook 已执行"));
    if ready {
        READY.call_once(|| log::info!("物品头颅已绑定 CSL 纹理"));
    }
}

pub fn note_missing_head_profile(keys: Vec<String>) {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| log::warn!("物品头颅缺少客户端 profile 组件；可见组件键：{keys:?}"));
}
