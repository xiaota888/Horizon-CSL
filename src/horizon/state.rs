// SPDX-License-Identifier: GPL-3.0-only
/// Keep 是失败/未知，Clear 是已确认不存在。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change<T> {
    Set(T),
    Clear,
    Keep,
}
impl<T> Change<T> {
    pub fn as_ref(&self) -> Option<&T> {
        if let Self::Set(v) = self {
            Some(v)
        } else {
            None
        }
    }
    pub fn into_texture(self) -> Option<T> {
        if let Self::Set(v) = self {
            Some(v)
        } else {
            None
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadResult<T> {
    Textures(T),
    NoTextures,
    NetworkFailure(String),
    ProfileFailure(String),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TextureFailure {
    Network(String),
    Profile(String),
    Policy(String),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerState<T> {
    pub slots: [Option<T>; 3],
}
impl<T> Default for PlayerState<T> {
    fn default() -> Self {
        Self {
            slots: [None, None, None],
        }
    }
}
impl<T> PlayerState<T> {
    pub fn apply(&mut self, result: LoadResult<[Change<T>; 3]>) {
        match result {
            LoadResult::Textures(changes) => {
                for (slot, change) in self.slots.iter_mut().zip(changes) {
                    match change {
                        Change::Set(v) => *slot = Some(v),
                        Change::Clear => *slot = None,
                        Change::Keep => {}
                    }
                }
            }
            LoadResult::NoTextures => self.slots = [None, None, None],
            _ => {}
        }
    }
}
pub fn revision_for<T: PartialEq>(before: &T, after: &T, previous: u64) -> u64 {
    if before == after {
        previous
    } else {
        previous.wrapping_add(1)
    }
}

/// Tab 与实体共享的连接皮肤表。未完成的刷新保留当前槽位。
pub fn update_tab_skin(
    skins: &mut std::collections::HashMap<u128, String>,
    uuid: u128,
    change: &Change<super::Texture>,
) -> bool {
    match change {
        Change::Set(skin) if skins.get(&uuid) != Some(&skin.location) => {
            skins.insert(uuid, skin.location.clone());
            true
        }
        Change::Clear => skins.remove(&uuid).is_some(),
        _ => false,
    }
}
#[cfg(not(target_arch = "wasm32"))]
thread_local! {static PREVIOUS:std::cell::RefCell<Option<(std::collections::HashMap<u128,String>,u64)>>=const{std::cell::RefCell::new(None)};}
#[cfg(not(target_arch = "wasm32"))]
pub fn begin_revision(skins: Vec<(u128, String)>, revision: u64) {
    PREVIOUS.with_borrow_mut(|p| *p = Some((skins.into_iter().collect(), revision)));
}
/// 最终表与回调入口逐项比较。宿主可能已先于 CSL 写入或删除同一项。
#[cfg(not(target_arch = "wasm32"))]
pub fn commit_tab_revision(
    skins: &std::collections::HashMap<u128, String>,
    current: u64,
    mut on_change: impl FnMut(u128, Option<&str>),
) -> u64 {
    let Some((before, revision)) = PREVIOUS.with_borrow_mut(Option::take) else {
        return current;
    };
    if &before == skins {
        return revision;
    }
    for (id, location) in skins {
        if before.get(id) != Some(location) {
            on_change(*id, Some(location));
        }
    }
    for id in before.keys() {
        if !skins.contains_key(id) {
            on_change(*id, None);
        }
    }
    revision.wrapping_add(1)
}

#[cfg(not(target_arch = "wasm32"))]
pub fn finish_revision(skins: Vec<(u128, String)>, current: u64) -> u64 {
    commit_tab_revision(&skins.into_iter().collect(), current, |_, _| {})
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tab_diagnostic_tests {
    use super::*;

    #[test]
    fn committed_changes_include_host_clear_and_emit_once_per_uuid() {
        use std::collections::HashMap;
        let mut map = HashMap::from([(1, "old".to_string()), (2, "old".into())]);
        let enter = |map: &HashMap<u128, String>, revision| {
            begin_revision(map.iter().map(|(k, v)| (*k, v.clone())).collect(), revision);
        };
        let mut events = Vec::new();
        enter(&map, 9);
        map.remove(&1);
        assert!(!update_tab_skin(&mut map, 1, &Change::Clear));
        map.insert(2, "new".into());
        map.insert(3, "joined".into());
        let rev = commit_tab_revision(&map, 14, |id, skin| {
            events.push((id, skin.map(str::to_owned)))
        });
        events.sort();
        assert_eq!(
            events,
            [
                (1, None),
                (2, Some("new".into())),
                (3, Some("joined".into()))
            ]
        );
        assert_eq!(rev, 10);
        enter(&map, rev);
        map.remove(&1);
        map.insert(3, "joined".into());
        assert_eq!(
            commit_tab_revision(&map, 17, |_, _| panic!("duplicate event")),
            10
        );
        enter(&map, 10);
        map.insert(1, "rejoined".into());
        assert_eq!(
            commit_tab_revision(&map, 10, |id, skin| assert_eq!(
                (id, skin),
                (1, Some("rejoined"))
            )),
            11
        );
    }

    #[test]
    fn tab_diagnostic_compares_visible_state_across_host_rewrite() {
        begin_revision(vec![(1, "own".into()), (2, "other".into())], 17);
        let map = [(1, "own".into()), (2, "other".into())]
            .into_iter()
            .collect();
        assert_eq!(
            commit_tab_revision(&map, 18, |_, _| panic!("intermediate state reported")),
            17
        );
        // 没有入口快照时不能把整个皮肤表当成新增。
        assert_eq!(
            commit_tab_revision(&map, 18, |_, _| panic!("missing baseline")),
            18
        );
    }
}
