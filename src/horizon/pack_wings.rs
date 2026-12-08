// SPDX-License-Identifier: GPL-3.0-only
use crate::{
    error::{Error, Result},
    texture,
};

pub const LEGACY_ASSET: &str = "assets/minecraft/textures/entity/elytra.png";
pub const MODERN_ASSET: &str = "assets/minecraft/textures/entity/equipment/wings/elytra.png";
pub const LEGACY_SPRITE: &str = "horizon_csl:gui/legacy_pack_wings";
pub const LEGACY_SPRITE_ASSET: &str = "assets/horizon_csl/textures/gui/legacy_pack_wings.png";
pub const COMPOSITE_SOURCE: &str = "assets/horizon_csl/csl/pack_wings.rgba";
pub const PLAIN_CAPE_PREFIX: &str = "capes/horizon_csl/plain-";
pub const PLAIN_ANIMATED_CAPE_PREFIX: &str = "capes/horizon_csl/plain-animated-";
pub const MAX_PACK_SIDE: u32 = 1024;
pub const MAX_PACK_BYTES: u64 = 8 + MAX_PACK_SIDE as u64 * MAX_PACK_SIDE as u64 * 4;

pub fn select<'a>(
    independent: Option<&'a str>,
    cape: Option<(&'a str, bool)>,
    available: impl Fn(&str) -> bool,
) -> Option<&'a str> {
    independent.filter(|key| available(key)).or_else(|| {
        let (key, embedded) = cape?;
        if embedded && available(key) {
            Some(key)
        } else if available(LEGACY_SPRITE) {
            Some(LEGACY_SPRITE)
        } else {
            None
        }
    })
}

pub fn prepare_legacy(bytes: &[u8]) -> Result<Vec<u8>> {
    encode(decode_pack_wings(bytes)?)
}

pub fn decode_pack_wings(bytes: &[u8]) -> Result<image::RgbaImage> {
    let mut image = decode_pack_wings_for_composite(bytes)?;
    mask_legacy_wings(&mut image);
    Ok(image)
}

pub fn mask_legacy_wings(image: &mut image::RgbaImage) {
    let (width, height) = image.dimensions();
    for (x, y, pixel) in image.enumerate_pixels_mut() {
        if !texture::in_elytra_uv(width, height, x, y) {
            *pixel = image::Rgba([0; 4]);
        }
    }
}

pub fn decode_pack_wings_for_composite(bytes: &[u8]) -> Result<image::RgbaImage> {
    let dim = bytes
        .get(16..24)
        .ok_or_else(|| Error::Invalid("翼纹理没有 PNG 尺寸".into()))?;
    let width = u32::from_be_bytes(dim[..4].try_into().unwrap());
    let height = u32::from_be_bytes(dim[4..].try_into().unwrap());
    if width == 0
        || height == 0
        || width % 64 != 0
        || height % 32 != 0
        || width.max(height) > MAX_PACK_SIDE
    {
        return Err(Error::Invalid(
            "资源包翼纹理要求 64×32 的整数轴比例和至多 1024 像素边长".into(),
        ));
    }
    texture::decode(bytes)
}

pub fn pack_wing_bytes(image: &image::RgbaImage) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(8 + image.as_raw().len());
    bytes.extend_from_slice(&image.width().to_le_bytes());
    bytes.extend_from_slice(&image.height().to_le_bytes());
    bytes.extend_from_slice(image.as_raw());
    bytes
}

fn valid_dimensions(width: u32, height: u32) -> bool {
    width >= 64
        && height >= 32
        && width % 64 == 0
        && height % 32 == 0
        && width.max(height) <= super::hd_atlas::MAX_TEXTURE_SIDE
}

/// Java fills [floor(i*scale), floor((i+1)*scale)) for each source texel.
/// Keep the same floating-point multiplication as FakeCapeBuffer.scaleImage.
fn axis(source: u32, target: u32) -> Vec<u32> {
    let scale = f64::from(target) / f64::from(source);
    let mut samples = vec![source; target as usize];
    for i in 0..source {
        let first = (f64::from(i) * scale) as usize;
        let end = ((f64::from(i + 1) * scale) as usize).min(target as usize);
        samples[first..end].fill(i);
    }
    samples
}

/// Returns a replacement only when independent UV sampling can differ.
pub fn compose_fractional(
    cape: &[u8],
    cape_size: (u32, u32),
    wings: &[u8],
) -> Option<(u32, u32, Vec<u8>)> {
    let (cw, ch) = cape_size;
    let ww = u32::from_le_bytes(wings.get(..4)?.try_into().ok()?);
    let wh = u32::from_le_bytes(wings.get(4..8)?.try_into().ok()?);
    let wings = &wings[8..];
    if cw.max(ch) > super::hd_atlas::MAX_TEXTURE_SIDE
        || !(valid_dimensions(cw, ch) || texture::java_static_cape_layout(cape_size))
        || !valid_dimensions(ww, wh)
        || cape.len() != (cw * ch * 4) as usize
        || wings.len() != (ww * wh * 4) as usize
    {
        return None;
    }
    let (w, h) = (cw.max(ww), ch.max(wh));
    // Integer expansion selects the same texel with both sampling rules.
    if w % cw == 0 && w % ww == 0 && h % ch == 0 && h % wh == 0 {
        return None;
    }
    let (cx, cy) = (axis(cw, w), axis(ch, h));
    let (wx, wy) = (axis(ww, w), axis(wh, h));
    let mut rgba = vec![0; (w * h * 4) as usize];
    for y in 0..(22 * h).div_ceil(32) {
        for x in 0..(46 * w).div_ceil(64) {
            let source = if texture::in_elytra_uv(w, h, x, y) {
                let (sx, sy) = (wx[x as usize], wy[y as usize]);
                ((22 * ww / 64..46 * ww / 64).contains(&sx) && sy < 22 * wh / 32)
                    .then_some((wings, ww, sx, sy))
            } else {
                let (sx, sy) = (cx[x as usize], cy[y as usize]);
                (sx < 22 * cw / 64 && sy < 17 * ch / 32).then_some((cape, cw, sx, sy))
            };
            if let Some((pixels, width, sx, sy)) = source {
                let from = ((sy * width + sx) * 4) as usize;
                let to = ((y * w + x) * 4) as usize;
                rgba[to..to + 4].copy_from_slice(&pixels[from..from + 4]);
            }
        }
    }
    Some((w, h, rgba))
}

pub struct Composite {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Default)]
struct Cache {
    revision: Option<u64>,
    source: Option<Vec<u8>>,
    recent: std::collections::VecDeque<(String, std::sync::Arc<Composite>)>,
}

thread_local! {
    static CACHE: std::cell::RefCell<Cache> = std::cell::RefCell::new(Cache::default());
}

pub fn retire_atlas(revision: u64) {
    CACHE.with_borrow_mut(|cache| {
        if cache.revision.is_none_or(|current| revision > current) {
            *cache = Cache { revision: Some(revision), ..Cache::default() };
        }
    });
}

pub fn clear_session() {
    CACHE.with_borrow_mut(|cache| *cache = Cache::default());
}

pub fn cache_sample() -> (usize, usize) {
    CACHE.with_borrow(|cache| {
        (cache.recent.len(), cache.source.as_ref().map_or(0, Vec::len)
            + cache.recent.iter().map(|(_, image)| image.rgba.len()).sum::<usize>())
    })
}

pub fn load_atlas_wings(revision: u64, source: impl FnOnce() -> Vec<u8>) {
    retire_atlas(revision);
    CACHE.with_borrow_mut(|cache| {
        if cache.revision == Some(revision) && cache.source.is_none() {
            cache.source = Some(source());
        }
    });
}

/// Use the applied atlas's pack data for each changed sample of a composed slot.
pub fn animated_frame(
    revision: u64,
    animation: &texture::cape_animation::Animation,
    sample: texture::cape_animation::Sample,
) -> Option<Composite> {
    CACHE.with_borrow(|cache| {
        if cache.revision != Some(revision) {
            return None;
        }
        let wings = cache.source.as_deref()?;
        let ww = u32::from_le_bytes(wings.get(..4)?.try_into().ok()?);
        let wh = u32::from_le_bytes(wings.get(4..8)?.try_into().ok()?);
        // Bound extra per-frame CPU work independently of the static HD tier.
        let (cw, ch) = (animation.width, animation.height);
        if u64::from(cw.max(ww)) * u64::from(ch.max(wh)) > 512 * 1024 {
            return None;
        }
        let (width, height, rgba) =
            compose_fractional(&animation.pixels(sample), (cw, ch), wings)?;
        Some(Composite { width, height, rgba })
    })
}

pub fn compose_in_generation(
    revision: u64,
    location: &str,
    cape: &[u8],
    size: (u32, u32),
    source: impl FnOnce() -> Vec<u8>,
) -> Option<std::sync::Arc<Composite>> {
    use std::sync::Arc;
    load_atlas_wings(revision, source);
    CACHE.with_borrow_mut(|cache| {
        if cache.revision != Some(revision) {
            return None;
        }
        if let Some(index) = cache.recent.iter().position(|(key, _)| key == location) {
            let entry = cache.recent.remove(index)?;
            let image = entry.1.clone();
            cache.recent.push_back(entry);
            return Some(image);
        }
        let (width, height, rgba) = compose_fractional(cape, size, cache.source.as_deref()?)?;
        let image = Arc::new(Composite { width, height, rgba });
        while cache.recent.len() >= 4 || !cache.recent.is_empty()
            && cache.recent.iter().map(|(_, entry)| entry.rgba.len()).sum::<usize>()
                + image.rgba.len() > 16 * 1024 * 1024
        {
            cache.recent.pop_front();
        }
        cache.recent.push_back((location.to_owned(), image.clone()));
        Some(image)
    })
}

pub fn encode(image: image::RgbaImage) -> Result<Vec<u8>> {
    let mut png = std::io::Cursor::new(Vec::new());
    image.write_to(&mut png, image::ImageFormat::Png)?;
    Ok(png.into_inner())
}

/// The pinned host's generated atlas sprites use pixel bounds instead of GUI widget limits.
pub fn large_slot_atlas() -> Vec<u8> {
    use super::hd_atlas::{LARGE_SLOT_SIDES, SLOT_COUNT, TOTAL_SLOTS, slot_key, slot_size};
    let sources: Vec<_> = LARGE_SLOT_SIDES
        .into_iter()
        .map(|size| {
            let regions: Vec<_> = (SLOT_COUNT..TOTAL_SLOTS)
                .filter(|&slot| slot_size(slot) == size)
                .map(|slot| serde_json::json!({
                    "sprite": slot_key(slot), "x": 0, "y": 0, "width": 1, "height": 1
                }))
                .collect();
            serde_json::json!({
                "type": "unstitch", "resource": format!("horizon_csl:runtime/hd_blank_{size}"),
                "divisor_x": 1, "divisor_y": 1, "regions": regions
            })
        })
        .collect();
    serde_json::json!({"sources": sources}).to_string().into_bytes()
}

pub fn large_slot_png(size: u32) -> &'static [u8] {
    use std::sync::OnceLock;
    static MEDIUM: OnceLock<Vec<u8>> = OnceLock::new();
    static LARGE: OnceLock<Vec<u8>> = OnceLock::new();
    static EXTRA_LARGE: OnceLock<Vec<u8>> = OnceLock::new();
    let cell = match size {
        512 => &MEDIUM,
        1024 => &LARGE,
        2048 => &EXTRA_LARGE,
        _ => unreachable!("only declared atlas tiers are encoded"),
    };
    cell.get_or_init(|| encode(image::RgbaImage::new(size, size)).expect("fixed atlas slot PNG"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn late_pack_generation_cannot_replace_reloaded_wings() {
        clear_session();
        let cape = image::RgbaImage::new(128, 64);
        let wings = |color| pack_wing_bytes(&image::RgbaImage::from_pixel(192, 64, image::Rgba(color)));
        let old = compose_in_generation(101, "cape", cape.as_raw(), cape.dimensions(),
            || wings([176, 20, 30, 255])).unwrap();
        retire_atlas(102);
        assert_eq!(cache_sample(), (0, 0));
        assert!(compose_in_generation(101, "cape", cape.as_raw(), cape.dimensions(),
            || panic!("old atlas source must not be read")).is_none());
        let current = compose_in_generation(102, "cape", cape.as_raw(), cape.dimensions(),
            || wings([11, 58, 201, 255])).unwrap();
        assert_ne!(old.rgba, current.rgba);
        retire_atlas(101);
        let again = compose_in_generation(102, "cape", cape.as_raw(), cape.dimensions(),
            || panic!("current atlas source should be cached")).unwrap();
        assert!(std::sync::Arc::ptr_eq(&current, &again));
        clear_session();
    }

    #[test]
    fn atlas_swap_releases_cpu_composites_without_waiting_for_another_cape() {
        let cape = image::RgbaImage::new(128, 64);
        let wing = image::RgbaImage::new(192, 64);
        for old in 1..=32 {
            let first = compose_in_generation(old, "cape", cape.as_raw(), cape.dimensions(),
                || pack_wing_bytes(&wing)).unwrap();
            let weak = std::sync::Arc::downgrade(&first);
            drop(first);
            assert_eq!(cache_sample().0, 1);
            retire_atlas(old);
            assert!(weak.strong_count() > 0);
            retire_atlas(old + 1);
            assert_eq!(cache_sample(), (0, 0));
            assert!(weak.upgrade().is_none());
        }
    }

    #[test]
    fn fractional_pack_composition_uses_java_boundaries_and_current_atlas() {
        let dimensions = (64, 128);
        let cape = image::RgbaImage::from_pixel(64, 128, image::Rgba([7, 8, 9, 100]));
        let wing = image::RgbaImage::from_fn(192, 96, |_, y| image::Rgba([0, 0, 1, y as u8]));
        let load = || pack_wing_bytes(&wing);
        let first = compose_in_generation(90, "test", cape.as_raw(), dimensions, load).unwrap();
        let pixel = |x: usize, y: usize| {
            let n = (y * first.width as usize + x) * 4;
            &first.rgba[n..n+4]
        };
        assert_eq!((first.width, first.height), (192, 128));
        assert_eq!(pixel(60, 1), [7, 8, 9, 100]);
        assert_eq!(pixel(66, 1), [0, 0, 0, 0]);
        assert_eq!(pixel(75, 1), [0, 0, 1, 1]);
        assert!(std::sync::Arc::ptr_eq(&first, &compose_in_generation(
            90, "test", cape.as_raw(), dimensions, || panic!("committed source must be reused")
        ).unwrap()));
        assert!(compose_in_generation(91, "test", cape.as_raw(), dimensions, Vec::new).is_none());
    }
    #[test]
    fn large_atlas_declares_each_full_resolution_slot_once() {
        use super::super::hd_atlas::{SLOT_COUNT, TOTAL_SLOTS, slot_key, slot_size};
        let definition: serde_json::Value = serde_json::from_slice(&large_slot_atlas()).unwrap();
        let sources = definition["sources"].as_array().unwrap();
        assert_eq!(sources.len(), super::super::hd_atlas::LARGE_SLOT_SIDES.len());
        for i in SLOT_COUNT..TOTAL_SLOTS {
            let name = slot_key(i);
            let size = slot_size(i);
            let blank = format!("horizon_csl:runtime/hd_blank_{size}");
            let matching: Vec<_> = sources.iter().filter(|source| {
                source["regions"].as_array().unwrap().iter().any(|region| region["sprite"] == name)
            }).collect();
            assert_eq!(matching.len(), 1);
            assert_eq!(matching[0]["resource"], blank);
            assert_eq!(matching[0]["type"], "unstitch");
            let region = matching[0]["regions"].as_array().unwrap().iter()
                .find(|region| region["sprite"] == name).unwrap();
            assert_eq!(region["width"], 1);
            assert_eq!(region["height"], 1);
            let blank_png = texture::decode(large_slot_png(size)).unwrap();
            assert_eq!(blank_png.dimensions(), (size, size));
        }
    }

    #[test]
    fn wing_priority_and_reload_do_not_reuse_removed_sprite() {
        assert_eq!(
            select(Some("explicit"), Some(("cape", true)), |_| true),
            Some("explicit")
        );
        assert_eq!(
            select(Some("unavailable"), Some(("cape", true)), |key| key
                != "unavailable"),
            Some("cape")
        );
        assert_eq!(
            select(None, Some(("cape", false)), |_| true),
            Some(LEGACY_SPRITE)
        );
        assert_eq!(
            select(None, Some(("cape", false)), |key| key == "cape"),
            None
        );
        assert_eq!(select(None, None, |_| true), None);
    }

    #[test]
    fn legacy_wings_keep_independent_axis_scale_and_alpha() {
        let mut image = image::RgbaImage::from_pixel(192, 64, image::Rgba([123, 45, 67, 128]));
        image.put_pixel(80, 20, image::Rgba([17, 33, 42, 0]));
        let wing = texture::decode(&prepare_legacy(&encode(image).unwrap()).unwrap()).unwrap();
        assert_eq!(wing.dimensions(), (192, 64));
        assert_eq!(wing[(65, 30)].0, [0; 4]);
        assert_eq!(wing[(66, 3)].0, [0; 4]);
        assert_eq!(wing[(66, 4)].0, [123, 45, 67, 128]);
        assert_eq!(wing[(80, 20)].0, [17, 33, 42, 0]);
        assert_eq!(wing[(138, 20)].0, [0; 4]);
        assert!(prepare_legacy(&encode(image::RgbaImage::new(63, 32)).unwrap()).is_err());
        assert!(prepare_legacy(b"truncated PNG").is_err());
    }
}
