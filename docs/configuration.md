# Horizon CSL 0.2.9 Preview 配置参考

0.2.9 Preview 沿用 v15.1 默认来源和已验收的信任配置。 [兼容说明](compatibility.md) · [完整默认 JSON](CustomSkinLoader.default.json)

## 配置文件与默认值

实例目录下 `CustomSkinLoader/CustomSkinLoader.json` 使用 UTF-8 JSON。缺少的主字段采用 CSL 15.1 默认值；未知字段和每个来源的扩展参数序列化后保留并记录警告。原始列表的顺序、禁用来源、空列表都保留。不会按版本号重置用户配置。

| 字段 | 默认值 | 当前行为与生效方式 |
|---|---|---|
| version / buildNumber | 15.1 / 0 | 兼容元数据，读写保留原值 |
| loadlist | 官方 11 项 | 按数组顺序查询；只填前面来源缺失的字段；合法 reload 生效 |
| enableTransparentSkin | true | CSL 透明区域处理，reload 后重新准备图片 |
| forceLoadAllTextures | true | false 时首个非空 Profile 停止；true 时 skin+cape 完整即停止 |
| enableCape | true | 是否保留 cape；elytra 独立处理 |
| threadPoolSize | 8 | 下限 2，上限 64；修改后重启 |
| enableLogStdOut | false | 将 Info、Warn、Error 附加输出到 stdout。原有 stderr 输出继续可用，支持热加载 |
| cacheExpiry | 30 | Profile 秒数，0–604800；运行层最低 1 秒调度刷新 |
| forceUpdateSkull | false | 关闭时复用本会话的可用结果，开启时按到期和失败冷却重新排队。两种模式都保留验证、请求合并和失败回退 |
| enableLocalProfileCache | false | 启用可信本地资料回退，支持有来源验证的 Java ProfileCache 导入，保留 Java 原件 |
| horizonWriteJavaLocalProfileCache | false | 与 enableLocalProfileCache 同时启用时，将渲染流程已验证的本地 Legacy 槽首次写入 Java ProfileCache。forceDisableCache 优先。已有记录继续由原写入方管理。 |
| enableCacheAutoClean | false | 启动时清理 Horizon CSL 自有 HTTP 缓存，条件是 `enableLocalProfileCache=false`。磁盘安全上限独立生效 |
| forceDisableCache | false | 跳过 HTTP、Profile、UUID 查询缓存；图片内容去重仍保留 |

配置每秒检查文件修改时间。先完整解析与验证，再发布不可变配置代次；失败保留最后有效快照，并备份损坏原文。冷启动损坏时尝试已有 backup 文件，保留原件，写出 `CustomSkinLoader.recovery.json` 供人工恢复。不会静默覆盖损坏原件。

## 来源配置

来源对象保留 `name`、`type` 及其他参数。使用 `enabled: false` 可禁用。数组顺序为运行优先级，自定义数字 `priority` 字段保留但不会重新排序。默认列表生成时按上游 `getPriority` 排序。 [默认来源与地址](CustomSkinLoader.default.json)

支持的 type：GameProfile、MojangAPI、CustomSkinAPI、CustomSkinAPIPlus、UniSkinAPI、ElyByAPI、Legacy、MinecraftCapesAPI、WynntilsAPI。非法类型保留并记录来源错误，然后继续下一个来源。

例如手动添加普通用户来源，可在 loadlist 中放入：

```json
{"name":"我的皮肤站","type":"CustomSkinAPI","root":"https://example.org/csl/"}
```

example.org 是占位示例，应替换为站点实际公布的 CSL API Root。cloudskin.top 可以按同样方式手动添加，不预设其 API 路径，也不进入内置默认列表。

可选 `horizonSecurity.trustedHosts` 自 0.2.1 起提供，默认空列表。它保留 Java 字段和自定义来源。普通 `loadlist` 主机不会自动获得服务器 `textures` 权限。 [精确字段、HTTP 来源影响和私网示例](security-0.2.1.md)

## 本地纹理与 ExtraList

LocalSkin 默认路径为 `LocalSkin/skins/{USERNAME}.png`、`LocalSkin/capes/{USERNAME}.png`、`LocalSkin/elytras/{USERNAME}.png`。Legacy 也支持 `{UUID}` 和 `{STANDARD_UUID}`，按上游从 Mojang 名称查询得到；不擅自替换服务器提供的玩家身份 UUID。本地路径必须位于 CustomSkinLoader 目录内。

ExtraList 中 `.json` / `.txt` 内容都为单个来源 JSON 对象。按文件名顺序前置到当前列表，按 API 与端点去重；只有配置成功保存后才改名为 `.imported`。失败时保留原文件和 `.broken-*` 备份，不覆盖已有来源。

## 皮肤站接入与缓存

配置 `CustomSkinAPI` 时，站点应提供实际 API 根地址和玩家 JSON 响应。需要声明式转换时，在 `ProviderPlugins/` 放置 schema 1 描述符，再以 `provider:<id>` 将服务加入 `loadlist`。请分别核对资料字段、可下载的 PNG、名称或 UUID 映射，以及重定向和各槽的来源策略。Plus 使用 POST，并按现行限制处理 `serverAddress`。 [schema 1 示例](provider-plugins-0.2.7.2.md) · [当前兼容说明](compatibility.md) · [0.3.0 可信 Java Provider](java-worker.md)

关闭实例后，可备份和清理 `caches/horizon-csl/` 中由 Horizon CSL 写入的 HTTP 缓存。自有磁盘 Profile 文件使用 `ProfileCache/horizon-*.json`，同目录的 Java 文件应保留。清理后能否回源取决于当前 Provider 可用性和信任策略。

[反馈与联系](../README.md#反馈与联系)

## 游戏内外观设置


在游戏中打开 **选项 → 模组 → Horizon CSL → Config**。可为 **披风** 和 **皮肤透明度** 选择 **使用 JSON 配置 / 开启 / 关闭**。游戏记住所选覆盖值，运行中的客户端会应用变更，原始 JSON 仍保留。来源顺序、缓存与权限仍按配置文件管理。

选项由 Horizon 的 Mod 设置存储保存。配置中的 enableCape 与 enableTransparentSkin 在选择“使用 JSON 配置”时生效。
