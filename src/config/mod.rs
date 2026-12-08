use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
mod defaults;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use defaults::priority as builtin_source_priority;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Config {
    pub version: String,
    pub build_number: u32,
    pub loadlist: Vec<Source>,
    pub enable_transparent_skin: bool,
    pub force_load_all_textures: bool,
    pub enable_cape: bool,
    pub thread_pool_size: usize,
    pub enable_log_std_out: bool,
    pub cache_expiry: u64,
    pub force_update_skull: bool,
    pub enable_local_profile_cache: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub horizon_write_java_local_profile_cache: bool,
    pub enable_cache_auto_clean: bool,
    pub force_disable_cache: bool,
    pub horizon_security: crate::security::Policy,
    #[serde(flatten)]
    pub unknown: Map<String, Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Source {
    #[serde(default)]
    pub name: String,
    #[serde(default, rename = "type", skip_serializing_if = "String::is_empty")]
    pub api: String,
    #[serde(flatten)]
    pub options: Map<String, Value>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: "15.1".into(),
            build_number: 0,
            loadlist: defaults::sources(),
            enable_transparent_skin: true,
            force_load_all_textures: true,
            enable_cape: true,
            thread_pool_size: 8,
            enable_log_std_out: false,
            cache_expiry: 30,
            force_update_skull: false,
            enable_local_profile_cache: false,
            horizon_write_java_local_profile_cache: false,
            enable_cache_auto_clean: false,
            force_disable_cache: false,
            horizon_security: Default::default(),
            unknown: Map::new(),
        }
    }
}

impl Config {
    pub fn parse(text: &str) -> Result<Self, String> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let mut value: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let object = value.as_object_mut().ok_or("配置必须是 JSON 对象")?;
        for key in [
            "enableTransparentSkin",
            "forceLoadAllTextures",
            "enableCape",
            "enableLogStdOut",
            "forceUpdateSkull",
            "enableLocalProfileCache",
            "horizonWriteJavaLocalProfileCache",
            "enableCacheAutoClean",
            "forceDisableCache",
        ] {
            if let Some(value) = object.get_mut(key) {
                normalize_bool(value, key)?;
                if value.is_null() {
                    object.remove(key);
                }
            }
        }
        for key in ["buildNumber", "threadPoolSize", "cacheExpiry"] {
            if let Some(value) = object.get_mut(key) {
                if value.is_null() {
                    object.remove(key);
                } else {
                    let number = value
                        .as_i64()
                        .and_then(|n| i32::try_from(n).ok())
                        .or_else(|| {
                            let n = value.as_f64().or_else(|| value.as_str()?.parse().ok())?;
                            (n.fract() == 0.0 && n >= i32::MIN as f64 && n <= i32::MAX as f64)
                                .then_some(n as i32)
                        })
                        .ok_or_else(|| format!("{key} 必须是 32 位整数"))?;
                    // v15.1 将 threadPoolSize 钳到至少 2。负 TTL / 构建号仍按既有规则拒绝。
                    *value = Value::from(if key == "threadPoolSize" {
                        number.max(2)
                    } else {
                        number
                    });
                }
            }
        }
        if let Some(version) = object.get_mut("version") {
            normalize_string(version, "version", true)?;
            if version.is_null() {
                object.remove("version");
            }
        }
        let list = object.entry("loadlist").or_insert(Value::Null);
        if list.is_null() {
            *list = Value::Array(Vec::new());
        }
        if let Some(list) = list.as_array_mut() {
            list.retain(|v| !v.is_null());
            if list.len() > 256 {
                return Err("皮肤来源不能超过 256 个".into());
            }
            let defaults = defaults::sources();
            for (index, entry) in list.iter_mut().enumerate() {
                Source::normalize(entry).map_err(|err| format!("loadlist[{}].{err}", index + 1))?;
                Source::fill_named_defaults(entry, &defaults);
            }
        }
        let mut config: Self = serde_json::from_value(value).map_err(|e| e.to_string())?;
        if config.thread_pool_size > 64 {
            return Err("threadPoolSize 不能超过 64".into());
        }
        config.thread_pool_size = config.thread_pool_size.max(2);
        if config.cache_expiry > 604800 {
            return Err("cacheExpiry 必须介于 0 与 604800 秒".into());
        }
        if config.horizon_security.trusted_hosts.len() > 128 {
            return Err("信任主机不能超过 128 个".into());
        }
        for trust in &config.horizon_security.trusted_hosts {
            if trust.host.is_empty()
                || trust.host.len() > 253
                || trust
                    .host
                    .chars()
                    .any(|c| c.is_whitespace() || matches!(c, '/' | '\\' | '@' | '*' | '?' | '#'))
                || trust.ports.is_empty()
                || trust.ports.len() > 16
                || trust.ports.contains(&0)
            {
                return Err("信任主机必须为精确域名/IP 与有效端口，不允许通配符".into());
            }
        }
        Ok(config)
    }
    pub fn import_extra(&mut self, text: &str) -> Result<bool, String> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let mut entry: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        Source::normalize(&mut entry)?;
        Source::fill_named_defaults(&mut entry, &defaults::sources());
        let source: Source = serde_json::from_value(entry).map_err(|e| e.to_string())?;
        source.validate()?;
        if self.loadlist.iter().any(|s| s.same_endpoint(&source)) {
            return Ok(false);
        }
        if self.loadlist.len() >= 256 {
            return Err("皮肤来源不能超过 256 个".into());
        }
        // CSL 的 ExtraList 放在现有列表之前，导入不改写已有来源。
        self.loadlist.insert(0, source);
        Ok(true)
    }
}

fn normalize_bool(value: &mut Value, key: &str) -> Result<(), String> {
    if let Some(text) = value.as_str() {
        // Gson 的 BOOLEAN adapter 对字符串使用 Boolean.parseBoolean。
        *value = Value::Bool(text.eq_ignore_ascii_case("true"));
    }
    if value.is_null() || value.is_boolean() {
        Ok(())
    } else {
        Err(format!("{key} 必须是布尔值或字符串"))
    }
}

fn normalize_string(value: &mut Value, key: &str, coerce: bool) -> Result<(), String> {
    if coerce && (value.is_boolean() || value.is_number()) {
        *value = Value::String(value.to_string());
    }
    if value.is_null() || value.is_string() {
        Ok(())
    } else {
        Err(format!("{key} 必须是字符串"))
    }
}

pub(crate) fn provider_extension_id(kind: &str) -> Option<&str> {
    extension_id(kind, "provider:")
}

pub(crate) fn java_provider_id(kind: &str) -> Option<&str> {
    extension_id(kind, "java-provider:")
}

fn extension_id<'a>(kind: &'a str, prefix: &str) -> Option<&'a str> {
    let id = kind.strip_prefix(prefix)?;
    (!id.is_empty()
        && id.len() <= 48
        && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'))
    .then_some(id)
}

impl Source {
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn fingerprint(&self) -> [u8; 32] {
        use sha2::{Digest, Sha256};
        Sha256::digest(serde_json::to_vec(self).expect("Source contains only JSON values")).into()
    }

    fn normalize(entry: &mut Value) -> Result<(), String> {
        let fields = entry.as_object_mut().ok_or("来源必须是 JSON 对象")?;
        for (key, coerce) in [
            ("name", true),
            ("type", true),
            ("model", true),
            ("userAgent", true),
            ("apiRoot", false),
            ("sessionRoot", false),
            ("root", false),
            ("skin", false),
            ("cape", false),
            ("elytra", false),
        ] {
            if let Some(value) = fields.get_mut(key) {
                normalize_string(value, key, coerce)?;
                if key == "name" && value.is_null() {
                    fields.remove(key);
                }
            }
        }
        if let Some(value) = fields.get_mut("checkPNG") {
            normalize_bool(value, "checkPNG")?;
        }
        if fields
            .get("enabled")
            .is_some_and(|value| !value.is_null() && !value.is_boolean())
        {
            return Err("enabled 必须是真正的 JSON 布尔值".into());
        }
        Ok(())
    }

    fn fill_named_defaults(entry: &mut Value, defaults: &[Source]) {
        let Some(fields) = entry.as_object_mut() else {
            return;
        };
        if fields.get("type").is_some_and(Value::is_null) {
            fields.remove("type");
        }
        let Some(name) = fields.get("name").and_then(Value::as_str) else {
            return;
        };
        let Some(default) = defaults.iter().find(|s| s.name == name) else {
            return;
        };
        let api = fields
            .entry("type")
            .or_insert_with(|| Value::String(default.api.clone()));
        if !api
            .as_str()
            .is_some_and(|s| s.eq_ignore_ascii_case(&default.api))
        {
            return;
        }
        // 仅补齐同协议、同名内置来源的缺失字段，保留自定义地址和显式空槽。
        for (key, value) in &default.options {
            fields.entry(key.clone()).or_insert_with(|| value.clone());
        }
    }
    pub fn text(&self, key: &str) -> Option<&str> {
        self.options.get(key).and_then(Value::as_str)
    }
    pub fn enabled(&self) -> bool {
        !self.api.is_empty()
            && self
                .options
                .get("enabled")
                .and_then(Value::as_bool)
                .unwrap_or(true)
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.api.starts_with("java-provider:") {
            return java_provider_id(&self.api)
                .map(|_| ())
                .ok_or_else(|| format!("来源 {} 的 Java Provider 标识无效", self.name));
        }
        if self.api.starts_with("provider:") {
            return if provider_extension_id(&self.api).is_some()
                && self.text("root").is_some_and(|root| root.starts_with("https://") || root.starts_with("http://"))
            {
                Ok(())
            } else {
                Err(format!("来源 {} 的插件标识或 API Root 无效", self.name))
            };
        }
        match self.api.to_ascii_lowercase().as_str() {
            "gameprofile" | "mojangapi" => Ok(()),
            "legacy"
                if ["skin", "cape", "elytra"]
                    .iter()
                    .any(|k| self.text(k).is_some()) =>
            {
                Ok(())
            }
            "customskinapi" | "customskinapiplus" | "uniskinapi" | "elybyapi"
            | "minecraftcapesapi" | "wynntilsapi"
                if self.text("root").is_some_and(|s| !s.trim().is_empty()) =>
            {
                Ok(())
            }
            "legacy" | "customskinapi" | "customskinapiplus" | "uniskinapi" | "elybyapi"
            | "minecraftcapesapi" | "wynntilsapi" => {
                Err(format!("来源 {} 缺少地址参数", self.name))
            }
            _ => Err(format!(
                "来源 {} 的 API 类型不受支持：{}；原始配置会保留",
                self.name, self.api
            )),
        }
    }
    fn same_endpoint(&self, other: &Self) -> bool {
        if !self.api.eq_ignore_ascii_case(&other.api) {
            return false;
        }
        let keys: &[&str] = match self.api.to_ascii_lowercase().as_str() {
            "gameprofile" => &[],
            "mojangapi" => &["apiRoot", "sessionRoot"],
            "legacy" => &["skin", "cape", "elytra"],
            _ => &["root"],
        };
        keys.iter().all(|k| match (self.text(k), other.text(k)) {
            (None, None) => true,
            (Some(a), Some(b)) if self.api.eq_ignore_ascii_case("legacy") => a == b,
            (Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
            _ => false,
        })
    }
}

pub struct ConfigStore {
    current: Config,
    root: PathBuf,
    #[cfg(not(target_arch = "wasm32"))]
    generated: bool,
}
impl ConfigStore {
    pub fn open(root: &Path) -> Result<Self, String> {
        std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
        let mut store = Self {
            current: Config::default(),
            root: root.to_owned(),
            #[cfg(not(target_arch = "wasm32"))]
            generated: !root.join("CustomSkinLoader.json").exists(),
        };
        if root.join("CustomSkinLoader.json").exists() {
            if let Err(error) = store.read_config().map(|config| store.current = config) {
                log::warn!("Horizon CSL 首次配置无效：{error}；保留原件并尝试恢复备份");
                let mut backups: Vec<_> = std::fs::read_dir(root)
                    .map_err(|e| e.to_string())?
                    .filter_map(Result::ok)
                    .map(|e| e.path())
                    .filter(|p| {
                        p.file_name()
                            .and_then(|s| s.to_str())
                            .is_some_and(|s| s.starts_with("CustomSkinLoader.json.backup-"))
                    })
                    .collect();
                backups.sort();
                for file in backups.into_iter().rev() {
                    if let Ok(text) = std::fs::read_to_string(file) {
                        if let Ok(config) = Config::parse(&text) {
                            store.current = config;
                            break;
                        }
                    }
                }
                std::fs::write(
                    root.join("CustomSkinLoader.recovery.json"),
                    serde_json::to_vec_pretty(&store.current).map_err(|e| e.to_string())?,
                )
                .map_err(|e| e.to_string())?;
            }
        } else {
            store.save()?;
        }
        for path in [
            "LocalSkin/skins",
            "LocalSkin/capes",
            "LocalSkin/elytras",
            "ExtraList",
        ] {
            safe_create_child(root, Path::new(path)).map_err(|e| format!("{path}: {e}"))?;
        }
        for error in store.local_source_errors(&store.current) {
            // 单个路径不可写不影响启动时已经可用的其他来源。
            log::warn!("Horizon CSL 初始化本地来源失败：{error}");
        }
        Ok(store)
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn generated(&self) -> bool {
        self.generated
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn save_startup_defaults(&mut self, loadlist: Vec<Source>) -> Result<(), String> {
        if !std::fs::read(self.root.join("CustomSkinLoader.json"))
            .is_ok_and(|bytes| serde_json::to_vec_pretty(&self.current).is_ok_and(|current| bytes == current))
        {
            return Err("配置在扫描 Java 插件期间已修改".into());
        }
        let old = std::mem::replace(&mut self.current.loadlist, loadlist);
        if let Err(error) = self.save() {
            self.current.loadlist = old;
            return Err(error);
        }
        Ok(())
    }

    pub fn current(&self) -> &Config {
        &self.current
    }
    pub fn reload(&mut self) -> Result<(), String> {
        let next = self.read_config()?;
        self.check_local_sources(&next)?;
        self.current = next;
        Ok(())
    }

    fn read_config(&self) -> Result<Config, String> {
        let path = self.root.join("CustomSkinLoader.json");
        let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
        let parsed = std::str::from_utf8(&bytes)
            .map_err(|e| e.to_string())
            .and_then(Config::parse);
        match parsed {
            Ok(c) => Ok(c),
            Err(error) => {
                backup(&path, &bytes, "broken")?;
                Err(error)
            }
        }
    }

    fn check_local_sources(&self, config: &Config) -> Result<(), String> {
        let errors = self.local_source_errors(config);
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("\n"))
        }
    }

    fn local_source_errors(&self, config: &Config) -> Vec<String> {
        let mut errors = Vec::new();
        for s in config.loadlist.iter().filter(|s| s.enabled()) {
            let legacy = s.api.eq_ignore_ascii_case("Legacy");
            let wynntils = s.api.eq_ignore_ascii_case("WynntilsAPI");
            let keys: &[_] = if legacy {
                &["skin", "cape", "elytra"]
            } else if [
                "CustomSkinAPI",
                "CustomSkinAPIPlus",
                "UniSkinAPI",
                "ElyByAPI",
                "MinecraftCapesAPI",
                "WynntilsAPI",
            ]
            .iter()
            .any(|api| s.api.eq_ignore_ascii_case(api))
            {
                &["root"]
            } else {
                continue;
            };
            for key in keys {
                let Some(value) = s.text(key).filter(|value| !value.trim().is_empty()) else {
                    continue;
                };
                if value.starts_with("http://")
                    || value.starts_with("https://")
                    || value.starts_with("data:")
                {
                    continue;
                }
                let normalized = value.replace("{USERNAME}", "init");
                let path = Path::new(&normalized);
                let directory = if legacy || wynntils {
                    path.parent().unwrap_or(path)
                } else {
                    path
                };
                let error = |e: &dyn std::fmt::Display| {
                    format!("来源 {:?} 的 {key} 路径 {:?}：{e}", s.name, value)
                };
                // 先检查完整模板，禁止绝对路径和任何逃离数据目录的组件。
                if let Err(e) =
                    local_components(path).and_then(|_| safe_create_child(&self.root, directory))
                {
                    errors.push(error(&e));
                }
            }
        }
        errors
    }
    pub fn save(&self) -> Result<(), String> {
        let text = serde_json::to_vec_pretty(&self.current).map_err(|e| e.to_string())?;
        let path = self.root.join("CustomSkinLoader.json");
        if path.exists() {
            backup(
                &path,
                &std::fs::read(&path).map_err(|e| e.to_string())?,
                "backup",
            )?;
        }
        let temp = self.root.join("CustomSkinLoader.json.new");
        std::fs::write(&temp, text).map_err(|e| e.to_string())?;
        std::fs::rename(temp, path).map_err(|e| e.to_string())
    }
    pub fn import_directory(&mut self) -> Result<Vec<String>, String> {
        let mut files: Vec<_> = std::fs::read_dir(self.root.join("ExtraList"))
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| {
                p.is_file()
                    && p.extension().and_then(|e| e.to_str()).is_some_and(|e| {
                        e.eq_ignore_ascii_case("json") || e.eq_ignore_ascii_case("txt")
                    })
            })
            .collect();
        files.sort();
        let mut messages = Vec::new();
        let mut next = self.current.clone();
        let mut imported = Vec::new();
        // 反向插入保持文件名字典序；同一次导入也参与去重。
        for file in files.into_iter().rev() {
            let bytes = std::fs::read(&file).map_err(|e| e.to_string())?;
            match std::str::from_utf8(&bytes)
                .map_err(|e| e.to_string())
                .and_then(|s| next.import_extra(s))
            {
                Ok(_) => imported.push(file),
                Err(e) => {
                    backup(&file, &bytes, "broken")?;
                    messages.push(e);
                }
            }
        }
        if !imported.is_empty() {
            self.check_local_sources(&next)?;
            let old = std::mem::replace(&mut self.current, next);
            if let Err(e) = self.save() {
                self.current = old;
                return Err(e);
            }
            // 仅在配置持久化后标记已导入，原文件保留为可恢复副本。
            for file in imported {
                let to = file.with_extension(format!(
                    "{}.imported",
                    file.extension().and_then(|s| s.to_str()).unwrap_or("json")
                ));
                if !to.exists() {
                    std::fs::rename(file, to).map_err(|e| e.to_string())?;
                }
            }
        }
        Ok(messages)
    }
}

fn local_components(path: &Path) -> Result<Vec<&std::ffi::OsStr>, std::io::Error> {
    use std::path::Component;
    path.components()
        .filter_map(|c| match c {
            Component::CurDir => None,
            Component::Normal(part) if !part.to_string_lossy().contains([':', '\\', '\0']) => {
                Some(Ok(part))
            }
            _ => Some(Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "路径必须在 CustomSkinLoader 数据目录内",
            ))),
        })
        .collect()
}

fn safe_create_child(root: &Path, directory: &Path) -> std::io::Result<()> {
    use std::io::{Error, ErrorKind};
    let root = root.canonicalize()?;
    let mut current = root.clone();
    for part in local_components(directory)? {
        if part.to_string_lossy().contains("{UUID}")
            || part.to_string_lossy().contains("{STANDARD_UUID}")
        {
            // 启动时不知道玩家 UUID，只创建可确定的前缀。
            break;
        }
        current.push(part);
        let canonical = match current.canonicalize() {
            Ok(path) => path,
            Err(error) if error.kind() == ErrorKind::NotFound => {
                match std::fs::create_dir(&current) {
                    Ok(()) => {}
                    Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                    Err(error) => return Err(error),
                }
                current.canonicalize()?
            }
            Err(error) => return Err(error),
        };
        if !canonical.starts_with(&root) || !canonical.is_dir() {
            return Err(Error::new(
                ErrorKind::PermissionDenied,
                "目录不是数据目录内的有效目录",
            ));
        }
        current = canonical;
    }
    Ok(())
}

fn backup(path: &Path, bytes: &[u8], kind: &str) -> Result<(), String> {
    use std::io::Write;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_nanos();
    let target = path.with_file_name(format!(
        "{}.{}-{stamp}",
        path.file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("config"),
        kind
    ));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(target)
        .map_err(|e| e.to_string())?;
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(|e| e.to_string())
}
