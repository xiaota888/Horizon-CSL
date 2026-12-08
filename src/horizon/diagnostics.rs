// SPDX-License-Identifier: GPL-3.0-only
//! Optional, bounded JSONL diagnostics for an isolated game session.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs::OpenOptions,
    io::{BufWriter, Write},
    path::PathBuf,
    sync::{
        OnceLock,
        atomic::{AtomicU64, Ordering::Relaxed},
        mpsc::{self, SyncSender},
    },
    time::{Duration, Instant},
};

static OUTPUT: OnceLock<Option<SyncSender<Value>>> = OnceLock::new();
static DROPPED: AtomicU64 = AtomicU64::new(0);
static NEXT_JAVA_PROFILE: AtomicU64 = AtomicU64::new(1);

pub fn start() {
    OUTPUT.get_or_init(|| {
        let path = PathBuf::from(std::env::var_os("HORIZON_CSL_DIAGNOSTICS")?);
        if !path.is_absolute() {
            return None;
        }
        let file = match OpenOptions::new().write(true).create_new(true).open(path) {
            Ok(file) => file,
            Err(error) => {
                log::warn!("Horizon CSL 无法创建诊断文件：{error}");
                return None;
            }
        };
        let (tx, rx) = mpsc::sync_channel(256);
        std::thread::Builder::new()
            .name("CSL diagnostics".into())
            .spawn(move || {
                let mut writer = BufWriter::new(file);
                for event in rx {
                    if serde_json::to_writer(&mut writer, &event).is_err()
                        || writer
                            .write_all(b"\n")
                            .and_then(|_| writer.flush())
                            .is_err()
                    {
                        break;
                    }
                }
            })
            .ok()?;
        Some(tx)
    });
    event(|| json!({"event":"client_setup", "version":env!("CARGO_PKG_VERSION")}));
}

pub fn enabled() -> bool {
    OUTPUT.get().is_some_and(Option::is_some)
}

pub fn event(record: impl FnOnce() -> Value) {
    if let Some(Some(output)) = OUTPUT.get()
        && output.try_send(record()).is_err()
    {
        DROPPED.fetch_add(1, Relaxed);
    }
}

pub(crate) fn java_profile_request(provider: &str, operation: &str) -> Option<u64> {
    if !enabled() {
        return None;
    }
    let request_id = NEXT_JAVA_PROFILE.fetch_add(1, Relaxed);
    event(|| json!({"event":"java_profile_request", "request_id":request_id,
        "provider":provider, "operation":operation}));
    Some(request_id)
}

pub(crate) fn java_profile_response(
    request_id: u64,
    provider: &str,
    operation: &str,
    response: &crate::error::Result<crate::profile::Profile>,
) {
    event(|| {
        use crate::{error::Error, profile::Model};
        let (outcome, profile) = match response {
            Ok(profile) => ("success", Some(profile)),
            Err(Error::NotFound) => ("absent", None),
            Err(Error::Cancelled) => ("cancelled", None),
            Err(_) => ("failed", None),
        };
        json!({"event":"java_profile_response", "request_id":request_id,
            "provider":provider, "operation":operation, "outcome":outcome,
            "skin":profile.is_some_and(|p| p.skin.is_some()),
            "cape":profile.is_some_and(|p| p.cape.is_some()),
            "elytra":profile.is_some_and(|p| p.elytra.is_some()),
            "model":profile.map(|p| match p.model {
                Model::Auto => "auto",
                Model::Classic => "classic",
                Model::Slim => "slim",
            })})
    });
}

fn fingerprint(value: &str) -> String {
    format!("{:x}", Sha256::digest(value.as_bytes()))
}

pub fn roster_add(actions: u8, uuid: u128, snapshot: &super::server_profiles::Snapshot) {
    event(|| {
        let property = snapshot.property.as_ref();
        json!({"event":"roster_add", "actions":actions, "uuid":format!("{uuid:032x}"),
            "name":snapshot.name, "epoch":snapshot.epoch, "revision":snapshot.revision,
            "property_bytes":property.map(|p| p.value.len()),
            "property_sha256":property.map(|p| fingerprint(&p.value)),
            "signature_sha256":property.and_then(|p| p.signature.as_deref()).map(fingerprint)})
    });
}

pub fn login(epoch: u64) {
    event(|| json!({"event":"login", "epoch":epoch}));
}

pub fn roster_remove(uuid: u128, epoch: u64) {
    event(|| json!({"event":"roster_remove", "uuid":format!("{uuid:032x}"), "epoch":epoch}));
}

pub fn tab_change(uuid: u128, epoch: u64, location: Option<&str>, signed: Option<bool>) {
    event(|| {
        json!({"event":"tab_skin_changed", "uuid":format!("{uuid:032x}"), "epoch":epoch,
        "location":location,"signed_skin":signed})
    });
}

pub fn spectator_view(view: Option<&super::spectator::View>) {
    event(|| match view {
        Some(current) => json!({"event":"spectator_view", "epoch":current.epoch,
            "entity":current.target.map(|target| target.0),
            "uuid":current.target.and_then(|target| target.1).map(|uuid| format!("{uuid:032x}")),
            "cape":current.target_cape,"skins_revision":current.skins_revision}),
        None => json!({"event":"spectator_exit"}),
    });
}

pub(crate) fn checked_profile(
    id: &super::Identity,
    property: &crate::profile::Property,
    result: &crate::error::Result<crate::profile::resolver::CheckedGameProfile>,
) {
    event(|| {
        // The resolver returns success only after signature, identity and URL checks.
        let (status, skin, cape, elytra) = match result {
            Ok(checked) => (
                if property.signature.is_some() {
                    "verified"
                } else {
                    "unsigned"
                },
                checked.profile.skin.is_some(),
                checked.profile.cape.is_some(),
                checked.profile.elytra.is_some(),
            ),
            Err(crate::error::Error::Security(_)) => ("rejected", false, false, false),
            Err(
                crate::error::Error::Network(_)
                | crate::error::Error::Io(_)
                | crate::error::Error::Cancelled,
            ) => ("unavailable", false, false, false),
            Err(_) => ("invalid", false, false, false),
        };
        json!({"event":"profile_checked", "uuid":format!("{:032x}",id.uuid), "epoch":id.epoch,
            "revision":id.revision, "property_sha256":fingerprint(&property.value),
            "signature_sha256":property.signature.as_deref().map(fingerprint),
            "status":status, "skin":skin,"cape":cape,"elytra":elytra,
            "slot_rejections":result.as_ref().ok().map(|checked| checked.rejected)})
    });
}

#[derive(Default)]
pub(crate) struct Frame {
    pub textures: usize,
    pub animations: usize,
    pub uploads: u64,
    pub bytes: u64,
    pub unchanged: u64,
    pub prepare_ns: u128,
    pub patch_ns: u128,
}

#[derive(Default)]
struct Frames {
    count: u64,
    uploads: u64,
    bytes: u64,
    skipped: u64,
    skips: u64,
    contended: u64,
    poisoned: u64,
    max_textures: usize,
    max_animations: usize,
    last: Option<(usize, usize)>,
    prepare_ns: u128,
    patch_ns: u128,
    elapsed_ns: u128,
    max_update_ns: u128,
    max_uploads_per_frame: u64,
}

static SLOT_UPLOADS: AtomicU64 = AtomicU64::new(0);
static REPLACEMENTS: AtomicU64 = AtomicU64::new(0);
static METADATA_REQUESTS: AtomicU64 = AtomicU64::new(0);
static METADATA_JOINED: AtomicU64 = AtomicU64::new(0);
static CACHE_HITS: AtomicU64 = AtomicU64::new(0);
static CACHE_MISSES: AtomicU64 = AtomicU64::new(0);
static RELEASED: AtomicU64 = AtomicU64::new(0);

pub fn slot_upload(replaced: bool) {
    if enabled() {
        SLOT_UPLOADS.fetch_add(1, Relaxed);
        if replaced {
            REPLACEMENTS.fetch_add(1, Relaxed);
        }
    }
}

pub fn extra_large_upload(revision: u64, location: &str, size: (u32, u32),
    previous: Option<(u32, u32)>, replaced: Option<&str>) {
    event(|| json!({"event":"extra_large_upload","atlas_revision":revision,
        "slot":super::hd_atlas::EXTRA_LARGE_SLOT,"location":location,
        "width":size.0,"height":size.1,"previous_size":previous,"replaced":replaced}));
}

pub fn extra_large_fallback(revision: u64, location: &str, original: (u32, u32),
    reserved: bool, owner: Option<(String, bool)>) {
    let reason = if !reserved {
        "atlas_slot_missing"
    } else if owner.as_ref().is_some_and(|(key, kept)| key != location && *kept) {
        "tier_busy"
    } else {
        "host_capacity_or_busy"
    };
    event(|| json!({"event":"extra_large_fallback_requested","atlas_revision":revision,
        "slot":super::hd_atlas::EXTRA_LARGE_SLOT,"location":location,"source_size":original,
        "owner":owner.map(|(key, _)| key),"reason":reason}));
}

pub fn retired_hd_upload(revision: u64, location: &str) {
    event(|| json!({"event":"hd_retired_upload_rejected","location":location,"atlas_revision":revision}));
}

pub fn extra_large_compatibility_alias(revision: u64, location: &str, original: (u32, u32),
    shown: (u32, u32)) {
    event(|| json!({"event":"extra_large_compatibility_alias","location":location,
        "atlas_revision":revision,"source_size":original,"alias_size":shown}));
}

pub fn atlas_lifecycle(frame: u64, revision: u64, slots: usize, staged: usize, large_bytes: usize,
    composites: usize, composite_bytes: usize) {
    event(|| {
        let owner = super::hd_atlas::extra_large_owner(revision);
        let current = owner.as_ref().map(|(location, _)| super::texture_is_current(location));
        json!({"event":"atlas_lifecycle", "frame": frame, "atlas_revision": revision,
            "occupied_hd_slots":slots, "live_staged_entries":staged, "cpu_hd_large_bytes":large_bytes,
            "cpu_composites":composites, "cpu_composite_bytes":composite_bytes,
            "extra_large_owner":owner.as_ref().map(|(location, _)| location),
            "extra_large_kept":owner.as_ref().map(|(_, kept)| kept),
            "extra_large_current":current})
    });
}

pub fn animation_upload(revision: u64, location: &str, width: u32, height: u32, composed: bool, pixels: &[u8]) {
    event(|| json!({"event":"animation_patch_queued", "atlas_revision": revision,
        "location":location, "width":width, "height":height, "composed":composed,
        "sha256":format!("{:x}", Sha256::digest(pixels))}));
}

pub(crate) fn metadata(joined: bool) {
    if enabled() {
        if joined {
            &METADATA_JOINED
        } else {
            &METADATA_REQUESTS
        }
        .fetch_add(1, Relaxed);
    }
}

pub(crate) fn cache(hit: bool) {
    if enabled() {
        if hit { &CACHE_HITS } else { &CACHE_MISSES }.fetch_add(1, Relaxed);
    }
}

pub(crate) fn released_animation() {
    if enabled() {
        RELEASED.fetch_add(1, Relaxed);
    }
}

use super::hd_atlas::Skip;

struct Window {
    since: Instant,
    totals: Frames,
}

impl Window {
    fn new(since: Instant) -> Self {
        Self {
            since,
            totals: Frames::default(),
        }
    }

    fn observe(
        &mut self,
        now: Instant,
        sample: Result<&Frame, Skip>,
        elapsed: u128,
    ) -> Option<Frames> {
        let totals = &mut self.totals;
        totals.elapsed_ns += elapsed;
        totals.max_update_ns = totals.max_update_ns.max(elapsed);
        match sample {
            Ok(frame) => {
                totals.count += 1;
                totals.uploads += frame.uploads;
                totals.bytes += frame.bytes;
                totals.prepare_ns += frame.prepare_ns;
                totals.patch_ns += frame.patch_ns;
                totals.skipped += frame.unchanged;
                totals.max_uploads_per_frame = totals.max_uploads_per_frame.max(frame.uploads);
                totals.last = Some((frame.textures, frame.animations));
                totals.max_textures = totals.max_textures.max(frame.textures);
                totals.max_animations = totals.max_animations.max(frame.animations);
            }
            Err(reason) => {
                totals.skips += 1;
                totals.contended += u64::from(matches!(reason, Skip::Contended));
                totals.poisoned += u64::from(matches!(reason, Skip::Poisoned));
            }
        }
        if now.duration_since(self.since) < Duration::from_secs(2) {
            return None;
        }
        self.since = now;
        Some(std::mem::take(totals))
    }
}

pub(crate) fn frame(sample: Result<&Frame, Skip>, started: Instant) {
    thread_local! { static WINDOW: std::cell::RefCell<Option<Window>> = const { std::cell::RefCell::new(None) }; }
    WINDOW.with_borrow_mut(|state| {
        let window = state.get_or_insert_with(|| Window::new(started));
        let now = Instant::now();
        let duration = now.duration_since(window.since);
        let Some(totals) = window.observe(now, sample, now.duration_since(started).as_nanos()) else { return; };
        event(|| json!({"event":"atlas_window","window_ms":duration.as_millis(),
            "frame_count":totals.count+totals.skips,"diagnostic_sample_count":totals.count,
            "animation_update_skips":totals.skips,"lock_contention_skips":totals.contended,
            "poisoned_lock_skips":totals.poisoned,"revision_skips":totals.skips-totals.poisoned-totals.contended,
            "active_textures":totals.last.map(|p|p.0),"active_animations":totals.last.map(|p|p.1),
            "max_active_textures":totals.last.map(|_|totals.max_textures),
            "max_active_animations":totals.last.map(|_|totals.max_animations),
            "cpu_frame_prepare_ns":totals.prepare_ns,"cpu_patch_queue_ns":totals.patch_ns,
            "live_animation_source_bytes":crate::texture::cape_animation::live_source_bytes(),
            "animation_uploads":totals.uploads,"animation_bytes":totals.bytes,
            "max_uploads_per_frame":totals.max_uploads_per_frame,"unchanged_samples":totals.skipped,
            "update_ns":totals.elapsed_ns,"max_update_ns":totals.max_update_ns,
            "slot_uploads":SLOT_UPLOADS.swap(0, Relaxed),"slot_replacements":REPLACEMENTS.swap(0, Relaxed),
            "metadata_fetches":METADATA_REQUESTS.swap(0, Relaxed), "metadata_joined":METADATA_JOINED.swap(0, Relaxed),
            "prepared_cache_hits":CACHE_HITS.swap(0, Relaxed),"prepared_cache_misses":CACHE_MISSES.swap(0, Relaxed),
            "animation_resources_released":RELEASED.swap(0, Relaxed),"dropped_events":DROPPED.swap(0, Relaxed)}));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_skipped_window_partitions_lock_and_revision_failures() {
        use crate::horizon::hd_atlas::Skip;
        let start = Instant::now();
        let mut win = Window::new(start);
        assert!(win.observe(start, Err(Skip::Poisoned), 7).is_none());
        assert!(win.observe(start, Err(Skip::Revision), 3).is_none());
        let t = start + Duration::from_secs(2);
        let skipped = win.observe(t, Err(Skip::Contended), 1).unwrap();
        assert_eq!(
            (
                skipped.count,
                skipped.skips,
                skipped.poisoned,
                skipped.contended,
                skipped.last
            ),
            (0, 3, 1, 1, None)
        );
        let next = win
            .observe(t + Duration::from_secs(2), Ok(&Frame::default()), 0)
            .unwrap();
        assert_eq!(
            (
                next.count,
                next.skips,
                next.poisoned,
                next.contended,
                next.last
            ),
            (1, 0, 0, 0, Some((0, 0)))
        );
    }

    #[test]
    fn window_keeps_maximum_when_activity_falls_and_resets_after_emission() {
        use crate::horizon::hd_atlas::Skip;
        let start = Instant::now();
        let mut window = Window::new(start);
        let peak = Frame {
            textures: 9,
            animations: 6,
            ..Frame::default()
        };
        let zero = Frame::default();
        assert!(window.observe(start, Ok(&peak), 17).is_none());
        assert!(window.observe(start, Err(Skip::Contended), 0).is_none());
        let boundary = start + Duration::from_secs(2);
        let first = window.observe(boundary, Ok(&zero), 3).unwrap();
        assert_eq!((first.count, first.skips, first.contended), (2, 1, 1));
        assert_eq!(
            (first.max_textures, first.max_animations, first.last),
            (9, 6, Some((0, 0)))
        );
        assert_eq!((first.elapsed_ns, first.max_update_ns), (20, 17));
        let next = window
            .observe(boundary + Duration::from_secs(2), Err(Skip::Revision), 0)
            .unwrap();
        assert_eq!(
            (next.count, next.skips, next.contended, next.last),
            (0, 1, 0, None)
        );
        assert_eq!((next.max_textures, next.max_animations), (0, 0));
    }

    #[test]
    fn property_fingerprints_track_exact_wire_bytes() {
        assert_eq!(
            fingerprint("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_ne!(fingerprint("abc"), fingerprint("abc\n"));
        assert_ne!(fingerprint("YQ"), fingerprint("YQ=="));
    }
}

pub fn geometry(s: super::live_geometry::GeometryStats) {
    event(|| {
        json!({"event":"geometry_memory","active_models":s.active,"polygon_capacity_bytes":s.polygon_capacity_bytes,
        "hits":s.hits,"builds":s.builds,"failed_builds":s.failed_builds,"collected":s.collected,"generation_changes":s.generation_changes})
    });
}
