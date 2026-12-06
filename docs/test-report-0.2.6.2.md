# Horizon CSL 0.2.6.2 测试报告

测试日期 2026-12-04。目标 Minecraft Java 26.3、Horizon `f1bb66f353cf67f2aa4665293fc75c8d91186fc7`、Mod API 0.2、Rust 1.99.1。Windows 使用官方 GNU Native 工具链、预编译游戏构建路线，构建标识 `native-f1bb66f-fca483b42ae2`。

## 1. 基线与构建

0.2.6.1 源码 ZIP 为 212,968 字节，SHA-256 `604e763c6a866f03681f0446b43e7737230dbc8a9b6448f4afac98da71fdc3e1`。0.2.6.1 HMOD SHA-256 为 `4c5f675b4871b6b734ddca36deeb0e012ccae0e72c7c37c58222236442c1bbe0`。修改前核对基线的 94 个文件。最终打包对 0.2.0–0.2.6.1 的 711 个交付文件重新计算 SHA-256。

| 项目 | 结果 |
| --- | --- |
| `cargo test --lib --locked --offline` | Linux/WSL，77 通过、0 失败、0 跳过，保留 72 项旧测试 |
| `python -m unittest discover -s build-targets -v` | Windows，14 通过、0 失败，检查 SDK、ABI、环境、产物隔离和回滚 |
| `cargo horizon-mod check` | 官方 SDK，host 与 wasm 检查均通过 |
| `cargo horizon-mod build` | 官方 CLI 生成 HMOD，条目逐一与权威源码和 Windows Native 规范化快照比较 |
| Windows 官方 `native-build` | 成功，客户端实机通过启动和服务器连接 |
| Linux 官方资源准备 | 固定 Mojang 26.3 资源验证成功，链接和加载状态另见平台表 |
| Linux 官方 `native-build` | 成功，`native-f1bb66f-c2a261a807ff`。ELF 架构、两库 SHA-256 和 HMOD 摘要验证通过 |

Windows 构建从目标专属 staging 执行，隔离的 `HORIZON_LAUNCHER_HOME` 指向 `work/v0262/targets/horizon/launcher`，`HORIZON_HOME` 指向 `work/v0262/game`。

```powershell
& 'F:\Codex\Horizon-CSL\work\launcher\horizon-launcher.exe' native-build . --instance CSL0262 --version nightly-2026-11-22-f1bb66f --trust-native-code
```

Native manifest 中的 CSL 源码摘要是 `709545d801e48cf11a2572255da55699fa327c70e18e680d41b00e25919c7fc8`。CSL DLL SHA-256 为 `e39e97506254fc102122283e1c25d7cf123f85ebb65a3dc3cc10becd2b65c2da`。初次 Windows 编译的 JSON 宏数组索引错误已修复并重跑。最终日志为 `native-windows-final.log`。

## 2. 正式账号与签名 roster

本机原版 26.3 服务仅监听 `127.0.0.1:27143`，`online-mode=true`、`enforce-secure-profile=true`。一个正式账号通过服务端认证并加入，断开后再次完成认证。两次 `PlayerInfoUpdate` 的 actions 均为 255，含 ADD_PLAYER 位。完整 textures 属性到达 Windows 客户端，观察值为 672 字节。诊断记录身份、原属性与原签名的 SHA-256，并按 epoch 1 / revision 2、epoch 3 / revision 5 与 Resolver 匹配。两次均通过 RSA/SHA-1、身份及可信纹理 URL 检查，皮肤与披风 PNG 解码成功，Tab 绑定签名皮肤。第一人称手、第三人称皮肤与披风有截图。初次加入与重连的客户端解码错误均为 0。

随交付保存 `secure-roster-evidence.json`、服务端认证日志及截图。该条目去除同一状态重复诊断，证据内仅含属性和签名摘要。正式账号换肤与公开服务器场次待验。

## 3. 独立多人协议试验

使用两份真实公开 Mojang 签名样本 Notch、jeb_。两份不同 UUID、两份有效签名、四种无效输入拒绝，两张不同皮肤像素，其中一份有披风。通过目标 f1bb66f 的真实 PlayerInfoUpdate/Remove 编解码器验证加入、替换、移除、重入、维度、Login 与旧查询取消，检验 ProfileCache 隔离。Tab / 玩家实体和 GPU 槽位的多人渲染由后续本机离线测试提供独立证据。两个公开样本为协议测试输入。

## 4. 旁观者与多人

本机原版隔离服切换为离线测试模式，同一个 Windows Horizon 客户端和五个协议测试玩家同时在线，共六个连接，客户端解码错误 0。五位目标使用不同皮肤与动画披风。目标 A 保持同一 UUID 和 epoch 5，改写皮肤与披风源文件后，披风键变化，`skins_revision` 从 6 到 7，Tab 皮肤位置也变化。截图显示 A 的皮肤和披风更新。切换到不同 UUID 的 B 后，观测到 B 的披风键。B 和客户端进入下界时发生代次切换，旧目标被清除。返回主世界、A 离开及重入、重新选中 A 和退出旁观已执行。游戏截图、协议状态和 `spectator-events.json` 可交叉核对。

自动测试覆盖旧会话和旧 revision 的异步结果丢弃。画面确认目标纹理与 Tab 更新，本轮证据没有逐对象分离 3D 几何缓存和 GPU 引用。0.2.6.1 三维度历史记录另存，本轮实机重测主世界和下界。

## 5. 动画与网络故障

实机五目标动画视频、同屏截图、图集窗口日志和故障响应见 `verification/`。试验包含延迟、低带宽、仅半个响应、元数据 404、PNG 503、损坏 PNG、超出动画像素预算，以及单个披风 HTTP 端点停止和恢复。游戏保持本地连接。单端点停止前后的状态和画面已保存。整机断网留待可独立控制网络的主机。

采样口径、实际计数与截图像素对照见动画专项说明。 [动画性能](animation-performance-0.2.6.2.md)

## 6. Provider

保留默认来源和顺序，未放宽 HTTP、IP、DNS、重定向或签名规则。LittleSkin 以纯来源配置实际显示两位内联头像。OptiFine 的公开 Notch 资产经相同 Legacy 机制显示披风，试验使用隔离配置里的固定地址。其余逐站记录 HTTP/TLS、字段、PNG 或服务状态。 [逐站实测](provider-verification-0.2.6.2.md)

## 7. NCLR 与跨平台

NCLR WASM SDK 核验通过，但此机的 MSVC Host 缺 `link.exe`，构建合同流程停在链接前检查。NCLR iOS 客户端的公开加载点是 WASM，当前 SDK 和目标客户端未确认已有 Native Mixin 的加载契约。Linux Rust 测试、官方资源准备和 Native 链接分别通过。Linux 官方 `play --instance CSL0262Linux` 返回该隔离启动器尚未登录，游戏和 GPU 待验。macOS 完成平台条件和 native-tls 依赖检查，尚缺 macOS SDK 与主机进行链接和游戏验证。 [启动器与平台](launcher-compatibility-0.2.6.2.md)

## 8. 已知缺口

- 公开安全档案服务器、正式账号主动换肤、整机断网恢复待验。
- 部分 Provider 缺公开可用资产或需要明文 HTTP 授权。独立鞘翅、物品头颅和末地专项未在本轮重新覆盖。
- GPU 硬件单帧执行时间、整机断网后的逐像素恢复和独立几何缓存核验待验。现有计数按 CPU 图集刷新回调和补丁提交记录。
- NCLR Native/WASM 与 macOS 缺可交付运行结果。Linux Native 已构建，实际加载和 GPU 待验。
- Java Loader JAR、APNG、GIF、服务商专用动画仍未实现，256×256 皮肤仍使用 128×128 几何掩模。 [功能矩阵](csl-feature-matrix-0.2.6.2.md)

## 9. 最终产物

`Horizon-CSL-0.2.6.2.hmod` 包内是官方 Native 源码输入，Windows 启动器对目标实例进行原生链接。源码 ZIP、两个文件的 SHA-256、归档条目清单及 Windows DLL 校验由 `DELIVERY-0.2.6.2_CN.md` 和 `verification/package-verification.json` 提供。
