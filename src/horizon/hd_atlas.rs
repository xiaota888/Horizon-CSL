// SPDX-License-Identifier: GPL-3.0-only
use crate::texture::cape_animation::{Animation, Sample};
use std::{
    collections::{HashMap, HashSet},
    sync::atomic::{AtomicUsize, Ordering},
    sync::{Arc, Mutex, Weak},
};

pub const SLOT_SIZE: u32 = 256;
pub const SLOT_COUNT: usize = 12;
pub const LARGE_SLOT_SIDES: [u32; 3] = [512, 1024, 2048];
pub const TOTAL_SLOTS: usize = SLOT_COUNT + 6;
pub const MAX_TEXTURE_SIDE: u32 = LARGE_SLOT_SIDES[2];
pub const EXTRA_LARGE_SLOT: usize = TOTAL_SLOTS - 1;
const LARGE_PIXEL_BUDGET: usize = 64 * 1024 * 1024;
static LARGE_PIXELS: AtomicUsize = AtomicUsize::new(0);

#[cfg(test)]
thread_local! {
    static TEST_LARGE_BUDGET: std::cell::Cell<usize> = const {
        std::cell::Cell::new(LARGE_PIXEL_BUDGET)
    };
    static TEST_LARGE_PIXELS: std::cell::RefCell<Option<Arc<AtomicUsize>>> = const {
        std::cell::RefCell::new(None)
    };
}

#[cfg(test)]
#[derive(Default)]
pub(crate) struct IsolatedLargeBudget(Arc<AtomicUsize>);

#[cfg(test)]
impl IsolatedLargeBudget {
    pub(crate) fn run<T>(&self, action: impl FnOnce() -> T) -> T {
        struct Restore(Option<Arc<AtomicUsize>>);
        impl Drop for Restore {
            fn drop(&mut self) {
                TEST_LARGE_PIXELS.with(|counter| counter.replace(self.0.take()));
            }
        }

        // 同一测试的请求共享计数，独立于其他并行测试。
        let _restore =
            Restore(TEST_LARGE_PIXELS.with(|counter| counter.replace(Some(Arc::clone(&self.0)))));
        action()
    }
}

#[cfg(test)]
pub(crate) fn with_large_budget<T>(limit: usize, action: impl FnOnce() -> T) -> T {
    struct Restore<'a>(&'a std::cell::Cell<usize>, usize);
    impl Drop for Restore<'_> {
        fn drop(&mut self) {
            self.0.set(self.1);
        }
    }
    TEST_LARGE_BUDGET.with(|budget| {
        let _restore = Restore(budget, budget.replace(limit));
        action()
    })
}

pub fn slot_key(slot: usize) -> String {
    format!("horizon_csl:gui/skin_slots/{slot}")
}

pub fn slot_size(slot: usize) -> u32 {
    if slot < SLOT_COUNT {
        SLOT_SIZE
    } else if slot < SLOT_COUNT + 2 {
        512
    } else if slot < SLOT_COUNT + 5 {
        1024
    } else {
        MAX_TEXTURE_SIDE
    }
}

pub struct HdImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub fractional_alpha: bool,
    large_bytes: usize,
    #[cfg(test)]
    test_large_pixels: Option<Arc<AtomicUsize>>,
}

impl HdImage {
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn for_animation(image: image::RgbaImage, animation: &Animation) -> Self {
        Self {
            width: animation.width,
            height: animation.height,
            rgba: image.into_raw(),
            fractional_alpha: animation.fractional_alpha,
            large_bytes: 0,
            #[cfg(test)]
            test_large_pixels: None,
        }
    }
    pub(crate) fn keeps_hd((width, height): (u32, u32), cape: bool) -> bool {
        let supported = if cape {
            crate::texture::java_static_cape_layout((width, height))
                || (width >= 64 && width % 64 == 0 && height >= 32 && height % 32 == 0)
        } else {
            width >= 64 && width % 64 == 0 && height == width
        };
        supported && (width, height) != (64, if cape { 32 } else { 64 })
    }

    pub fn from_processed(image: image::RgbaImage, cape: bool) -> Option<Self> {
        let (width, height) = image.dimensions();
        if !Self::keeps_hd((width, height), cape) {
            return None;
        }
        let side = width.max(height);
        let image = if side > MAX_TEXTURE_SIDE {
            let scale = |length| {
                (u64::from(length) * u64::from(MAX_TEXTURE_SIDE)).div_ceil(u64::from(side)) as u32
            };
            image::imageops::resize(
                &image, scale(width), scale(height), image::imageops::FilterType::Nearest,
            )
        } else {
            image
        };
        let (width, height) = image.dimensions();
        let rgba = image.into_raw();
        let large_bytes = if width.max(height) > SLOT_SIZE {
            rgba.len()
        } else {
            0
        };
        #[cfg(test)]
        let test_large_pixels = TEST_LARGE_PIXELS.with(|counter| counter.borrow().clone());
        if large_bytes != 0 {
            #[cfg(test)]
            let limit = TEST_LARGE_BUDGET.get();
            #[cfg(not(test))]
            let limit = LARGE_PIXEL_BUDGET;
            #[cfg(test)]
            let counter = test_large_pixels.as_deref().unwrap_or(&LARGE_PIXELS);
            #[cfg(not(test))]
            let counter = &LARGE_PIXELS;
            counter
                .try_update(Ordering::AcqRel, Ordering::Acquire, |used| {
                    used.checked_add(large_bytes)
                        .filter(|next| *next <= limit)
                })
                .ok()?;
        }
        let fractional_alpha = has_fractional_alpha(&rgba);
        Some(Self {
            width,
            height,
            rgba,
            fractional_alpha,
            large_bytes,
            #[cfg(test)]
            test_large_pixels,
        })
    }

    pub fn geometry_pixels(&self) -> (usize, &[u8]) {
        (self.width as usize, &self.rgba)
    }
}

impl Drop for HdImage {
    fn drop(&mut self) {
        if self.large_bytes != 0 {
            #[cfg(test)]
            let counter = self.test_large_pixels.as_deref().unwrap_or(&LARGE_PIXELS);
            #[cfg(not(test))]
            let counter = &LARGE_PIXELS;
            counter.fetch_sub(self.large_bytes, Ordering::AcqRel);
        }
    }
}

pub fn has_fractional_alpha(rgba: &[u8]) -> bool {
    rgba.chunks_exact(4)
        .any(|pixel| (1..255).contains(&pixel[3]))
}

#[derive(Default)]
struct Slots {
    revision: u64,
    owners: [Option<String>; TOTAL_SLOTS],
    kept: [bool; TOTAL_SLOTS],
    drawn: [bool; TOTAL_SLOTS],
    presented: [Option<Sample>; TOTAL_SLOTS],
    composed: [bool; TOTAL_SLOTS],
}

impl Slots {
    fn promotion_slot(
        &self, revision: u64, location: &str, tier: u32, available: impl Fn(usize) -> bool,
    ) -> bool {
        if revision < self.revision {
            return false;
        }
        let mut eligible = (0..TOTAL_SLOTS).filter(|&slot| slot_size(slot) == tier && available(slot));
        if revision > self.revision {
            return eligible.next().is_some();
        }
        if let Some(slot) = self.owners.iter().position(|key| key.as_deref() == Some(location)) {
            return slot_size(slot) == tier && available(slot);
        }
        eligible.any(|slot| self.owners[slot].is_none() || !self.kept[slot])
    }

    fn use_atlas(&mut self, revision: u64) {
        if revision > self.revision {
            *self = Self { revision, ..Self::default() };
        }
    }

    fn release(&mut self, index: usize) -> Option<String> {
        self.kept[index] = false;
        self.drawn[index] = false;
        self.presented[index] = None;
        self.composed[index] = false;
        self.owners[index].take()
    }

    fn needs_upload(&self, index: usize, sample: Sample) -> bool {
        self.presented[index] != Some(sample)
    }

    fn next_frame(&mut self, drawn: &HashSet<String>) {
        for (index, owner) in self.owners.iter().enumerate() {
            self.kept[index] = owner.as_ref().is_some_and(|key| drawn.contains(key));
            self.drawn[index] = self.kept[index];
        }
    }

    fn place<H, R>(
        &mut self,
        revision: u64,
        location: &str,
        side: u32,
        host: &mut H,
        live: impl Fn(&H, &str) -> bool,
        available: impl Fn(usize) -> bool,
        place_host: impl FnOnce(&mut H) -> Option<R>,
    ) -> Option<(usize, Option<String>, R)> {
        self.use_atlas(revision);
        if self.revision != revision {
            return None;
        }
        for index in 0..TOTAL_SLOTS {
            // 宿主别名可能先失效，上一帧仍可能引用原矩形。
            if !self.drawn[index] && self.owners[index]
                .as_deref().is_some_and(|key| !live(host, key) && key != location)
            {
                self.release(index);
            }
        }
        let tier = side.max(SLOT_SIZE).next_power_of_two();
        let existing = self
            .owners
            .iter()
            .position(|key| key.as_deref() == Some(location));
        let slot = if let Some(slot) = existing {
            if slot_size(slot) != tier || !available(slot) {
                return None;
            }
            slot
        } else {
            // 只分配本代图集中实际已装配的矩形。
            let eligible = || (0..TOTAL_SLOTS).filter(|&i| slot_size(i) == tier && available(i));
            eligible()
                .find(|&i| self.owners[i].is_none())
                .or_else(|| eligible().find(|&i| !self.kept[i]))?
        };
        // 宿主拒绝时保留原所有者、别名和动画标记。
        let lease = place_host(host)?;
        // 同一位置的重传仍使用原矩形，上一帧引用要保留到下次帧边界。
        let was_drawn = existing.is_some() && self.drawn[slot];
        let old = self.release(slot).filter(|key| key != location);
        self.owners[slot] = Some(location.to_owned());
        self.kept[slot] = true;
        self.drawn[slot] = was_drawn;
        Some((slot, old, lease))
    }
}

/// A compatible alias can be replaced when its tier has a usable rectangle.
pub fn can_promote(
    revision: u64,
    location: &str,
    original: (u32, u32),
    displayed: (u32, u32),
    available: impl Fn(usize) -> bool,
) -> bool {
    let side = original.0.max(original.1);
    side <= MAX_TEXTURE_SIDE
        && displayed != original
        && displayed.0.max(displayed.1) <= 64
        && SLOTS.try_lock().is_ok_and(|slots| {
            slots.promotion_slot(revision, location, side.max(SLOT_SIZE).next_power_of_two(), available)
        })
}

pub fn can_promote_head_alias(texture: &super::Texture, available: impl Fn(usize) -> bool) -> bool {
    let Some(image) = texture.hd.as_ref() else {
        return false;
    };
    let tier = image.width.max(image.height).max(SLOT_SIZE).next_power_of_two();
    SLOTS.try_lock().is_ok_and(|slots| {
        !slots.owners.iter().any(|owner| owner.as_deref() == Some(&texture.location))
            && slots.promotion_slot(slots.revision, &texture.location, tier, available)
    })
}

pub fn keep_live_extra_large(revision: u64, live: impl Fn(&str) -> bool) {
    if let Ok(mut slots) = SLOTS.try_lock()
        && slots.revision == revision
        && slots.owners[EXTRA_LARGE_SLOT].as_deref().is_some_and(live)
    {
        slots.kept[EXTRA_LARGE_SLOT] = true;
    }
}

pub fn accepts_revision(revision: u64) -> bool {
    SLOTS.try_lock().is_ok_and(|slots| revision >= slots.revision)
}

pub fn extra_large_owner(revision: u64) -> Option<(String, bool)> {
    let slots = SLOTS.try_lock().ok()?;
    if slots.revision != revision {
        return None;
    }
    Some((slots.owners[EXTRA_LARGE_SLOT].clone()?, slots.kept[EXTRA_LARGE_SLOT]))
}

static SLOTS: Mutex<Slots> = Mutex::new(Slots {
    revision: 0,
    owners: [const { None }; TOTAL_SLOTS],
    kept: [false; TOTAL_SLOTS],
    drawn: [false; TOTAL_SLOTS],
    presented: [None; TOTAL_SLOTS],
    composed: [false; TOTAL_SLOTS],
});

pub fn mark_composed(revision: u64, slot: usize, location: &str, composed: bool) {
    let mut slots = SLOTS.lock().unwrap_or_else(|error| error.into_inner());
    if slots.revision == revision && slots.owners[slot].as_deref() == Some(location) {
        slots.composed[slot] = composed;
    }
}

pub fn is_composed(revision: u64, location: &str) -> bool {
    let Ok(slots) = SLOTS.try_lock() else { return false };
    slots.revision == revision && slots.owners.iter().zip(slots.composed)
        .any(|(owner, composed)| composed && owner.as_deref() == Some(location))
}
struct Staged {
    image: Weak<HdImage>,
    animation: Option<Weak<Animation>>,
}
static STAGED: std::sync::LazyLock<Mutex<HashMap<String, Staged>>> =
    std::sync::LazyLock::new(|| Mutex::new(HashMap::new()));

pub fn stage(texture: &super::Texture) {
    let Some(image) = &texture.hd else {
        return;
    };
    let Ok(mut staged) = STAGED.try_lock() else {
        return;
    };
    let image = Arc::downgrade(image);
    if staged
        .get(&texture.location)
        .is_some_and(|old| old.image.ptr_eq(&image))
    {
        return;
    }
    if staged.len() >= 1024 {
        staged.retain(|_, entry| entry.image.strong_count() != 0);
        if staged.len() >= 1024 {
            staged.clear();
        }
    }
    staged.insert(
        texture.location.clone(),
        Staged {
            image,
            animation: texture.animation.as_ref().map(Arc::downgrade),
        },
    );
}

pub fn staged(location: &str) -> Option<Arc<HdImage>> {
    STAGED.try_lock().ok()?.get(location)?.image.upgrade()
}

#[cfg(not(target_arch = "wasm32"))]
pub fn staged_animation(location: &str) -> Option<Arc<Animation>> {
    STAGED.try_lock().ok()?.get(location)?.animation.as_ref()?.upgrade()
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Skip {
    Contended,
    Poisoned,
    Revision,
}

fn try_atlas_lock<T>(lock: &Mutex<T>) -> Result<std::sync::MutexGuard<'_, T>, Skip> {
    lock.try_lock().map_err(|error| match error {
        std::sync::TryLockError::WouldBlock => Skip::Contended,
        std::sync::TryLockError::Poisoned(_) => Skip::Poisoned,
    })
}

pub fn animate_slots<T>(
    revision: u64,
    ticks: u64,
    live: impl Fn(&str) -> bool,
    mut destination: impl FnMut(usize, &str, u32, u32) -> Option<T>,
    mut upload: impl FnMut(T, u32, u32, Vec<u8>),
) {
    #[cfg(not(target_arch = "wasm32"))]
    let mut measurement = super::diagnostics::enabled().then(|| {
        (
            std::time::Instant::now(),
            super::diagnostics::Frame::default(),
        )
    });
    let _outcome = (|| {
        let mut slots = try_atlas_lock(&SLOTS)?;
        let staged = try_atlas_lock(&STAGED)?;
        if slots.revision != revision {
            return Err(Skip::Revision);
        }
        for index in 0..TOTAL_SLOTS {
            let Some(location) = slots.owners[index].as_deref().filter(|_| slots.kept[index])
            else {
                continue;
            };
            if !live(location) {
                continue;
            }
            #[cfg(not(target_arch = "wasm32"))]
            if let Some((_, frame)) = &mut measurement {
                frame.textures += 1;
            }
            let Some(animation) = staged
                .get(location)
                .and_then(|row| row.animation.as_ref())
                .and_then(Weak::upgrade)
            else {
                continue;
            };
            #[cfg(not(target_arch = "wasm32"))]
            if let Some((_, frame)) = &mut measurement {
                frame.animations += 1;
            }
            let sample = animation.sample(ticks);
            if !slots.needs_upload(index, sample) {
                #[cfg(not(target_arch = "wasm32"))]
                if let Some((_, frame)) = &mut measurement {
                    frame.unchanged += 1;
                }
                continue;
            }
            #[cfg(not(target_arch = "wasm32"))]
            let prepare = measurement.as_ref().map(|_| std::time::Instant::now());
            let (width, height, pixels) = if slots.composed[index] {
                #[cfg(not(target_arch = "wasm32"))]
                {
                    let Some(frame) = super::pack_wings::animated_frame(revision, &animation, sample)
                    else { continue };
                    (frame.width, frame.height, frame.rgba)
                }
                #[cfg(target_arch = "wasm32")]
                continue;
            } else {
                (animation.width, animation.height, animation.pixels(sample))
            };
            if let Some(rect) = destination(index, location, width, height) {
                #[cfg(not(target_arch = "wasm32"))]
                if let Some((_, frame)) = &mut measurement {
                    frame.prepare_ns += prepare.map_or(0, |t| t.elapsed().as_nanos());
                    frame.uploads += 1;
                    frame.bytes += pixels.len() as u64;
                }
                #[cfg(not(target_arch = "wasm32"))]
                let queued = measurement.as_ref().map(|_| std::time::Instant::now());
                #[cfg(not(target_arch = "wasm32"))]
                super::diagnostics::animation_upload(revision, location, width, height, slots.composed[index], &pixels);
                slots.presented[index] = Some(sample);
                upload(rect, width, height, pixels);
                #[cfg(not(target_arch = "wasm32"))]
                if let Some((_, frame)) = &mut measurement {
                    frame.patch_ns += queued.map_or(0, |t| t.elapsed().as_nanos());
                }
            }
        }
        Ok(())
    })();
    #[cfg(not(target_arch = "wasm32"))]
    if let Some((started, frame)) = measurement {
        super::diagnostics::frame(_outcome.map(|_| &frame), started);
    }
}

pub fn next_frame(revision: u64, drawn: &HashSet<String>) {
    if let Ok(mut slots) = SLOTS.try_lock() {
        slots.use_atlas(revision);
        if slots.revision == revision {
            slots.next_frame(drawn);
        }
    }
}

pub fn lifecycle_sample(revision: u64) -> (usize, usize, usize) {
    let slots = SLOTS.lock().unwrap_or_else(|e| e.into_inner());
    let slot_count = if slots.revision == revision {
        slots.owners.iter().flatten().count()
    } else {
        0
    };
    drop(slots);
    let mut staged = STAGED.lock().unwrap_or_else(|e| e.into_inner());
    staged.retain(|_, entry| entry.image.strong_count() != 0);
    (slot_count, staged.len(), LARGE_PIXELS.load(Ordering::Relaxed))
}

pub fn clear_session() {
    if let Ok(mut staged) = STAGED.lock() {
        staged.clear();
    }
    if let Ok(mut slots) = SLOTS.lock() {
        // Preserve the occupancy of the still-live host atlas. It can draw
        // through the end of the frame even after a connection closes.
        slots.presented.fill(None);
    }
}

pub fn clear_animations() {
    if let Ok(mut staged) = STAGED.lock() {
        staged.retain(|_, entry| entry.animation.is_none());
    }
    if let Ok(mut slots) = SLOTS.lock() {
        slots.presented.fill(None);
    }
}

pub fn choose_slot(
    revision: u64,
    location: &str,
    live: impl Fn(&str) -> bool,
) -> Option<(usize, Option<String>)> {
    choose_texture_slot(revision, location, SLOT_SIZE, live, |_| true)
}

pub fn choose_texture_slot(
    revision: u64,
    location: &str,
    side: u32,
    live: impl Fn(&str) -> bool,
    available: impl Fn(usize) -> bool,
) -> Option<(usize, Option<String>)> {
    place_texture_slot(revision, location, side, &mut (), |_, key| live(key), available, |_| Some(()))
        .map(|(slot, old, ())| (slot, old))
}

pub fn place_texture_slot<H, R>(
    revision: u64,
    location: &str,
    side: u32,
    host: &mut H,
    live: impl Fn(&H, &str) -> bool,
    available: impl Fn(usize) -> bool,
    place_host: impl FnOnce(&mut H) -> Option<R>,
) -> Option<(usize, Option<String>, R)> {
    if side > MAX_TEXTURE_SIDE {
        return None;
    }
    SLOTS
        .try_lock()
        .ok()?
        .place(revision, location, side, host, live, available, place_host)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oversized_static_skin_and_cape_preserve_scale_and_alpha() {
        for (w, h, cape, expected) in [
            (2112, 2112, false, (2048, 2048)),
            (2080, 1040, true, (2048, 1024)),
        ] {
            let pixel = image::Rgba([25, 71, 126, 139]);
            let source = image::RgbaImage::from_pixel(w, h, pixel);
            let image = HdImage::from_processed(source, cape).expect("bounded HD image");
            assert_eq!((image.width, image.height), expected);
            assert_eq!(&image.rgba[..4], &pixel.0);
            assert!(image.fractional_alpha);
        }
    }

    #[test]
    fn missing_host_alias_does_not_release_a_drawn_hd_rectangle() {
        let mut slots = Slots::default();
        let place = |slots: &mut Slots, revision, location, host_contains| {
            slots.place(revision, location, 2048, &mut (), |_, _| host_contains,
                |i| i == EXTRA_LARGE_SLOT, |_| Some(()))
        };
        assert!(place(&mut slots, 21, "old", true).is_some());
        slots.next_frame(&HashSet::from(["old".into()]));
        assert!(place(&mut slots, 21, "waiting", false).is_none());
        assert_eq!(slots.owners[EXTRA_LARGE_SLOT].as_deref(), Some("old"));
        slots.next_frame(&HashSet::new());
        assert!(place(&mut slots, 21, "waiting", false).is_some());
        assert_eq!(slots.owners[EXTRA_LARGE_SLOT].as_deref(), Some("waiting"));
    }

    #[test]
    fn reupload_keeps_previous_draw_protection_when_the_host_alias_disappears() {
        let mut slots = Slots::default();
        let place = |slots: &mut Slots, location, host_contains| {
            slots.place(
                21,
                location,
                2048,
                &mut (),
                |_, _| host_contains,
                |slot| slot == EXTRA_LARGE_SLOT,
                |_| Some(()),
            )
        };
        let resident = Some((EXTRA_LARGE_SLOT, None, ()));
        assert_eq!(place(&mut slots, "old", true), resident);
        slots.next_frame(&HashSet::from(["old".into()]));
        assert_eq!(place(&mut slots, "old", true), resident);
        assert_eq!(place(&mut slots, "waiting", false), None);
        assert_eq!(slots.owners[EXTRA_LARGE_SLOT].as_deref(), Some("old"));

        slots.next_frame(&HashSet::new());
        assert_eq!(place(&mut slots, "waiting", false), resident);
    }

    #[test]
    fn stale_atlas_update_does_not_reuse_new_generation_slots() {
        let mut slots = Slots::default();
        let place = |slots: &mut Slots, revision, location| {
            slots.place(revision, location, 2048, &mut (), |_, _| true,
                |i| i == EXTRA_LARGE_SLOT, |_| Some(()))
        };
        assert!(place(&mut slots, 21, "before").is_some());
        assert!(place(&mut slots, 22, "after").is_some());
        assert!(
            slots.place(
                21,
                "stale",
                2048,
                &mut (),
                |_, _| true,
                |i| i == EXTRA_LARGE_SLOT,
                |_| -> Option<()> { panic!("stale update must not call the host") },
            ).is_none()
        );
        slots.use_atlas(21);
        assert_eq!(slots.revision, 22);
        assert_eq!(slots.owners[EXTRA_LARGE_SLOT].as_deref(), Some("after"));
    }

    #[test]
    fn original_two_k_skin_uses_a_dedicated_atlas_tier() {
        let mut image = image::RgbaImage::new(2048, 2048);
        image.put_pixel(2047, 2047, image::Rgba([23, 45, 67, 129]));
        let hd = HdImage::from_processed(image, false).expect("retain original 2048 pixels");
        assert_eq!((hd.width, hd.height), (2048, 2048));
        assert_eq!(&hd.rgba[hd.rgba.len()-4..], &[23, 45, 67, 129]);
        let mut slots = Slots::default();
        assert!(slots.place(1, "skin", 2048, &mut (), |_, _| true,
            |_| false, |_| -> Option<()> { panic!("host slot must stay untouched") }).is_none());
        let (slot, old, ()) = slots.place(1, "skin", 2048, &mut (),
            |_, _| true, |_| true, |_| Some(())).unwrap();
        assert_eq!(slot_size(slot), 2048);
        assert!(old.is_none());
    }

    #[test]
    fn extra_large_handoff_waits_for_previous_draw_and_belongs_to_the_current_atlas() {
        let mut slots = Slots::default();
        let place = |slots: &mut Slots, revision, location| {
            slots.place(revision, location, 2048, &mut (), |_, _| true,
                |i| i == EXTRA_LARGE_SLOT, |_| Some(()))
        };
        assert_eq!(place(&mut slots, 21, "departing"), Some((EXTRA_LARGE_SLOT, None, ())));
        slots.next_frame(&HashSet::from(["departing".into()]));
        assert!(!slots.promotion_slot(21, "waiting", 2048, |_| true));
        assert_eq!(place(&mut slots, 21, "waiting"), None);
        slots.next_frame(&HashSet::from(["waiting".into()]));
        assert!(slots.promotion_slot(21, "waiting", 2048, |_| true));
        assert_eq!(place(&mut slots, 21, "waiting"),
            Some((EXTRA_LARGE_SLOT, Some("departing".into()), ())));
        assert!(!slots.promotion_slot(21, "departing", 2048, |_| true));
        slots.use_atlas(22);
        assert!(slots.owners[EXTRA_LARGE_SLOT].is_none());
        assert_eq!(place(&mut slots, 22, "waiting"), Some((EXTRA_LARGE_SLOT, None, ())));
        assert!(!slots.promotion_slot(22, "departing", 2048, |_| true));
    }

    #[test]
    fn shared_animation_stays_owned_until_its_last_draw_then_resets_on_reuse() {
        let clip =
            Animation::from_sheet(image::RgbaImage::new(64, 64), br#"{"animation":{}}"#).unwrap();
        let mut slots = Slots::default();
        let place = |slots: &mut Slots, revision, location| {
            slots.place(revision, location, SLOT_SIZE, &mut (), |_, _| true,
                |slot| slot == 0, |_| Some(()))
        };
        let (slot, _, ()) = place(&mut slots, 7, "shared").unwrap();
        let sample = clip.sample(1);
        slots.composed[slot] = true;
        slots.presented[slot] = Some(sample);

        // One player left, but a second user's draw still names the same content.
        slots.next_frame(&HashSet::from(["shared".to_owned()]));
        assert_eq!(place(&mut slots, 7, "replacement"), None);
        assert!(!slots.needs_upload(slot, sample));
        assert!(slots.composed[slot]);

        slots.next_frame(&HashSet::new());
        assert_eq!(place(&mut slots, 7, "replacement"), Some((slot, Some("shared".into()), ())));
        assert!(slots.needs_upload(slot, sample));
        assert!(!slots.composed[slot]);
        slots.presented[slot] = Some(sample);

        assert_eq!(place(&mut slots, 8, "replacement"), Some((slot, None, ())));
        assert!(slots.needs_upload(slot, sample));
    }

    impl Slots {
        fn choose_small(
            &mut self,
            revision: u64,
            location: &str,
            live: impl Fn(&str) -> bool,
        ) -> Option<(usize, Option<String>)> {
            self.place(revision, location, SLOT_SIZE, &mut (), |_, key| live(key), |_| true, |_| Some(()))
                .map(|(slot, old, ())| (slot, old))
        }
    }

    #[test]
    fn reused_slot_never_inherits_the_previous_owners_composite() {
        let mut slots = Slots::default();
        let (index, _) = slots.choose_small(21, "old-cape", |_| true).unwrap();
        slots.composed[index] = true;
        for n in 1..SLOT_COUNT {
            slots.choose_small(21, &format!("keeper-{n}"), |_| true).unwrap();
        }
        slots.next_frame(&(1..SLOT_COUNT).map(|n| format!("keeper-{n}")).collect());
        assert_eq!(
            slots.choose_small(21, "new-cape", |_| true),
            Some((index, Some("old-cape".into())))
        );
        assert!(!slots.composed[index]);
    }

    #[test]
    fn host_decline_does_not_commit_replacement_in_the_same_frame() {
        let mut slots = Slots::default();
        let (index, _) = slots.choose_small(21, "old", |_| true).unwrap();
        let clip = Animation::from_sheet(image::RgbaImage::new(64, 64), br#"{"animation":{}}"#)
            .unwrap();
        let sample = clip.sample(1);
        slots.presented[index] = Some(sample);
        slots.composed[index] = true;
        slots.next_frame(&HashSet::new());
        assert_eq!(
            slots.place(21, "new", SLOT_SIZE, &mut (), |_, _| true, |slot| slot == index, |_| None::<()>),
            None
        );
        assert_eq!(slots.owners[index].as_deref(), Some("old"));
        assert!(!slots.needs_upload(index, sample));
        assert!(slots.composed[index]);
        assert_eq!(
            slots.place(21, "new", SLOT_SIZE, &mut (), |_, _| true, |slot| slot == index, |_| Some(())),
            Some((index, Some("old".into()), ()))
        );
        assert!(slots.needs_upload(index, sample));
        assert!(!slots.composed[index]);
        slots.use_atlas(22);
        assert!(slots.owners.iter().all(Option::is_none));
    }

    #[test]
    fn compat270_large_and_nonstandard_uvs_keep_every_pixel() {
        for (w, h, cape) in [
            (512, 512, false),
            (1024, 1024, false),
            (192, 192, false),
            (128, 96, true),
            (768, 512, true),
        ] {
            let mut image = image::RgbaImage::new(w, h);
            image.put_pixel(w - 1, h - 1, image::Rgba([10, 20, 30, 127]));
            let upload = HdImage::from_processed(image, cape).expect("original atlas pixels");
            assert_eq!((upload.width, upload.height), (w, h));
            assert_eq!(&upload.rgba[upload.rgba.len() - 4..], &[10, 20, 30, 127]);
        }
    }

    #[test]
    fn contention_poison_and_guard_release_are_distinct() {
        let lock = Mutex::new(());
        let held = lock.lock().unwrap();
        std::thread::scope(|scope| {
            scope.spawn(|| assert_eq!(try_atlas_lock(&lock).unwrap_err(), Skip::Contended));
        });
        drop(held);
        assert!(try_atlas_lock(&lock).is_ok());
        let _ = std::panic::catch_unwind(|| {
            let _guard = lock.lock().unwrap();
            panic!("test unwind");
        });
        assert_eq!(try_atlas_lock(&lock).unwrap_err(), Skip::Poisoned);
    }

    #[test]
    fn animation_upload_is_requested_once_per_changed_sample() {
        let clip = Animation::from_sheet(
            image::RgbaImage::new(64, 64),
            br#"{"animation":{"frametime":4}}"#,
        )
        .unwrap();
        let mut slots = Slots::default();
        let (slot, _) = slots.choose_small(1, "cape", |_| true).unwrap();
        let mut changes = 0;
        for tick in 0..10 {
            let sample = clip.sample(tick);
            if slots.needs_upload(slot, sample) {
                slots.presented[slot] = Some(sample);
                changes += 1;
            }
        }
        assert_eq!(changes, 3);
    }

    #[test]
    fn bounded_slots_reuse_content_reclaim_evictions_and_reset_on_reload() {
        let mut slots = Slots::default();
        for n in 0..SLOT_COUNT {
            assert_eq!(
                slots.choose_small(4, &format!("skin-{n}"), |_| true),
                Some((n, None))
            );
        }
        assert_eq!(slots.choose_small(4, "skin-2", |_| true), Some((2, None)));
        assert_eq!(slots.choose_small(4, "new", |_| true), None);
        assert_eq!(
            slots.choose_small(4, "new", |key| key != "skin-2"),
            Some((2, None))
        );
        let drawn = (1..SLOT_COUNT)
            .map(|n| {
                if n == 2 {
                    "new".into()
                } else {
                    format!("skin-{n}")
                }
            })
            .collect();
        slots.next_frame(&drawn);
        assert_eq!(
            slots.choose_small(4, "replacement", |_| true),
            Some((0, Some("skin-0".into())))
        );
        assert_eq!(slots.choose_small(5, "reloaded", |_| true), Some((0, None)));
    }

    #[test]
    fn hd_upload_preserves_subpixels_and_alpha_at_both_supported_sizes() {
        for width in [64, 128, 256, 512] {
            for cape in [false, true] {
                let height = if cape { width / 2 } else { width };
                let mut img = image::RgbaImage::new(width, height);
                img.put_pixel(1, 0, image::Rgba([10, 30, 40, 127]));
                match HdImage::from_processed(img, cape) {
                    Some(upload) => {
                        assert!(matches!(width, 128 | 256 | 512));
                        assert_eq!((upload.width, upload.height), (width, height));
                        assert_eq!(&upload.rgba[4..8], &[10, 30, 40, 127]);
                        assert!(upload.fractional_alpha);
                    }
                    None => assert_eq!(width, 64),
                }
            }
        }
    }

    #[test]
    fn animation_upload_marker_is_invalidated_on_reuse_and_atlas_reload() {
        let clip =
            Animation::from_sheet(image::RgbaImage::new(64, 64), br#"{"animation":{}}"#).unwrap();
        let mut slots = Slots::default();
        let (index, _) = slots.choose_small(1, "cape-a", |_| true).unwrap();
        slots.presented[index] = Some(clip.sample(1));
        slots.next_frame(&HashSet::new());
        assert!(!slots.kept[index]);
        assert_eq!(
            slots.choose_small(1, "cape-b", |_| false),
            Some((index, None))
        );
        assert!(slots.presented[index].is_none());
        slots.presented[index] = Some(clip.sample(1));
        assert_eq!(
            slots.choose_small(2, "cape-b", |_| true),
            Some((index, None))
        );
        assert!(slots.presented[index].is_none());
    }
}
