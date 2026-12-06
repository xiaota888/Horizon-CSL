# Java CSL v15.1 与 Horizon CSL 0.2.7.0 功能矩阵

上游固定于 `5830503dfce07eb272a58754f3d748ba77415107`。Java 路径相对 `Common/src/main/java/customskinloader/`。先记录本轮直接证据，再附基线逐项源码对照。后表的历史“实机”只对测试当时版本有效。

## 本轮状态更新

| 能力 | Java 源码 | Horizon 源码 | 本轮状态和证据 |
|---|---|---|---|
| 原版默认 Provider、首次配置与 ExtraList | `Config.initConfig/loadConfig/loadExtraList`、`PluginLoader.DEFAULT_PLUGINS` | `config/defaults.rs::sources`、`ConfigStore::import_directory` | 已实现且自动化测试验证。原版 11 项顺序与用户追加配置保留。公网范围见 Provider 报告 |
| Provider 逐槽解析与恢复 | `CustomSkinLoader.loadProfile0`、`UserProfile.mix` | `Resolver::resolve_at_target`、`RenderSelection::accept` | 已实现且实机验证。双端回环坏图、HTML、404 及后续来源。有失败时保留有效槽 |
| 已签名 GameProfile | `GameProfileLoader.getTextures`、`FakeSkinManager.getUserProfile` | `server_profiles.rs::validate_property`、`provider::verify_property` | 已实现且实机验证，本机正式 Secure Profile 服。公网多玩家名册待验 |
| HTTP 缓存与缓存键 | `HttpRequestUtil.loadFromCache`、`HttpTextureUtil.toHttpTextureInfo` | `network.rs::Http::fetch_checked_at` | 已实现且自动化测试验证。旧键只在相同信任作用域重用，明确缺失退役匹配键。HTTP 200/304 和重定向校验回归 |
| Java ProfileCache 读取 | `profile/ProfileCache.java::loadLocalProfile` | `profile/java_cache.rs::load`、`Resolver::resolve_at_target` | 部分实现。显式 UUID/来源映射、本地损坏修复、重复读取自动化通过。未做全量自动迁移 |
| 旧版翼、现代装备翼、资源重载 | `FakeCapeBuffer.loadElytra/attachElytra` | `pack_wings::prepare_legacy/select`、`pack_sprites.rs`、`elytra.rs` | 已实现且实机验证，双端六次重载。Java 像素合成行为以宿主独立贴图实现，仍有细节差异 |
| 高清 512/1024 Skin | `FakeSkinBuffer.parseUserSkin` | `hd_atlas::HdImage::from_processed`、`store_hd_skin.rs` | 已实现且实机验证，两款模型和三名玩家同场景。大于 1024 或图集超预算仍可能回退，512/1024 外层走宿主网格 |
| 头颅、第一/第三人称、旁观、聊天、Tab | `FakeSkinManager` 和宿主渲染 | `mixins/{item_head,block_head,tab_faces,inline_profiles}.rs`、`head.rs` | 本轮双端实机可见手持和放置头颅、两种视角、不同玩家头像。双端跨维度及退出清理通过，场景细分见测试报告 |
| Java ServiceLoader 及第三方 Loader 文件 | `plugin/PluginLoader.loadPlugins`、`ICustomSkinLoaderPlugin` | `Resolver::source` | 未实现。Rust 原生插件协议待设计。Java 二进制运行要求与纯 Rust 运行环境不同 |

## 历史源码对照与证据

下面保留 0.2.6.11 对 0.2.6.10 基线的逐项审查。该表中待修的 Profile JSON、标量、UUID、缓存语义已经在 0.2.6.11 修复，仍以对应源码和本轮自动化为准。[0.2.6.11 核心审计](core-audit-0.2.6.11.md)

| 能力 | Java 文件与入口 | Horizon 文件与入口 | 基线状态及证据 | 差异与本轮决定 |
|---|---|---|---|---|
| 初始化、停机、连接代次 | `CustomSkinLoader.initLogger/initConfig`，各 Loader 启动器 | `lib.rs::client_setup/client_disconnecting/client_stopping`，`runtime.rs::Runtime::start/stop` | 已实现且实机验证，双端 client_setup、清空代次记录 | Rust 回调取代 JVM 静态启动。保持 |
| 首装默认、版本升级、损坏配置 | `config/Config.loadConfig0/loadConfig/saveConfig/updateLoadlist` | `config/mod.rs::ConfigStore::open/reload/save`、`Source::fill_named_defaults` | 已实现且自动化测试验证，`corrupt_startup_recovers_backup_without_replacing_user_file`、`broken_reload_keeps_last_valid_config_and_original_bytes` | 保留用户改址与原件，Java 会重写默认同名远程来源。维护现有保护 |
| Gson、null、缺失、空字段 | `Config.loadConfig`、`SkinSiteProfile` | `Config::parse`、`Source::normalize` | 部分实现，`compat10_gson_scalars_default_null_and_strict_security_values` | 安全扩展保持严格，浮点精确整数受 Rust 范围限制 |
| 默认列表与注册 | `Config.initConfig`、`plugin/PluginLoader.DEFAULT_PLUGINS`、各 `getPriority` | `config/defaults.rs::sources`、`Resolver::source` | 已实现且自动化测试验证，`stable_source_order_includes_server_game_profile` | 11 个站点顺序一致，9 个加载协议；新增站点只能自行配置 |
| 动态 Loader JAR/ZIP | `plugin/PluginLoader.loadPlugins`、`ICustomSkinLoaderPlugin` | `Resolver::source` 固定分派 | 未实现 | 只能逐协议新增原生适配，JVM ServiceLoader 载入要求与纯 Rust 目标冲突 |
| ExtraList、重复规则、保护原件 | `Config.loadExtraList`、`LegacyLoader.compare`、`JsonAPILoader.compare`、`MojangAPILoader.compare` | `ConfigStore::import_directory`、`Config::import_extra`、`Source::same_endpoint` | 已实现且自动化测试验证，`txt_extra_list_is_json_and_import_is_deduplicated_without_overwrite` | 字典序稳定，已导入保留文件副本；Mojang 两个端点都匹配才去重，以保留自定义会话端点 |
| 本地目录与模板 | `Config.initLocalFolder`、`LegacyLoader.initFolder/expandURL`、`JsonAPILoader.init` | `ConfigStore::local_source_errors`、`safe_create_child`、`Resolver::legacy_texture/local` | 已实现且自动化测试验证，`compat10_custom_directories_follow_known_loaders_and_extralist`；本地读取实机验证 | 仅在数据根内创建可确定目录；Wynntils 仅建文件父目录，路径跨界或 UUID 动态目录不预创 |
| Legacy 探测及格式 | `LegacyLoader.getTextureUrl`、`HttpRequestUtil.makeHttpRequest` | `Resolver::legacy_profile/legacy_texture`、`RenderSelection::accept` | 已实现且实机验证，本地补皮肤；`legacy_check_png_skips_html_but_keeps_other_slots_and_fallback` | 图形路径始终完整解码 PNG，即便 checkPNG=false 也拒绝坏图 |
| Mojang 名称 → UUID | `MojangAPILoader.loadGameProfile/loadGameProfileCached/getMojangUuidByUsername` | `Resolver::mojang_id` | 已实现且自动化测试验证，`compat9_empty_mojang_lookup_allows_authoritative_fallback`；公网 Notch 探针 | Java 成功结果是进程缓存；Rust 600 秒单调时钟并分端点、UA、信任 |
| Mojang UUID → Profile | `MojangAPILoader.fillProfile/loadProfile`、`GameProfileLoader.getTextures` | `Resolver::source/json`、`provider::parse_game_profile` | 部分实现，`mojang_uuid_cache_survives_profile_key_changes_without_another_post`，公网 Notch | 发现畸形文档被当成空资料、200 坏文本在解析前落盘；补调用边界验证及显式 UUID 一致性 |
| CustomSkinAPI | `jsonapi/CustomSkinAPI.toUserProfile` | `provider::parse_custom` | 部分实现，`customskin_merge_order_and_model_preference_are_preserved`，LittleSkin 公网探针 | Java 按定义反序列化 Map 与字符串标量；Rust 将错误容器静默当作空，未接受数字纹理 ID，修复 |
| CustomSkinAPIPlus | `CustomSkinAPIPlus.<init>/getPayload` | `Resolver::new/source` | 已实现且自动化测试验证，`plus_post_contains_public_server_address_only_for_remote_context` | 持久 ClientID，局域网和敏感地址不发送；公网正样本待验 |
| UniSkinAPI | `UniSkinAPI.toUserProfile` | `provider::parse_uni` | 部分实现，`uniskin_requires_ordered_model_preference` | 维持模型偏好顺序，补 Java 允许的数值 ID 和错误容器识别 |
| ElyBy/TLauncher/Glitchless | `ElyByAPI.toJsonUrl/toUserProfile`、`ModelManager0.toUserProfile` | `provider::parse_textures`、`Textures::get` | 部分实现，回环双平台 Skin/Cape/Elytra | 非法 JSON 字段需要与无纹理分开；Rust 保留 ELYTRA 的扩展，HTTP 和跨域由策略控制 |
| MinecraftCapes | `MinecraftCapesAPI.toJsonUrl/toUserProfile` | `Resolver::source`、`provider::parse_capes` | 已实现且自动化测试验证，`minecraftcapes_and_wynntils_use_their_distinct_formats`；显式 CDN 授信公网正样本 | 默认未知 CDN 会被拒绝。用户按域名授权，维持 |
| Wynntils、内联 Base64 | `WynntilsAPI.toUserProfile/getPayload`、`TextureUtil.parseBase64Texture` | `provider::parse_wynntils`、`Resolver::bytes_for/source` | 部分实现，`compat8_local_wynntils_does_not_need_a_mojang_identity` | Java Gson 支持字符串布尔且 Commons Base64 支持无填充；Rust 补受限兼容。Java 自身未产生耳朵槽 |
| 资料合并、缺失与失败 | `CustomSkinLoader.loadProfile0`、`UserProfile.mix/isFull/isEmpty` | `Resolver::resolve_at_target`、`RenderSelection::accept`、`Profile::mix/full` | 已实现且实机验证，0.2.6.10 双端坏 Skin 回退及正常披风/翼请求 | 合并前确认为可渲染。已知全部无纹理才清空，失败保护旧槽；需统一 Provider 错误 JSON 的含义 |
| 来源调度与请求去重 | `THREAD_POOL/PROFILE_THREAD_POOL`、`loadProfile0`、`ThreadPoolFactory.create` | `providers.rs::Pool/Prefetch`、`work.rs::Flights::run`、`Textures::get/prepare` | 已实现且自动化测试验证，`compat10_parallel_provider_finishing_first_cannot_overtake_priority_or_start_next_window`、`compat10_sixteen_forks_share_one_http_transfer_and_decoded_pixels` | Java 先提交全部，Rust 只并行独立远端元数据，按同一顺序合并。系统 DNS 等阻塞不得同步强停 |
| GameProfile 输入、签名 | `GameProfileLoader.getTextures`、`FakeSkinManager.getUserProfile` | `mixins/server_profiles.rs`、`server_profiles.rs::Roster`、`validate_property`、`provider::verify_property` | 部分实现，固定公开样本 2 个有效 4 个拒绝、真实本地房名册 | Java 靠 Authlib Property 解包，Rust 验证显式签名及 UUID/URL；公网强制 secure profile 玩家名册现场待验 |
| 物品与方块头颅、forceUpdateSkull | `CustomSkinLoader.loadProfileFromCache`、`FakeSkinManager.loadSkinFromCache`、RenderPatch | `horizon/head.rs::HeadProfile::parse`、`block_head/item_head/resolve_item`、`runtime.rs::roster_head_skin/poll` | 已实现且实机验证，Windows 两个玩家的手持/放置头颅，`compat8_skull_continues_past_cape_without_changing_player_cache` | UUID-only 公共资料签名扩展；创造菜单所有子场景待验 |
| 资料缓存和离线副本 | `ProfileCache.isReady/updateCache/loadLocalProfile`、`MinecraftUtil.getCredential` | `Resolver::resolve_at_target/clean_profiles`、`cache_file::write_json` | 部分实现，`monotonic_expiry_survives_forward_and_backward_wall_steps`、`conditional_profile_revalidation_fallback_and_recovery` | 原版 credential 格式未导入。Rust 隔离身份、来源和信任，有明确缺失时退役旧快照；显式故障时回收有效快照 |
| HTTP、缓存和安全 | `utils/HttpRequestUtil.makeHttpRequest/loadFromCache/getExpire`、`HttpTextureUtil.toHttpTextureInfo` | `network.rs::Http::checked_call/fetch_checked_at`、`security.rs::Policy::validate` | 部分实现，`compat10_remote_body_failure_then_conditional_and_forced_cache_recovery`、重定向与 DNS 过滤回归 | 当前 Profile 普通请求先缓存后解析，需要像 PNG 一样先验证，保持 304/安全路径 |
| 皮肤转换、透明、模型识别 | `fake/FakeSkinBuffer.parseUserSkin/judgeType`、`FakeSkinManager.SkinBuffer.judgeType` | `texture::skin/slim`、`hd_atlas.rs::HdImage::from_processed` | 已实现且实机验证，Windows 64/128/256 Classic/Slim 左右手；Linux 256 两模型 | Java 一般没有 256 GPU 槽上限，Rust 更大纹理保留降级渲染路径。3D 几何单列扩展 |
| 披风转换及资源包翼回退 | `FakeCapeBuffer.parseUserSkin/loadElytra/attachElytra`、`FakeSkinManager` | `texture::cape/cape_has_elytra`、`mixins/elytra.rs` | 部分实现，Windows 独立披风与翼实机，`optifine_cape_is_padded_without_stretching_uv` | Java 将资源包翼合成到披风，Horizon 交给宿主绘制，资源包热重载翼材质待验 |
| 第一/第三人称 | `SkinManagerPatch` 和 `SkinTexturePatch` 后交由 Minecraft 渲染 | `mixins/apply_players.rs`、`hd_first_arm.rs` | 已实现且实机验证，双平台 0.2.6.10 截图 | 按 Horizon 原生渲染路径接入 |
| 旁观者菜单、Tab、聊天对象 | Java 共用宿主 SkinManager（独立聊天对象 Hook 不适用） | `spectator.rs`、`tab_faces.rs`、`inline_profiles.rs` | 已实现且实机验证，Windows 两目标旁观，双平台 Tab 及红绿内联头像 | 复杂组件和 GUI 缩放穷举待验 |
| 离场、跨维度、资源释放 | Java 宿主 TextureManager 与异步 ProfileCache | `server_profiles.rs::world_changed/remove`、`runtime.rs::retain_current_players`、`hd_atlas.rs::next_frame`、`live_geometry.rs` | 已实现且实机验证，Windows 下界往返和 3→1→0、Linux 单人清空归零 | 完整游戏资源包重载待专项核验；图像处理缓存有容量和代次边界 |
| 日志与错误恢复 | `log/Logger`、`LogManager`、`Config.createBrokenFile` | `lib.rs::GameLogger`、`diagnostics.rs`、`Runtime::announce` | 已实现且自动化测试验证，`property_fingerprints_track_exact_wire_bytes`、配置备份；实机日志有版本和代次 | 采用 Horizon 统一日志，独立 JSONL 为显式诊断；不输出签名值或账号材料 |
| JVM bootstrap 与平台字节码重写 | `Bootstrap/Core/.../transformer` 及 Fabric/Forge/NeoForge 入口 | `horizon-mod.toml` native mixin | 不适用 | Horizon 提供 Rust 原生宿主，Java 字节码加载器不进入运行依赖 |

## 额外平台与格式

3D 外层几何和 PNG 帧表属于 Horizon 扩展，64/128/256 行为已回归，512/1024 保留高清像素并走宿主外层网格。APNG/GIF、其他站点私有动画、NCLR Native/WASM、macOS Native 与 Linux 硬件 GPU 尚缺相应实现或实机证据。它们单列为平台与格式扩展。

本轮仍缺 Java 完整配置和插件语义、逐槽磁盘迁移、特定 Provider 公网正样本及公网远端 Secure Profile 名册。详见兼容性与未完成事项报告。
