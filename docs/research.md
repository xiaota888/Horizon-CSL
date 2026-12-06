# 官方源码调研记录

检索日期：2026-12-04（Asia/Shanghai）。当前稳定基准 CSL v15.1；未将开发分支特性当作稳定版。

## 已获取的官方材料

- https://playhorizon.dev/docs/make-a-mod：`.hmod` ZIP、Native 源码包、cargo horizon-mod、实例原生构建。
- https://playhorizon.dev/docs/mod-code：`#[mod_api::horizon_mod] impl Hooks`，API crate 在 `.horizon/sdk/api/crates/horizon-mod-api`。
- https://playhorizon.dev/releases：官方镜像清单，包括源码、SDK 和预编译客户端。
- https://dl.playhorizon.dev/nightly/sdk.json：构建 f1bb66f353cf67f2aa4665293fc75c8d91186fc7；Minecraft 26.3；Rust 1.99.1；日期 2026-11-22；API 0.2；package format 6。
- 官方源码包 `horizon-source.tar.gz` SHA-256：`6df3e9ee34c4e651568be7d2cb2df193122b19b4083fcda391fe5ab7d5f0b719`。
- API 源码包 `api-source.tar.xz` SHA-256：`0ef2ca5c2b8af8faa41852fc897894d94818a279076749650386a839e1573f06`。
- mixins e59da9094f0c2fdda6c627fe9eff22dec6a906f0；官方补丁 `52eaeef7cac10d894066635dc46b12f76d877416317f06eaf385f176de5e1c35`。

Git、GitHub REST、raw/codeload 对指定主仓库/模板的若干请求返回 404，而组织 API 仍列出仓库；只记录访问结果，不据此宣称仓库不存在。官网部分 API 文档也提示 GitHub 内容暂无法加载。使用官网直接列出的官方镜像恢复源码和 SDK；SDK 获取由官方 cargo 工具校验签名及哈希。

## 真实接入点

- `crates/horizon-client/src/game/network/remote/mod.rs`：`Game::update_remote_skins` 包装入口；Remote 的 UUID、名称、皮肤缓存与玩家实体映射。
- `.../remote/skins.rs`：`update_remote_skins_body`、`store_skin_body`、`again_skin_body`，Tab 与内联 Profile 映射。
- `crates/horizon-client-render/src/skins.rs`：Textures、Resolver、Downloader、SkinSlots、旧版 UV；皮肤图集槽位固定 64×64；披风位于上半部 64×32。
- `.../game/interface/perspective.rs`：`player_elytra_geometry` / `wings_geometry`，当前原生实现以 cape 传入 WingsLayer。
- `.../game/interface/item_draw.rs`：SpecialHost 的 `player_skin`；`.../blocks/block_entity_anims.rs`：`skull_skin_at`。
- `docs/modding/src/concepts/native-route/`：Mixin、Bridge、Support Module、函数替换 cell。没有添加或修改 Game 字段。

公开 Mod API 中的 GameProfile/Profiles 服务主要用于服务器资料及 Mojang 查询，不能等同于客户端任意皮肤纹理注册 API。玩家替换通过官方 Native Route 针对真实函数实现。

首次针对 body 的 RETURN 注入因局部 const 被 mixins 工具拒绝；已改成外层包装函数。RETURN 必须有 `$value` 绑定，unit 返回值也不例外。日志保留这些真实错误。

## CSL 稳定版证据

阅读了 Common 下 Config、SkinSiteProfile、PluginLoader、所有内置 loader/jsonapi、CustomSkinLoader、UserProfile、ProfileCache、ModelManager0、FakeSkinBuffer、FakeCapeBuffer、HttpRequestUtil、TimeUtil、两种 ThreadPoolFactory 和 UserAgentUtil；也阅读根构建文件、README、LICENSE。

默认来源由 IDefaultProfile.getPriority 升序排序，并非 README 的展示列表：

| 优先级 | 名称 | API | 主要地址 |
|---:|---|---|---|
| 50 | GameProfile | GameProfile | 服务器纹理属性，无 Root |
| 100 | Mojang | MojangAPI | https://api.mojang.com/；https://sessionserver.mojang.com/ |
| 200 | LittleSkin | CustomSkinAPI | https://littleskin.cn/csl/ |
| 300 | BlessingSkin | CustomSkinAPI | https://skin.prinzeugen.net/ |
| 400 | ElyBy | ElyByAPI | http://skinsystem.ely.by/textures/ |
| 550 | TLauncher | ElyByAPI | https://auth.tlauncher.org/skin/profile/texture/login/ |
| 700 | GlitchlessGames | ElyByAPI | https://games.glitchless.ru/api/minecraft/users/profiles/textures/?nickname= |
| 710 | LocalSkin | Legacy | LocalSkin/skins、capes、elytras/{USERNAME}.png |
| 800 | MinecraftCapes | MinecraftCapesAPI | https://api.minecraftcapes.net/profile/ |
| 810 | OptiFine | Legacy | https://optifine.net/capes/{USERNAME}.png |
| 840 | CloakPlus | Legacy | http://161.35.130.99/capes/{USERNAME}.png |

GameProfile 在 v15.1 确实是默认首项。Wynntils 的默认 profile 被注释，没有加入默认列表。CustomSkinAPIPlus 和 UniSkinAPI 无默认来源。没有添加 cloudskin.top；普通用户自定义 CustomSkinAPI 不受该默认列表限制。

合并逻辑：按 loadlist 顺序只填空缺字段；forceLoadAllTextures=false 时第一个非空 Profile 停止；否则 skin+cape 齐全即停止，不强制等待 elytra。CSL Java 21 分支使用 virtual-thread executor，不能把旧 ThreadPoolFactory 的实现当作唯一现状。

buildNumber 来源于上游 Gradle 的 GITHUB_RUN_NUMBER，缺省为 0；移植版新配置使用 0 表示自定义构建，不冒充 Java 官方发行任务的运行编号。复制进来的 Java version/buildNumber 保留，不按移植版编号覆盖。

早期调研记录的 register_runtime_sprites 路径已在后续版本实现。0.2.6.3 的 hd_atlas 为玩家纹理提供 12 个 256×256 槽。256×256 外层几何仍使用 128×128 alpha 掩模。容量、动画峰值和最终画面分项记录在本版功能矩阵与性能报告中。
