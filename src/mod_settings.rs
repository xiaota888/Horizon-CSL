use std::sync::atomic::{AtomicU8, Ordering};

use crate::config::Config;
use mod_api::{ClientHost, Registrar, SettingSpec};

const CAPE: &str = "cape";
const TRANSPARENT_SKIN: &str = "transparent_skin";
const CHOICES: [&str; 3] = [
    "horizon_csl.settings.use_json",
    "horizon_csl.settings.on",
    "horizon_csl.settings.off",
];

static APPEARANCE: AtomicU8 = AtomicU8::new(0);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Appearance(u8);

impl Appearance {
    pub(crate) fn from_choices(cape: Option<u32>, transparent_skin: Option<u32>) -> Self {
        let choice = |value: Option<u32>| match value {
            Some(1) => 1,
            Some(2) => 2,
            _ => 0,
        };
        Self(choice(cape) | (choice(transparent_skin) << 2))
    }

    pub(crate) fn current() -> Self {
        Self(APPEARANCE.load(Ordering::Relaxed))
    }

    pub(crate) fn apply_to(self, config: &mut std::borrow::Cow<'_, Config>) {
        if self.0 != 0 {
            self.apply(config.to_mut());
        }
    }

    pub(crate) fn apply(self, config: &mut Config) {
        if let Some(on) = override_value(self.0 & 3) {
            config.enable_cape = on;
        }
        if let Some(on) = override_value(self.0 >> 2) {
            config.enable_transparent_skin = on;
        }
    }
}

fn override_value(choice: u8) -> Option<bool> {
    match choice {
        1 => Some(true),
        2 => Some(false),
        _ => None,
    }
}

pub(crate) fn register(registrar: &mut dyn Registrar) {
    for (key, label, tooltip) in [
        (CAPE, "horizon_csl.settings.cape", "horizon_csl.settings.cape.help"),
        (
            TRANSPARENT_SKIN,
            "horizon_csl.settings.transparent_skin",
            "horizon_csl.settings.transparent_skin.help",
        ),
    ] {
        let setting = SettingSpec::choice(key, label, CHOICES, 0).tooltip(tooltip);
        if let Err(error) = registrar.register_setting(setting) {
            log::warn!("Horizon CSL 无法注册外观设置 {key}：{error}");
        }
    }
}

pub(crate) fn capture(host: &dyn ClientHost) {
    let appearance = Appearance::from_choices(
        host.setting_choice(CAPE),
        host.setting_choice(TRANSPARENT_SKIN),
    );
    APPEARANCE.store(appearance.0, Ordering::Relaxed);
}

