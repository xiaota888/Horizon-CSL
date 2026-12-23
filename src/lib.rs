//! The native mod: the launcher compiles this crate against the pinned game and calls `hooks()`.
//! Each method of `Hooks` is one moment in the game; implement the ones the mod needs
//! (docs/modding/src/start/writing-hooks.md). Need a moment no hook covers? See
//! docs/modding/src/concepts/native-route.md.
#[cfg(not(target_arch = "wasm32"))]
mod cache_file;
pub mod config;
pub mod error;
pub mod horizon;
#[cfg(not(target_arch = "wasm32"))]
mod mod_settings;
#[cfg(not(target_arch = "wasm32"))]
pub mod network;
pub mod profile;
#[cfg(not(target_arch = "wasm32"))]
pub mod provider;
pub mod security;
pub mod texture;
#[cfg(test)]
extern crate self as horizon_csl;
#[cfg(test)]
mod test_suite;
#[cfg(all(test, not(target_arch = "wasm32")))]
#[test]
fn native_menu_profile_overrides_preserve_json_defaults() {
    let mut config = config::Config {
        enable_cape: false,
        enable_transparent_skin: true,
        ..Default::default()
    };
    mod_settings::Appearance::from_choices(None, Some(99)).apply(&mut config);
    assert!(!config.enable_cape);
    assert!(config.enable_transparent_skin);
    mod_settings::Appearance::from_choices(Some(1), Some(2)).apply(&mut config);
    assert!(config.enable_cape);
    assert!(!config.enable_transparent_skin);
}

use mod_api::{self, ClientHost, ClientSetupEvent, ClientStoppingEvent, Hooks};

const HORIZON_BUILD: &str = "c666da0";

#[derive(Default)]
struct Mod;

#[mod_api::horizon_mod]
impl Hooks for Mod {
    #[cfg(not(target_arch = "wasm32"))]
    fn register(&self, registrar: &mut dyn mod_api::Registrar, _: &mod_api::RegistrationContext) {
        mod_settings::register(registrar);
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut mod_api::ClientTickPostEvent) {
        mod_settings::capture(host);
    }

    fn register_runtime_sprites(
        &self,
        _: &mod_api::RegistrationContext,
        event: &mut mod_api::RegisterRuntimeSpritesEvent<'_>,
    ) {
        use horizon::hd_atlas::{SLOT_COUNT, SLOT_SIZE, slot_key};
        let mut png = std::io::Cursor::new(Vec::new());
        if let Err(error) = image::DynamicImage::new_rgba8(SLOT_SIZE, SLOT_SIZE)
            .write_to(&mut png, image::ImageFormat::Png)
        {
            log::warn!("Horizon CSL 高清槽位初始化失败：{error}");
            return;
        }
        let png = png.into_inner();
        for slot in 0..SLOT_COUNT {
            if let Ok(id) = mod_api::Identifier::parse(&slot_key(slot)) {
                event.sprites.push(mod_api::RuntimeSprite {
                    atlas: mod_api::TextureAtlas::Gui,
                    id,
                    png: png.clone(),
                });
            }
        }
    }

    fn client_setup(&self, _: &mut dyn ClientHost, _: &mut ClientSetupEvent) {
        let _ = log::set_logger(&LOGGER);
        log::set_max_level(log::LevelFilter::Info);
        #[cfg(not(target_arch = "wasm32"))]
        horizon::diagnostics::start();
        log::info!(
            "Horizon CSL {} 初始化；目标 Horizon {} / Minecraft 26.3",
            env!("CARGO_PKG_VERSION"), HORIZON_BUILD
        );
    }
    fn client_resources_reloaded(
        &self,
        _: &mut dyn ClientHost,
        _: &mut mod_api::ClientResourcesReloadedEvent,
    ) {
        #[cfg(not(target_arch = "wasm32"))]
        horizon::diagnostics::event(|| serde_json::json!({"event":"resources_reloaded"}));
    }
    fn client_disconnecting(&self, _: &dyn ClientHost, _: &mut mod_api::ClientDisconnectingEvent) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let epoch = horizon::server_profiles::epoch();
            horizon::stop();
            horizon::diagnostics::event(|| {
                serde_json::json!({"event":"disconnect", "old_epoch":epoch,
                "new_epoch":horizon::server_profiles::epoch()})
            });
        }
    }
    fn client_stopping(&self, _: &mut dyn ClientHost, _: &mut ClientStoppingEvent) {
        #[cfg(not(target_arch = "wasm32"))]
        horizon::stop();
    }
}

struct ConsoleLogger;

pub fn note_hd_upload(location: &str, width: u32, height: u32) {
    log::info!("Horizon CSL 高清图集上传 {width}×{height} {location}");
    #[cfg(not(target_arch = "wasm32"))]
    horizon::diagnostics::event(
        || serde_json::json!({"event":"hd_upload","width":width,"height":height,"location":location}),
    );
}

#[cfg(not(target_arch = "wasm32"))]
pub fn note_pack_composite(location: &str, width: u32, height: u32, revision: u64) {
    horizon::diagnostics::event(|| serde_json::json!({
        "event":"pack_composite_uploaded", "location":location,
        "width":width, "height":height, "atlas_revision":revision
    }));
}
#[cfg(not(target_arch = "wasm32"))]
pub fn note_invalid_pack_wings(error: &str) {
    log::warn!("Horizon CSL 资源包旧版翼图片不可用，由宿主继续处理现代翼资源：{error}");
}

#[cfg(not(target_arch = "wasm32"))]
pub fn note_atlas_fallback(location: &str, revision: u64, width: u32, height: u32) {
    use std::{cell::RefCell, collections::HashSet};
    thread_local! {
        static WARNED: RefCell<(u64, HashSet<String>)> = RefCell::new((0, HashSet::new()));
    }
    WARNED.with_borrow_mut(|(previous, seen)| {
        if *previous != revision { *previous = revision; seen.clear(); }
        if seen.len() < 128 && seen.insert(location.to_owned()) {
            log::warn!("Horizon CSL 高清图集没有可用槽，暂用 64px 兼容纹理（原尺寸 {width}×{height}）");
            horizon::diagnostics::event(|| serde_json::json!({"event":"hd_fallback","width":width,"height":height,"location":location,"revision":revision}));
        }
    });
}
static LOGGER: ConsoleLogger = ConsoleLogger;
#[cfg(not(target_arch = "wasm32"))]
static LOG_STDOUT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
impl log::Log for ConsoleLogger {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        metadata.level() <= log::Level::Info
    }
    fn log(&self, record: &log::Record<'_>) {
        if self.enabled(record.metadata()) {
            #[cfg(not(target_arch = "wasm32"))]
            {
                use std::io::Write;
                let level = record.level();
                let args = record.args();
                let _ = writeln!(std::io::stderr().lock(), "[Horizon CSL][{level}] {args}");
                if LOG_STDOUT.load(std::sync::atomic::Ordering::Relaxed) {
                    let _ = writeln!(std::io::stdout().lock(), "[Horizon CSL][{level}] {args}");
                }
            }
            #[cfg(target_arch = "wasm32")]
            eprintln!("[Horizon CSL][{}] {}", record.level(), record.args());
        }
    }
    fn flush(&self) {}
}
