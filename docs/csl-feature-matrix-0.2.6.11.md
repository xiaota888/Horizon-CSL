# Horizon CSL 0.2.6.11 功能矩阵

Java CSL v15.1 基准提交 `5830503dfce07eb272a58754f3d748ba77415107`。逐文件源码依据和 0.2.6.10 证据见随附核心审计。以下列出本轮改变状态的功能。

| 核心能力 | 0.2.6.11 状态 | 证据与剩余边界 |
|---|---|---|
| Profile 响应分类及恢复 | 已实现且实机验证 | 坏元数据、有效后续来源与 HTTP 缓存回归。局部服务错误时 Rust 保护旧纹理 |
| CustomSkinAPI / UniSkinAPI 标量与容器 | 已实现且自动化测试验证 | Gson 纹理 ID 标量与模型顺序通过；畸形容器不会清理资料；UniSkinAPI 公网正样本待验 |
| Mojang 会话 Profile UUID | 已实现且自动化测试验证 | 外层 id 和载荷 profileId 与查询 UUID 比对；缺少 id 的合规自定义响应保持兼容。公网 Notch 下载及解码通过 |
| Wynntils 布尔值和 Base64 | 已实现且自动化测试验证 | 字符串布尔、无 padding 和受限空白；ServerTexture URL 规则仍拒绝此类内联地址。公益站点正样本待验 |
| GameProfile 签名 | 已实现且实机验证（单账号本机安全服） | 原版 26.3 使用真实 Mojang 会话，签名 Property 确认、Skin/Cape 解码、Tab 标记已签名；公网托管服务器远端玩家 roster 待验 |
| HTTP 200/304、缺失与缓存迁移 | 已实现且自动化测试验证 | 解析成功才落盘，304 只续用有效正文；204/404 退役旧资料。0.2.6.10 纹理键仍按相同信任范围查找，新 Profile HTTP 键因历史来源缺重定向作用域而独立 |
| 皮肤、披风、独立鞘翅、头颅、Tab、聊天、旁观 | 已实现且实机验证 | Windows 左右手 12 种组合、双平台 256、双平台三人同屏和头像、Windows 头颅、独立鞘翅及下界往返；Linux 独立翼专项画面待验 |
| Java Loader 二进制与 Java 磁盘 ProfileCache | 未实现 | 仍需选择明确的原生 Loader 协议或安全离线迁移方式，见兼容性差异报告 |
| Java 兜底翼资源包合成 | 部分实现 | Horizon 走宿主的翼渲染，资源包完整热重载与披风合成的像素级差异尚无逐项证据 |

## 单独追踪的 Horizon 扩展

| 扩展 | 本轮状态 |
|---|---|
| 3D 外层和 64/128/256 高清纹理 | Windows 硬件 Vulkan、Linux 软件 Vulkan 图形回归。Java v15.1 没有此 3D 几何实现 |
| PNG 帧表与 .mcmeta 动画 | 已实现且自动化测试验证。超出 Java v15.1 统一来源行为 |
| APNG、GIF 和站点私有动画 | 未实现。没有纳入 Java v15.1 核心验收 |
| NCLR Native/WASM | 独立暂存，未构建或加载；不影响 Horizon 项目路径 |
| macOS 和 Linux 硬件 GPU | 未验证；Linux llvmpipe 结果只适用于软件 Vulkan |
