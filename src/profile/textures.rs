// SPDX-License-Identifier: GPL-3.0-only
use super::{resolver::Resolver, work::Flights};
use crate::{
    config::Config,
    error::{Error, Result},
    horizon::{Texture, diagnostics, hd_atlas::HdImage},
    network::{Http, HttpProof},
    security::{Policy, Purpose, http_identity, is_http},
    texture,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, VecDeque},
    sync::{
        Arc, Condvar, Mutex, Weak,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

#[derive(Clone, Default, Serialize, Deserialize)]
pub(super) struct Origin {
    pub server: bool,
    #[serde(default)]
    pub legacy: bool,
    #[serde(default)]
    pub remote: bool,
    pub agent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<[u8; 32]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile_proofs: Option<Vec<HttpProof>>,
}
impl Origin {
    pub fn purpose(&self) -> Purpose {
        if self.server {
            Purpose::ServerTexture
        } else {
            Purpose::Provider
        }
    }

    pub(super) fn identity(&self, path: &str) -> Result<String> {
        if self.server || self.remote || is_http(path) {
            Ok(http_identity(path)?.into())
        } else {
            Ok(path.to_owned())
        }
    }

    pub fn profile_allowed(&self, policy: &Policy) -> bool {
        self.profile_proofs.as_ref().is_some_and(|proofs| {
            proofs.iter().all(|proof| proof.allowed(policy, Purpose::Provider))
        })
    }
}

pub(super) type Pixels = (Texture, bool);
type Prepared = (Pixels, Option<AnimationAccess>, bool, bool, bool, Option<[u8; 32]>);

#[derive(Clone)]
pub(crate) struct TextureAccess {
    pub url: String,
    pub purpose: Purpose,
    source: Option<[u8; 32]>,
    profile_proofs: Vec<HttpProof>,
    image: Option<HttpProof>,
    sidecar: Option<AnimationAccess>,
    pub(crate) sidecar_unavailable: bool,
    sidecar_denied: bool,
    static_frame: bool,
    sheet: Option<[u8; 32]>,
}

#[derive(Clone)]
struct AnimationAccess {
    proof: HttpProof,
    static_texture: Texture,
}

#[derive(Clone)]
pub(crate) enum Rejection {
    Profile([u8; 32]),
    Texture { source: [u8; 32], url: String, purpose: Purpose },
}

impl Rejection {
    pub(super) fn targets(&self, owner: Option<[u8; 32]>, path: &str, use_for: Purpose) -> bool {
        match self {
            Self::Profile(source) => owner == Some(*source),
            Self::Texture { source, url, purpose } => {
                owner == Some(*source) && path == url && use_for == *purpose
            }
        }
    }
}

impl TextureAccess {
    pub(crate) fn allowed(&self, sources: &std::collections::HashSet<[u8; 32]>, game_profile: bool, policy: &Policy) -> bool {
        let same_source = match self.source {
            Some(source) => sources.contains(&source),
            None if self.purpose == Purpose::ServerTexture => game_profile,
            // An older ProfileCache may not identify its Provider. On reload it must re-resolve.
            None => false,
        };
        same_source
            && self.profile_proofs.iter().all(|proof| proof.allowed(policy, Purpose::Provider))
            && self.image.as_ref().is_none_or(|proof| proof.allowed(policy, self.purpose))
    }

    pub(crate) fn rejected_by(&self, rejection: &Rejection) -> bool {
        rejection.targets(self.source, &self.url, self.purpose)
    }

    pub(crate) fn animation_fallback(&self) -> bool {
        self.static_frame
    }

    pub(crate) fn would_restore_uncropped_sheet(&self, incoming: &Self) -> bool {
        self.static_frame && !incoming.static_frame && self.sheet.is_some() && self.sheet == incoming.sheet
    }

    pub(crate) fn same_request(&self, other: &Self, cape: bool) -> bool {
        (self.source.is_some() || cape && self.purpose == Purpose::ServerTexture)
            && self.source == other.source
            && self.url == other.url && self.purpose == other.purpose
    }

    pub(crate) fn inherit_revoked_cape_frame(&mut self, previous: &Self) -> Option<Texture> {
        if !self.sidecar_denied || self.sheet.is_none() || self.sheet != previous.sheet {
            return None;
        }
        let frame = previous.sidecar.as_ref()?.static_texture.clone();
        self.static_frame = true;
        Some(frame)
    }

    pub(crate) fn revoke_sidecar(&mut self, policy: &Policy) -> Option<Texture> {
        if self.sidecar.as_ref().is_some_and(|sidecar| !sidecar.proof.allowed(policy, self.purpose)) {
            self.static_frame = true;
            self.sidecar.take().map(|sidecar| sidecar.static_texture)
        } else {
            None
        }
    }
}

#[cfg(test)]
#[path = "cape_compat_tests.rs"]
mod cape_compat_tests;

#[cfg(test)]
mod residency_tests {
    use super::*;

    #[test]
    fn a_live_2048_image_is_reused_after_the_decode_cache_evicts_it() {
        let textures = Textures::default();
        let cancel = AtomicBool::new(false);
        let png = |side| {
            let mut out = std::io::Cursor::new(Vec::new());
            image::RgbaImage::from_pixel(side, side, image::Rgba([70, 100, 150, 255]))
                .write_to(&mut out, image::ImageFormat::Png).unwrap();
            out.into_inner()
        };
        let large = png(2048);
        let first = textures.prepare(&large, 0, false, None, &cancel).unwrap().0;
        textures.prepare(&png(64), 0, false, None, &cancel).unwrap();
        let repeated = textures.prepare(&large, 0, false, None, &cancel).unwrap().0;
        assert_eq!(first.location, repeated.location);
        assert!(Arc::ptr_eq(first.hd.as_ref().unwrap(), repeated.hd.as_ref().unwrap()));
        let image = Arc::downgrade(first.hd.as_ref().unwrap());
        drop((first, repeated));
        assert!(image.upgrade().is_none(), "content index must not pin the pixels");
    }
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct Request {
    url: String,
    agent: String,
    trust: String,
    server: bool,
    slot: usize,
    transparent: bool,
    disable_cache: bool,
    offline: bool,
}

#[derive(Default)]
pub(super) struct Textures {
    requests: Flights<Request, (Prepared, HttpProof)>,
    decodes: Flights<String, Pixels>,
    cached: Mutex<TextureCache>,
    pixel_budget: PixelBudget,
}

#[derive(Default)]
struct TextureCache {
    recent: VecDeque<(String, Pixels)>,
    live_large: HashMap<String, LiveLarge>,
}

struct LiveLarge {
    image: Weak<HdImage>,
    rgba: Weak<Vec<u8>>,
    location: String,
    elytra_pixels: bool,
    slim: bool,
}

impl LiveLarge {
    fn upgrade(&self) -> Option<Pixels> {
        Some((Texture {
            hd: Some(self.image.upgrade()?),
            rgba: self.rgba.upgrade()?,
            location: self.location.clone(),
            elytra_pixels: self.elytra_pixels,
            animation: None,
        }, self.slim))
    }
}

impl Textures {
    pub fn get(
        &self,
        resolver: &Resolver,
        http: &Http,
        policy: &Policy,
        config: &Config,
        cancel: &AtomicBool,
        url: &str,
        slot: usize,
        origin: &Origin,
        offline: bool,
    ) -> Result<(Pixels, TextureAccess)> {
        let purpose = origin.purpose();
        let transparent = slot != 0 || config.enable_transparent_skin;
        let Some(profile_proofs) = origin.profile_proofs.clone() else {
            return Err(Error::Security("Profile 缓存缺少来源证明".into()));
        };
        let identity = origin.identity(url)?;
        let prepare = |bytes: &[u8]| {
            let sheet = slot != 0 && texture::cape_animation::png_may_be_sheet(bytes);
            let (metadata, unavailable, denied) = match sheet
                .then(|| cape_metadata_path(&identity)).flatten()
                .map(|path| resolver.cape_metadata(&path, config, origin.agent.as_deref(), purpose))
                .transpose()
            {
                Ok(metadata) => (metadata.flatten(), false, false),
                Err(Error::Cancelled) => return Err(Error::Cancelled),
                Err(Error::Network(_) | Error::Io(_)) => (None, true, false),
                Err(Error::Security(_)) => (None, false, true),
                Err(_) => (None, false, false),
            };
            // For a Cape, refusal to fetch a sidecar does not prove the PNG is a sheet.
            // Ready can still downgrade a previously proven animation for this exact image.
            let static_frame = denied && slot == 2
                && texture::cape_animation::png_is_vertical_strip(bytes);
            let pixels = self.prepare_variant(bytes, slot, transparent,
                metadata.as_ref().map(|(bytes, _)| &**bytes), static_frame, cancel)?;
            let mut sidecar = None;
            if pixels.0.animation.is_some()
                && let Some((_, Some(proof))) = metadata
            {
                // Build a separate static asset from the validated PNG, without the sidecar.
                let static_texture = self.prepare_variant(bytes, slot, transparent, None, true, cancel)?.0;
                sidecar = Some(AnimationAccess { proof, static_texture });
            }
            Ok((pixels, sidecar, unavailable, denied, static_frame, sheet.then(|| Sha256::digest(bytes).into())))
        };
        if purpose == Purpose::Provider
            && !origin.remote
            && !is_http(url)
        {
            let (pixels, sidecar, sidecar_unavailable, sidecar_denied, static_frame, sheet) =
                prepare(&resolver.bytes_for(url, config, origin.agent.as_deref(), purpose)?)?;
            return Ok((pixels, TextureAccess {
                url: identity, purpose, source: origin.source, profile_proofs,
                image: None, sidecar, sidecar_unavailable, sidecar_denied,
                static_frame, sheet,
            }));
        }
        // GET 纹理无认证头、请求体或玩家参数。规范化 URL 包含完整查询串。
        let request = Request {
            url: policy.validate(&identity, purpose)?.into(),
            agent: crate::network::user_agent(origin.agent.as_deref()),
            trust: serde_json::to_string(&(&policy.trusted_hosts, &policy.provider_hosts))?,
            server: origin.server,
            slot,
            transparent,
            disable_cache: config.force_disable_cache,
            offline,
        };
        let ((pixels, sidecar, sidecar_unavailable, sidecar_denied, static_frame, sheet), image) = self.requests.run(request.clone(), cancel, || {
            http.with_policy(policy.clone(), purpose).fetch_texture(
                &request.url,
                origin.agent.as_deref(),
                request.disable_cache,
                offline,
                prepare,
            )
        })?;
        Ok((pixels, TextureAccess {
            url: identity, purpose, source: origin.source, profile_proofs,
            image: Some(image), sidecar, sidecar_unavailable, sidecar_denied,
            static_frame, sheet,
        }))
    }

    fn cached(&self, key: &str) -> Option<Pixels> {
        let mut cache = self.cached.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(pixels) = cache.live_large.get(key).and_then(LiveLarge::upgrade) {
            return Some(pixels);
        }
        let entries = &mut cache.recent;
        let index = entries.iter().position(|(id, _)| id == key)?;
        let entry = entries.remove(index)?;
        let pixels = entry.1.clone();
        entries.push_back(entry);
        Some(pixels)
    }

    #[cfg(test)]
    fn prepare(
        &self, bytes: &[u8], slot: usize, transparent: bool, metadata: Option<&[u8]>,
        cancel: &AtomicBool,
    ) -> Result<Pixels> {
        self.prepare_variant(bytes, slot, transparent, metadata, false, cancel)
    }

    fn prepare_variant(
        &self,
        bytes: &[u8],
        slot: usize,
        transparent: bool,
        metadata: Option<&[u8]>,
        static_frame: bool,
        cancel: &AtomicBool,
    ) -> Result<Pixels> {
        // 只有通过 HTTP 读取/验证的正文才到这里。此表复用解码结果，不缓存 URL 响应。
        let is_cape = slot != 0;
        let cape_slot = slot == 1;
        let mut content = format!(
            "{:x}:{is_cape}:{transparent}:{cape_slot}:{:x}",
            Sha256::digest(bytes),
            Sha256::digest(metadata.unwrap_or_default())
        );
        if static_frame {
            content.push_str(":static-frame");
        }
        let key = format!("{slot}:{content}");
        if let Some(value) = self.cached(&key) {
            diagnostics::cache(true);
            return Ok(value);
        }
        self.decodes.run(key.clone(), cancel, || {
            if let Some(value) = self.cached(&key) {
                return Ok(value);
            }
            let _permit = self.pixel_budget.acquire(bytes, cancel)?;
            diagnostics::cache(false);
            let (pixels, retry_residency) =
                prepare(bytes, is_cape, transparent, metadata, cape_slot, static_frame, &content)?;
            if retry_residency {
                // 临时回退不进入解码缓存，后续正常刷新可以重试驻留预算。
                return Ok(pixels);
            }
            let mut cache = self.cached.lock().unwrap_or_else(|e| e.into_inner());
            let size = |texture: &Texture| {
                texture.rgba.len() + texture.hd.as_ref().map_or(0, |hd| hd.rgba.len())
            };
            let (texture, slim) = &pixels;
            if let Some(image) = &texture.hd
                && image.width.max(image.height) > 1024
                && texture.animation.is_none()
            {
                // TTL refresh shares existing pixels. The index holds no
                // strong references beyond the active profiles.
                cache.live_large.retain(|_, old| old.image.strong_count() != 0
                    && old.rgba.strong_count() != 0);
                cache.live_large.insert(key, LiveLarge {
                    image: Arc::downgrade(image),
                    rgba: Arc::downgrade(&texture.rgba),
                    location: texture.location.clone(),
                    elytra_pixels: texture.elytra_pixels,
                    slim: *slim,
                });
                return Ok(pixels);
            }
            let entries = &mut cache.recent;
            let mut bytes: usize = entries.iter().map(|(_, (texture, _))| size(texture)).sum();
            while entries.len() >= 64 || bytes + size(&pixels.0) > 16 * 1024 * 1024 {
                let Some((_, (removed, _))) = entries.pop_front() else {
                    break;
                };
                bytes -= size(&removed);
            }
            entries.push_back((key, pixels.clone()));
            Ok(pixels)
        })
    }

    #[cfg(test)]
    pub fn participants(&self) -> usize {
        self.requests.participants()
    }
}

#[derive(Default)]
struct PixelBudget {
    used: Mutex<usize>,
    available: Condvar,
}
struct Permit<'a>(&'a PixelBudget, usize);
impl PixelBudget {
    fn acquire(&self, bytes: &[u8], cancel: &AtomicBool) -> Result<Permit<'_>> {
        // 大图独占预算，小图允许并行。解码期间不会持有锁。
        let units = if bytes.get(16..24).is_some_and(|dim| {
            u32::from_be_bytes(dim[..4].try_into().unwrap()) <= 256
                && u32::from_be_bytes(dim[4..].try_into().unwrap()) <= 256
        }) {
            1
        } else {
            4
        };
        let mut used = self.used.lock().unwrap_or_else(|e| e.into_inner());
        while *used + units > 4 {
            if cancel.load(Ordering::Acquire) {
                return Err(Error::Cancelled);
            }
            (used, _) = self
                .available
                .wait_timeout(used, Duration::from_millis(100))
                .unwrap_or_else(|e| e.into_inner());
        }
        *used += units;
        Ok(Permit(self, units))
    }
}
impl Drop for Permit<'_> {
    fn drop(&mut self) {
        *self.0.used.lock().unwrap_or_else(|e| e.into_inner()) -= self.1;
        self.0.available.notify_all();
    }
}

fn prepare(
    bytes: &[u8],
    is_cape: bool,
    transparent: bool,
    cape_metadata: Option<&[u8]>,
    cape_slot: bool,
    static_frame: bool,
    key: &str,
) -> Result<(Pixels, bool)> {
    let mut image = texture::decode(bytes)?;
    let mut budget_fallback = None;
    let animation = if is_cape && texture::cape_animation::png_may_be_sheet(bytes) {
        cape_metadata.and_then(|meta| {
            texture::cape_animation::Animation::from_sheet_with_budget_fallback(
                image.clone(), meta, &mut budget_fallback,
            )
        }).map(Arc::new)
    } else {
        None
    };
    if let Some(clip) = &animation {
        image = image::RgbaImage::from_raw(clip.width, clip.height, clip.pixels(clip.sample(0)))
            .ok_or_else(|| Error::Invalid("披风动画帧尺寸无效".into()))?;
    } else if let Some((width, height)) = budget_fallback {
        // 预算耗尽时显示 PNG 的第一物理帧，避免依赖侧车的帧顺序或时长。
        image = image::imageops::crop_imm(&image, 0, 0, width, height).to_image();
    } else if static_frame {
        let (width, height) = texture::cape_animation::strip_frame_size(image.width(), image.height())
            .ok_or_else(|| Error::Invalid("无法从动画 PNG 提取安全的静态帧".into()))?;
        // Never use frame indices or timing from the retired metadata.
        image = image::imageops::crop_imm(&image, 0, 0, width, height).to_image();
    }
    let processed = if cape_slot && texture::java_static_cape_layout(image.dimensions()) {
        image
    } else if is_cape {
        texture::cape(image)?
    } else {
        texture::skin(image, transparent)?
    };
    let slim = !is_cape && texture::slim(&processed);
    let elytra_pixels = is_cape && animation.as_ref()
        .map_or_else(|| texture::cape_has_elytra(&processed), |clip| clip.contains_elytra());
    let rgba = texture::atlas_image(&processed, is_cape);
    let dimensions = processed.dimensions();
    let wants_hd = HdImage::keeps_hd(dimensions, is_cape);
    let hd = match &animation {
        Some(clip) => Some(crate::horizon::hd_atlas::HdImage::for_animation(
            processed, clip,
        )),
        None => crate::horizon::hd_atlas::HdImage::from_processed(processed, is_cape),
    }
    .map(Arc::new);
    let retry_hd = wants_hd && hd.is_none();
    if retry_hd {
        log::debug!(
            "Horizon CSL 当前高清驻留预算或尺寸不可用，使用兼容纹理（原尺寸 {}×{}）",
            dimensions.0,
            dimensions.1
        );
    }
    let hash = match (&hd, &animation) {
        (_, Some(_)) => format!("animated-{:x}", Sha256::digest(key.as_bytes())),
        (Some(img), None) => format!("hd{}-{:x}", img.width, Sha256::digest(&img.rgba)),
        (None, None) if retry_hd => format!("compat-{:x}", Sha256::digest(key.as_bytes())),
        (None, None) => format!("{:x}", Sha256::digest(&rgba)),
    };
    // A complete static Cape can now have the same pixels as the independent Elytra.
    let hash = match (cape_slot, elytra_pixels, animation.is_some()) {
        (true, false, _) => format!("plain-{hash}"),
        (true, true, false) => format!("embedded-{hash}"),
        _ => hash,
    };
    let result = (
        Texture {
            location: format!(
                "{}/horizon_csl/{hash}",
                if is_cape { "capes" } else { "skins" }
            ),
            rgba: Arc::new(rgba),
            hd,
            animation,
            elytra_pixels,
        },
        slim,
    );
    Ok((result, retry_hd || budget_fallback.is_some()))
}

fn cape_metadata_path(location: &str) -> Option<String> {
    if location.starts_with("data:") {
        return None;
    }
    if let Ok(mut url) = url::Url::parse(location) {
        if !matches!(url.scheme(), "http" | "https") || !url.path().ends_with(".png") {
            return None;
        }
        url.set_path(&format!("{}.mcmeta", url.path()));
        return Some(url.into());
    }
    location
        .ends_with(".png")
        .then(|| format!("{location}.mcmeta"))
}
