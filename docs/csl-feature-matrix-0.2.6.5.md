# 与 Java CSL v15.1 的功能对照 · 0.2.6.5

Java 基准提交 `5830503dfce07eb272a58754f3d748ba77415107`，沿用 [0.2.6.4 源码对照](csl-feature-matrix-0.2.6.4.md)。本版集中更新几何及实际渲染验收。

| 功能 | 本版实现和证据 | 仍有限制 |
|---|---|---|
| 配置、来源、ExtraList | 保留用户顺序、配置热更新、默认来源以及现有扩展导入。自动化回归通过 | 各站实时运营状态没有逐站验证 |
| GameProfile、Mojang、ProfileCache | UUID、签名、URL、信任上下文、失败回退和明确空状态沿用 0.2.6.4；公开签名样本通过，Tab 更新与隔离有实机证据 | 未验证公网 online-mode 服务器全链路；Java 与 Rust 磁盘缓存格式存在差异 |
| CustomSkinAPI、Plus、UniSkin、ElyBy、Legacy 和站点映射 | 保留解析、Plus POST、模型偏好、三纹理槽、Legacy checkPNG 和后续来源补齐。默认 OptiFine 公开站点取得披风 | 此次公网证据限 OptiFine 的指定样本；其他来源主要为单元和本地 HTTP 夹具 |
| Skin 和外层 | Classic/Slim、64/128 原路径保留。256 直接使用原始 alpha。第一人称高清袖子接入真实模型。Slim 前后视角有最终实机截图 | 本版 Classic 全面和 Slim 全面均有几何检查；Classic 实机基线来自 0.2.6.4，未采 GPU 耗时 |
| Cape / Elytra | 高清图集分别选择披风与独立鞘翅。本机游戏切换胸甲验证不同纹理。PNG 帧表、.png.mcmeta、动画预算与释放走原逻辑 | 当前候选未采动画透明度逐帧对照 |
| Player Head / Tab | 物品组件和方块实体传入 Profile，forceUpdateSkull 和多人头像生命周期继续工作。手持、放置、重入和更新有新截图 | 未逐一验收创造栏或每种原版 UI |
| APNG、GIF、Provider 专用动画 | 本版维持 PNG 图片解码及现有帧表动画。上游已审计的 v15.1 路径未见 APNG/GIF 逐帧调度和通用站点动画字段契约 | APNG 时间轴、GIF 播放、第三方站点自定义动画元数据仍未实现 |
| 外部 Loader | Rust Core 实现内置 Provider 协议 | 第三方 Java Loader JAR 无原生执行支持 |

默认顺序为 GameProfile、Mojang、LittleSkin、BlessingSkin、ElyBy、TLauncher、GlitchlessGames、LocalSkin、MinecraftCapes、OptiFine、CloakPlus。实机场景使用独立实例内的测试配置；发布默认配置见 [官方顺序对应的 JSON](CustomSkinLoader.default.json)。
