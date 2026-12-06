# Java CSL v15.1 移植矩阵 · 0.2.6.6

已在本地 Java 官方仓库核验提交 5830503dfce07eb272a58754f3d748ba77415107。对照 CustomSkinLoader.java、profile/ProfileCache.java、plugin/PluginLoader.java、loader/jsonapi/MinecraftCapesAPI.java 及 fake/texture 图像实现；各来源映射详见前版矩阵。

| 类别 | 功能 | 本轮证据与差距 |
|---|---|---|
| Java 原生 | loadlist、ExtraList、配置迁移、来源次序、三纹理槽 | 保留发布默认 JSON 及用户列表。配置、后续来源补齐与映射通过自动化 |
| Java 原生 | GameProfile、Mojang、CustomSkinAPI、Plus、UniSkin、ElyBy、Legacy 及内置站点 | 保留实现与安全策略；本地协议回归、公开签名样本与真实 OptiFine 请求分别验证。未逐站公网验收 |
| Java 原生与安全适配 | Profile 过期、可选磁盘缓存、失败后恢复 | Java 通过名称管理缓存并使用 Unix 时间戳。Rust 键包含 UUID、服务器属性及信任上下文，磁盘格式有差异。本版进程内玩家 Profile 使用单调期限，零 TTL 仍保存有效磁盘副本 |
| Java 原生 | PluginLoader 扩展 JAR | Rust 有内置协议处理；外部 Java Loader JAR 运行能力尚缺 |
| Horizon 渲染适配 | Skin、Cape、Elytra、头颅、Tab、第一人称、旁观者与跨维度 | 本轮 Windows 验收双手、持物、独立集成世界披风。独立鞘翅、放置/手持头颅、多人的真实截图来自 0.2.6.5；本轮执行自动化回归 |
| Horizon 扩展 | 256 原生纹素几何、HD Atlas、三维外层、模型资源回收 | Windows 24 组第一人称实机，CPU 多模型压力测试、单纹素及释放断言；Linux 已链接，图形待验 |
| Horizon 扩展 | PNG 帧表及 .png.mcmeta 披风 | 现有时序、插值、预算、异常与释放测试继续通过。未新增逐帧 GPU 验收 |
| 可选扩展 | APNG、GIF、MinecraftCapes 私有动画字段 | 审计未见 v15.1 消费相应时间轴。MinecraftCapesAPI 读取 cape_url；现版没有 APNG/GIF 播放或专有动画字段支持 |

默认来源依次为 GameProfile、Mojang、LittleSkin、BlessingSkin、ElyBy、TLauncher、GlitchlessGames、LocalSkin、MinecraftCapes、OptiFine、CloakPlus。公网在线服的多人 signed roster、全站点可用性和跨平台视觉一致性仍待验。
