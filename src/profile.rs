// SPDX-License-Identifier: GPL-3.0-only
use serde::{Deserialize, Serialize};
#[cfg(not(target_arch = "wasm32"))]
mod providers;
#[cfg(not(target_arch = "wasm32"))]
mod plus_address;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod extensions;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod java_worker;
#[cfg(not(target_arch = "wasm32"))]
pub mod resolver;
#[cfg(not(target_arch = "wasm32"))]
mod textures;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use textures::{Rejection, TextureAccess};
#[cfg(not(target_arch = "wasm32"))]
mod work;

/// 无损携带会话服务器或物品传入的属性，验证策略由解析器决定。
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Property {
    pub name: String,
    pub value: String,
    pub signature: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Model {
    #[default]
    Classic,
    Slim,
    Auto,
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Profile {
    pub skin: Option<String>,
    pub cape: Option<String>,
    pub elytra: Option<String>,
    pub model: Model,
}
impl Profile {
    pub fn mix(&mut self, other: Self) {
        if self.skin.is_none() {
            self.skin = other.skin;
            self.model = other.model;
        }
        if self.cape.is_none() {
            self.cape = other.cape;
        }
        if self.elytra.is_none() {
            self.elytra = other.elytra;
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn full_with_elytra(&self) -> bool {
        self.full() && self.elytra.is_some()
    }
    pub fn full(&self) -> bool {
        self.skin.is_some() && self.cape.is_some()
    }
    pub fn empty(&self) -> bool {
        self.skin.is_none() && self.cape.is_none() && self.elytra.is_none()
    }
}
