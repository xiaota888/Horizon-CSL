// SPDX-License-Identifier: GPL-3.0-only
//! f1bb66f packets/play/player_info.rs: ADD_PLAYER=bit 0; 其他动作不携带属性。
pub use crate::profile::Property;
use std::{
    collections::{HashMap, VecDeque},
    sync::{Mutex, OnceLock},
};
pub const ADD_PLAYER: u8 = 0x01;
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Snapshot {
    pub name: String,
    pub property: Option<Property>,
    pub revision: u64,
    pub epoch: u64,
}
#[derive(Default)]
pub struct ProfileTable {
    players: HashMap<u128, Snapshot>,
    departed: VecDeque<u128>,
    epoch: u64,
    serial: u64,
}
impl ProfileTable {
    pub fn epoch(&self) -> u64 {
        self.epoch
    }
    pub fn get(&self, id: u128) -> Option<Snapshot> {
        self.players.get(&id).cloned()
    }
    pub fn update(&mut self, actions: u8, id: u128, name: &str, properties: Vec<Property>) {
        if actions & ADD_PLAYER == 0 {
            return;
        }
        self.departed.retain(|uuid| *uuid != id);
        let property = properties.into_iter().find(|p| p.name == "textures");
        // 超限使新 Profile 失效，不能静默沿用旧值。
        let property = property.map(|mut p| {
            if p.value.len() > 65536 || p.signature.as_ref().is_some_and(|s| s.len() > 8192) {
                p.value = "!oversize-property".into();
                p.signature = None;
            }
            p
        });
        if self
            .players
            .get(&id)
            .is_some_and(|p| p.name == name && p.property == property)
        {
            return;
        }
        self.serial = self.serial.wrapping_add(1);
        if !self.players.contains_key(&id) && self.players.len() >= 512 {
            if let Some(id) = self
                .players
                .iter()
                .min_by_key(|(_, p)| p.revision)
                .map(|(id, _)| *id)
            {
                self.players.remove(&id);
            }
        }
        self.players.insert(
            id,
            Snapshot {
                name: name.to_owned(),
                property,
                revision: self.serial,
                epoch: self.epoch,
            },
        );
    }
    pub fn remove(&mut self, id: u128) {
        if !self.departed.contains(&id) {
            if self.departed.len() == 1024 {
                self.departed.pop_front();
            }
            self.departed.push_back(id);
        }
        if self.players.remove(&id).is_some() {
            self.serial = self.serial.wrapping_add(1);
        }
    }
    pub fn login(&mut self) {
        self.players.clear();
        self.departed.clear();
        self.epoch = self.epoch.wrapping_add(1);
        self.serial = self.serial.wrapping_add(1);
    }
    pub fn world_changed(&mut self) {
        self.epoch = self.epoch.wrapping_add(1);
        for p in self.players.values_mut() {
            p.epoch = self.epoch;
        }
    }
    pub fn len(&self) -> usize {
        self.players.len()
    }

    pub fn left(&self, uuid: u128) -> bool {
        self.departed.contains(&uuid)
    }
}
static PROFILES: OnceLock<Mutex<ProfileTable>> = OnceLock::new();
pub fn update(actions: u8, id: u128, name: &str, properties: Vec<Property>) {
    if let Ok(mut t) = PROFILES.get_or_init(Default::default).lock() {
        #[cfg(not(target_arch = "wasm32"))]
        let before = t.serial;
        t.update(actions, id, name, properties);
        #[cfg(not(target_arch = "wasm32"))]
        if t.serial != before
            && let Some(row) = t.players.get(&id)
        {
            super::diagnostics::roster_add(actions, id, row);
        }
    }
}
pub fn snapshot(id: u128) -> Option<Snapshot> {
    PROFILES.get()?.try_lock().ok()?.get(id)
}
pub fn left(id: u128) -> bool {
    PROFILES.get().and_then(|t| t.lock().ok()).is_some_and(|t| t.left(id))
}
pub fn epoch() -> u64 {
    PROFILES
        .get()
        .and_then(|t| t.lock().ok().map(|t| t.epoch()))
        .unwrap_or(0)
}
pub fn remove(id: u128) {
    if let Some(t) = PROFILES.get() {
        if let Ok(mut t) = t.lock() {
            #[cfg(not(target_arch = "wasm32"))]
            let before = t.serial;
            t.remove(id);
            #[cfg(not(target_arch = "wasm32"))]
            if t.serial != before {
                super::diagnostics::roster_remove(id, t.epoch());
            }
        }
    }
}
pub fn clear() {
    if let Ok(mut t) = PROFILES.get_or_init(Default::default).lock() {
        t.login();
    }
}
pub fn world_changed() {
    if let Some(t) = PROFILES.get() {
        if let Ok(mut t) = t.lock() {
            t.world_changed();
        }
    }
}
// 旧入口仅保留调用兼容，Native Hook 使用完整 Property。
pub fn remember(id: u128, value: Option<&str>) {
    update(
        ADD_PLAYER,
        id,
        "",
        value
            .filter(|v| v.len() <= 65536)
            .map(|v| Property {
                name: "textures".into(),
                value: v.into(),
                signature: None,
            })
            .into_iter()
            .collect(),
    );
}
pub fn get(id: u128) -> Option<String> {
    snapshot(id)?.property.map(|p| p.value)
}

#[test]
fn departed_roster_rows_cannot_be_restored_by_late_level_entities() {
    let mut table = ProfileTable::default();
    table.update(ADD_PLAYER, 42, "Alex", Vec::new());
    table.remove(42);
    assert!(table.left(42));
    assert!(table.get(42).is_none());
    table.update(0x08, 42, "Alex", Vec::new());
    table.world_changed();
    assert!(table.left(42));
    table.update(ADD_PLAYER, 42, "Alex", Vec::new());
    assert!(!table.left(42));
    assert!(table.get(42).is_some());
    table.remove(42);
    table.login();
    assert!(!table.left(42));
}
#[cfg(test)]
pub fn len() -> usize {
    PROFILES
        .get()
        .and_then(|t| {
            t.lock()
                .ok()
                .map(|t| t.players.values().filter(|p| p.property.is_some()).count())
        })
        .unwrap_or(0)
}
