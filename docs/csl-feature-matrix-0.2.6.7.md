# Java CSL v15.1 功能对照 · 0.2.6.7

官方基线 5830503dfce07eb272a58754f3d748ba77415107。核对 Config.java 的来源列表更新、ProfileCache.java 的名称和时钟键、各内置 Loader、PluginLoader.java 与 MinecraftCapesAPI.java 的 cape_url 映射。本版保留此前实现的来源次序和用户配置。

| 能力 | 实现与差异 | 本轮自动化 | 公网和游戏证据 |
|---|---|---|---|
| 默认/自定义来源与配置 | GameProfile、Mojang、LittleSkin、BlessingSkin、ElyBy、TLauncher、GlitchlessGames、LocalSkin、MinecraftCapes、OptiFine、CloakPlus；保留 loadlist、ExtraList 和迁移 | 默认值、来源顺序、协议解析、后续来源补齐、热载 | OptiFine 公网命中；其他来源未逐站公网复验 |
| GameProfile | UUID、完整 property、RSA/SHA-1 与 URL 策略，验证失败可继续查找 | 正负签名样本、协议加入/替换/移除/重入 | 两份正式签名资料重放。公网 online-mode 服务器多人 signed roster 待验 |
| ProfileCache / HTTP | 内存单调 TTL、按身份和来源隔离的磁盘副本；磁盘格式与 Java 不同 | 时钟、并发、损坏、200/304/503、取消、超时与恢复 | 故障在本机注入 |
| Skin、Cape、Elytra | 三个纹理槽，独立鞘翅，异常逐槽回退 | 解析与渲染回归 | Windows 验证独立鞘翅、披风、左右手；Linux 验证皮肤与披风 |
| Player Head | 物品/放置头颅，Profile 更新和 forceUpdateSkull | 解析、缓存重试与更新 | Windows 同一位置与物品槽变更两种头颅；Linux 未逐项复验 |
| Tab / 多人 / 旁观 | 宿主头像表、可见状态变更、按玩家隔离 | Profile 与状态生命周期 | Windows/Linux 三人 Tab；Windows 两次切换旁观目标并跨维度 |
| 纹理 | 支持处理过的 PNG，HD Atlas 路径覆盖 64/128/256；更高分辨率精确 3D 网格待实现 | 尺寸、透明度、错误数据 | Windows 三档，Linux 256 Classic/Slim |
| Java 插件 JAR | 动态 Java Loader 依赖 JVM，Horizon Native 不支持加载这些 JAR | 无 | 未实现对应第三方运行能力 |
| Horizon 扩展 | 精确 256 外层、弱引用网格复用；PNG 帧表 / .png.mcmeta 披风 | 活动内存与回收、动画时序和预算 | 3D 已实测，动画 GPU 本轮未重新逐帧验收 |
| 可选动画格式 | APNG、GIF、MinecraftCapes 专有动画字段尚无播放实现。v15.1 的 MinecraftCapesAPI 取 cape_url | 无 | 待验 |

公网签名服务器、全站点及跨平台硬件一致性仍有覆盖缺口。
