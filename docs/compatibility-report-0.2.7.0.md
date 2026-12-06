# Horizon CSL 0.2.7.0 核心兼容性差异

基线为 0.2.6.11 的冻结源码 ZIP。上游 Java v15.1 固定在 `5830503dfce07eb272a58754f3d748ba77415107`。核对了资源图像、原版缓存、PluginLoader 和此前默认 Provider 顺序。沿用现有 Rust 原生实现与 11 项原版来源。 `cloudskin.top` 仅可由用户自行配置。

| 优先级 | 实施结果 | 仍有差异 |
|---|---|---|
| 资源包与翼 | 继承现代装备翼并支持旧版包翼，支持不同整数轴比例和 alpha。独立与披风内置翼按先后回退 | Java 合成到 Cape。Rust 在渲染时使用独立 sprite。坏包即时回落；Java 可能沿用前一代旧翼。缺逐像素 Java 对照 |
| 高清 | Native 512/1024 槽以完整原图上传。64/128/256 路径继续保留 | 绑定宿主图集，容量有限。大于 1024、软硬件显存压力、细粒度几何未达原图上限 |
| Cache | Java 快照在明确映射、逐槽信任复核与在线失败时恢复。HTTP 204/404 兼顾已有同信任旧键。测试保持无权威资料清理语义 | Java 按用户名凭据尝试恢复。Rust 要求显式 UUID/来源，避免资料污染。当前只读、整份资料失败时使用 |
| Provider | 直接下载和解码了 Mojang、LittleSkin、OptiFine。有显式测试 CDN 信任的 MinecraftCapes 正样本 | 未取得全部来源的公网有效样本。原版明文 URL、未知 CDN 及内网地址依现有策略处理 |
| 服务器资料 | 保留 ADD_PLAYER Property 值和签名的线格式指纹。本机正版 Secure Profile 现场检查与样本重放分别验证 | 缺公网托管服远端玩家的现场名册 |
| 第三方加载器 | 已阅读 `plugin/PluginLoader.loadPlugins` 和服务注册接口。支持的协议仍由 Rust 内置 | Java 插件字节码与 Rust ABI 不兼容。原生 Provider 插件接口尚未发布 |

本版本没有达到 Java CSL v15.1 核心完全兼容。完整矩阵保留历史覆盖，并标明本轮新增证据。