# Java CSL v15.1 移植功能矩阵

状态按现有证据标明。已研究表示对照过官方代码。已实现、自动化通过、实机通过和完整验收为不同阶段。Windows `f1bb66f` 支持情况如下，平台适配见 [启动器报告](launcher-compatibility-0.2.6.1.md)。

| v15.1 功能或 Horizon 扩展 | 实现文件 | 状态 | 自动化与实机证据 | 待完成 |
| --- | --- | --- | --- | --- |
| CSL JSON、默认顺序、未知字段 | `src/config/mod.rs`、`defaults.rs` | 已实现，自动化通过 | 配置解析、默认列表与热重载 | 继续覆盖每次上游字段变化 |
| ExtraList JSON/TXT、去重与持久化 | `src/config/mod.rs` | 已实现，自动化通过 | 导入及错误配置测试 | Java 插件 JAR 加载无原生对应实现 |
| GameProfile、签名和 UUID | `src/provider.rs`、`src/profile/resolver.rs`、`src/horizon/server_profiles.rs` | 已实现，自动化通过 | 两组公开有效签名在 f1bb66f 协议探针中独立验证 | 公网服务器单账号 roster 暂缺合适公开服，双账号可选 |
| Mojang、CustomSkinAPI/Plus、UniSkin、ElyBy、MinecraftCapes、Wynntils、Legacy | `src/provider.rs`、`src/profile/resolver.rs` | 已实现，自动化通过 | 解析、来源顺序、mock、本地与公网分层 | 每站游戏显示逐项见 Provider 报告 |
| 本地皮肤、披风、鞘翅 | `src/profile/resolver.rs`、`src/texture/mod.rs` | 实机通过 | 多人本地高清皮肤与历史独立鞘翅画面 | 继续验证平台差异 |
| 缓存、离线回退、强制刷新、自动清理 | `src/network.rs`、`src/cache_file.rs`、`src/horizon/runtime.rs` | 已实现，自动化通过 | 200/304、离线回退、缓存代次及热重载 | Java 缓存磁盘格式与本移植实现不同 |
| 旧版 UV、Classic/Slim、透明、高清 | `src/texture/mod.rs`、`src/mixins/store_hd_skin.rs` | 实机通过 | 64/128/256 纹理、模型、透明外层 | 更大 GPU 槽、第三方着色包矩阵 |
| 3D 外层扩展 | `src/horizon/skin_geometry.rs`、`src/mixins/hd_geometry.rs` | 实机通过 | 128 网格和不同玩家模型 | 256 GPU 显示以 128 几何网格绘制 |
| Tab、物品与放置头颅、内联头像 | `src/mixins/tab_faces.rs`、`item_head.rs`、`block_head.rs`、`inline_profiles.rs` | 实机通过 | Tab 和内联头像，头颅有 0.2.6 实机证据 | 原生专用服务端旧 Profile 出站问题见 0.2.4 |
| 旁观者 | `src/horizon/spectator.rs`、`src/mixins/apply_players.rs` | 实机通过 | 当前版本的三维度切换与目标离开截图 | 场景细项见测试报告 |
| `.png.mcmeta` 动画披风扩展 | `src/texture/cape_animation.rs`、`src/mixins/animate_capes.rs` | 实机通过 | 多人换帧视频、超限和异常回退 | APNG、GIF、站点专用动画字段未实现 |
| Java 自定义 Loader JAR | 无 | 不支持 | 已研究 Java Loader 扩展点 | Horizon 需要对应 Rust Provider |

[Provider 核验表](provider-verification-0.2.6.1.md) · [本轮测试证据](test-report-0.2.6.1.md)
