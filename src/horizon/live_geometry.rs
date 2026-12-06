// SPDX-License-Identifier: GPL-3.0-only
use std::{
    cell::Cell,
    collections::HashMap,
    sync::{Arc, Weak},
    time::{Duration, Instant},
};

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct GeometryStats {
    pub active: usize,
    pub polygon_capacity_bytes: usize,
    pub hits: u64,
    pub builds: u64,
    pub failed_builds: u64,
    pub collected: u64,
    pub generation_changes: u64,
}
struct Entry<T> {
    kind: String,
    slim: bool,
    generation: u64,
    model: Weak<T>,
    bytes: usize,
}
/// One weak index entry per live texture/model/generation. Only the host owns the mesh.
pub struct LiveModels<T> {
    by_skin: HashMap<String, Vec<Entry<T>>>,
    revision: Option<(u64, u64)>,
    stats: GeometryStats,
}
impl<T> Default for LiveModels<T> {
    fn default() -> Self {
        Self {
            by_skin: HashMap::new(),
            revision: None,
            stats: GeometryStats::default(),
        }
    }
}
impl<T> LiveModels<T> {
    pub fn get_or_build(
        &mut self,
        revision: (u64, u64),
        key: (&str, &str, bool),
        build: impl FnOnce() -> Option<Arc<T>>,
        byte_capacity: impl FnOnce(&T) -> usize,
    ) -> Option<Arc<T>> {
        if self.revision != Some(revision) {
            if self.revision.is_some() {
                self.stats.generation_changes += 1;
            }
            self.revision = Some(revision);
        }
        let generation = self.stats.generation_changes;
        if let Some(model) = self.by_skin.get(key.0).and_then(|variants| {
            variants
                .iter()
                .rev()
                .filter(|e| e.generation == generation && e.slim == key.2 && e.kind == key.1)
                .find_map(|e| e.model.upgrade())
        }) {
            self.stats.hits += 1;
            return Some(model);
        }
        let Some(model) = build() else {
            self.stats.failed_builds += 1;
            return None;
        };
        // Sweep on churn even when the renderer is temporarily not ticking.
        if self.stats.builds % 24 == 0 {
            self.snapshot();
        }
        self.by_skin
            .entry(key.0.to_owned())
            .or_default()
            .push(Entry {
                kind: key.1.to_owned(),
                slim: key.2,
                generation,
                model: Arc::downgrade(&model),
                bytes: byte_capacity(&model),
            });
        self.stats.builds += 1;
        Some(model)
    }
    pub fn snapshot(&mut self) -> GeometryStats {
        let s = &mut self.stats;
        s.active = 0;
        s.polygon_capacity_bytes = 0;
        self.by_skin.retain(|_, entries| {
            entries.retain(|e| {
                if e.model.strong_count() == 0 {
                    s.collected += 1;
                    false
                } else {
                    s.active += 1;
                    s.polygon_capacity_bytes += e.bytes;
                    true
                }
            });
            !entries.is_empty()
        });
        if self.by_skin.capacity() > 128 && self.by_skin.len() < self.by_skin.capacity() / 4 {
            self.by_skin.shrink_to_fit();
        }
        *s
    }
}

// Native Part belongs to the host. Register a typed, noncapturing callback on its render thread.
thread_local! {
    static OBSERVER:Cell<Option<fn()->GeometryStats>>=const{Cell::new(None)};
    static LAST_SAMPLE:Cell<Option<Instant>>=const{Cell::new(None)};
    static IN_FLIGHT: std::cell::RefCell<Vec<Arc<dyn std::any::Any>>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

// 原版在 update_remote_skins 中先替换 Mob 的模型。仅跨这一次调用保活，
// 让 RETURN 阶段能从弱索引找回原网格；换肤、离开或早退之后均释放。
pub fn hold_during_update<T: 'static>(models: impl Iterator<Item = Arc<T>>) {
    IN_FLIGHT.with_borrow_mut(|pins| {
        pins.clear();
        pins.extend(models.map(|model| model as Arc<dyn std::any::Any>));
    });
}

pub struct UpdateFinished;
impl Drop for UpdateFinished {
    fn drop(&mut self) {
        IN_FLIGHT.with_borrow_mut(|pins| pins.clear());
    }
}
pub fn register(observer: fn() -> GeometryStats) {
    OBSERVER.set(Some(observer));
}
pub fn frame_sample() -> Option<GeometryStats> {
    let observe = OBSERVER.get()?;
    let now = Instant::now();
    if LAST_SAMPLE
        .get()
        .is_some_and(|last| now.duration_since(last) < Duration::from_secs(2))
    {
        return None;
    }
    LAST_SAMPLE.set(Some(now));
    Some(observe())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transient_host_replacement_preserves_mesh_until_return() {
        let mut cache = LiveModels::default();
        let key = ("hd", "player", true);
        let model = cache.get_or_build((1, 1), key, || Some(Arc::new(7)), |_| 96).unwrap();
        let weak = Arc::downgrade(&model);
        hold_during_update(std::iter::once(model));
        {
            let _finish = UpdateFinished;
            let restored = cache.get_or_build((1, 1), key, || panic!("duplicate mesh"), |_| 96).unwrap();
            assert!(Arc::ptr_eq(&restored, &weak.upgrade().unwrap()));
        }
        assert!(weak.upgrade().is_none());
        assert_eq!(cache.snapshot().active, 0);
    }
    #[test]
    fn live_keys_survive_rotation_and_old_generations_remain_accounted_until_drop() {
        let mut cache = LiveModels::default();
        let mut owners = Vec::new();
        for i in 0..64 {
            let k = i.to_string();
            owners.push(
                cache
                    .get_or_build((1, 1), (&k, "player", false), || Some(Arc::new(i)), |_| 128)
                    .unwrap(),
            );
        }
        for (i, a) in owners.iter().enumerate() {
            let k = i.to_string();
            let b = cache
                .get_or_build(
                    (1, 1),
                    (&k, "player", false),
                    || panic!("rebuilt active mesh"),
                    |_| panic!(),
                )
                .unwrap();
            assert!(Arc::ptr_eq(a, &b));
        }
        let fresh = cache
            .get_or_build(
                (1, 2),
                ("0", "player", false),
                || Some(Arc::new(0)),
                |_| 256,
            )
            .unwrap();
        assert!(!Arc::ptr_eq(&fresh, &owners[0]));
        let s = cache.snapshot();
        assert_eq!(
            (s.hits, s.builds, s.active, s.polygon_capacity_bytes),
            (64, 65, 65, 64 * 128 + 256)
        );
        drop(owners);
        assert_eq!(cache.snapshot().polygon_capacity_bytes, 256);
        drop(fresh);
        let s = cache.snapshot();
        assert_eq!(
            (s.collected, s.active, s.polygon_capacity_bytes),
            (65, 0, 0)
        );
    }
}
