// SPDX-License-Identifier: GPL-3.0-only
use std::{
    collections::VecDeque,
    sync::{Arc, Weak},
};

pub type Key = (String, String, bool);

pub struct Cache<T> {
    revision: (u64, u64),
    entries: VecDeque<(Key, T)>,
}

impl<T> Default for Cache<T> {
    fn default() -> Self {
        Self {
            revision: (0, 0),
            entries: VecDeque::new(),
        }
    }
}

impl<T: Clone> Cache<T> {
    pub fn get_or_build(
        &mut self,
        revision: (u64, u64),
        key: Key,
        build: impl FnOnce() -> Option<T>,
    ) -> Option<T> {
        self.get_or_build_ref(revision, (&key.0, &key.1, key.2), build)
    }

    pub fn get_or_build_ref(
        &mut self,
        revision: (u64, u64),
        key: (&str, &str, bool),
        build: impl FnOnce() -> Option<T>,
    ) -> Option<T> {
        self.lookup(revision, key, |value| Some(value.clone()), build, T::clone)
    }
}

// Mob owns the live model. A world transition or a despawn can therefore
// release the mesh immediately, even when no further HD model is requested.
impl<T> Cache<Weak<T>> {
    pub fn live_model(
        &mut self,
        revision: (u64, u64),
        key: (&str, &str, bool),
        build: impl FnOnce() -> Option<Arc<T>>,
    ) -> Option<Arc<T>> {
        self.lookup(revision, key, Weak::upgrade, build, Arc::downgrade)
    }
}

impl<T> Cache<T> {
    fn lookup<U>(
        &mut self,
        revision: (u64, u64),
        key: (&str, &str, bool),
        load: impl Fn(&T) -> Option<U>,
        build: impl FnOnce() -> Option<U>,
        store: impl FnOnce(&U) -> T,
    ) -> Option<U> {
        if self.revision != revision {
            self.entries.clear();
            self.revision = revision;
        }
        let matches = |(k, _): &(Key, T)| (k.0.as_str(), k.1.as_str(), k.2) == key;
        if let Some(entry) = self.entries.back().filter(|e| matches(e)) {
            if let Some(value) = load(&entry.1) {
                return Some(value);
            }
        }
        if let Some(index) = self.entries.iter().position(matches) {
            let entry = self.entries.remove(index)?;
            if let Some(value) = load(&entry.1) {
                self.entries.push_back(entry);
                return Some(value);
            }
        }
        let value = build()?;
        if self.entries.len() == 24 {
            self.entries.pop_front();
        }
        self.entries
            .push_back(((key.0.to_owned(), key.1.to_owned(), key.2), store(&value)));
        Some(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_mesh_follows_last_owner_across_skin_changes_and_reload() {
        let mut cache = Cache::default();
        let k = ("shared", "player", true);
        let a = cache
            .live_model((1, 1), k, || Some(Arc::new(vec![1; 1024])))
            .unwrap();
        let b = cache
            .live_model((1, 1), k, || panic!("duplicate build"))
            .unwrap();
        let old = Arc::downgrade(&a);
        drop(a);
        assert!(Arc::ptr_eq(&b, &old.upgrade().unwrap()));
        let reloaded = cache
            .live_model((1, 2), k, || Some(Arc::new(vec![2])))
            .unwrap();
        drop(b);
        assert!(old.upgrade().is_none());
        let newest = Arc::downgrade(&reloaded);
        drop(reloaded);
        assert!(newest.upgrade().is_none());
        assert!(cache.live_model((1, 2), k, || None).is_none());
        assert!(cache.entries.is_empty());
    }
    #[test]
    fn hd_mask_preserves_subpixel_alpha_and_logical_uv() {
        let mut pixels = image::RgbaImage::new(256, 256);
        pixels.get_pixel_mut(129, 65)[3] = 127;
        let image = crate::horizon::hd_atlas::HdImage::from_processed(pixels, false).unwrap();
        let (size, rgba) = image.geometry_pixels();
        assert_eq!(size, 256);
        assert_eq!(rgba.as_ptr(), image.rgba.as_ptr());
        for (x, y, alpha) in [(128, 64, 0), (129, 64, 0), (128, 65, 0), (129, 65, 127)] {
            assert_eq!(rgba[(y * size + x) * 4 + 3], alpha);
        }
    }

    #[test]
    fn model_content_session_and_atlas_revision_isolate_geometry() {
        let mut cache = Cache::default();
        let key = |texture: &str, slim| (texture.to_owned(), "player".into(), slim);
        assert_eq!(
            cache.get_or_build((1, 2), key("hd1", false), || Some(1)),
            Some(1)
        );
        assert_eq!(
            cache.get_or_build((1, 2), key("hd1", false), || None),
            Some(1)
        );
        assert_eq!(
            cache.get_or_build((1, 2), key("hd1", true), || Some(2)),
            Some(2)
        );
        assert_eq!(
            cache.get_or_build((1, 2), key("hd2", true), || Some(3)),
            Some(3)
        );
        for i in 0..24 {
            cache.get_or_build((1, 2), key(&format!("new{i}"), false), || Some(i));
        }
        assert_eq!(cache.entries.len(), 24);
        assert_eq!(cache.get_or_build((1, 2), key("hd1", false), || None), None);
        assert_eq!(
            cache.get_or_build((2, 2), key("new0", false), || Some(9)),
            Some(9)
        );
        assert_eq!(
            cache.get_or_build((2, 3), key("new0", false), || None),
            None
        );
    }
    #[test]
    fn borrowed_keys_keep_hot_models_and_rebuild_only_after_invalidation() {
        let mut misses = 0;
        let mut cache = Cache::default();
        for generation in 0..2 {
            for _ in 0..100 {
                for skin in ["skin-a", "skin-b", "skin-c"] {
                    for slim in [false, true] {
                        let result =
                            cache.get_or_build_ref((generation, 0), (skin, "player", slim), || {
                                misses += 1;
                                Some((skin, slim))
                            });
                        assert_eq!(result, Some((skin, slim)));
                    }
                }
            }
        }
        assert_eq!(misses, 12);
    }
}
