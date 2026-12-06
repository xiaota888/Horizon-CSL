# Horizon CSL 0.2.5 测试报告

## 1. 基线与构建环境

从用户指定的 `Horizon-CSL-0.2.4-source.zip` 提取到独立目录。基线为 141,428 字节，SHA-256 `5ca8a803ea6b71c05d1d69b4fe9ba63f57d4c8da30b27dcd1e25db959b8f228e`。重新运行基线 `cargo test --lib` 得到 49 通过、0 失败、0 跳过。使用官方 Minecraft 26.3、Horizon `f1bb66f353cf67f2aa4665293fc75c8d91186fc7`、API 0.2、SDK 格式 6、Rust 1.99.1。Rust 测试与 SDK 检查使用 WSL Ubuntu，Windows Native 和真实 Vulkan 客户端使用 RTX 5070 Ti。Java CSL 稳定基线为 v15.1。

## 2. 稳定性修复

| 项目 | 复现与验证 | 实现 |
| --- | --- | --- |
| ProfileCache | 本地皮肤成功更新、披风 503 时 0.2.4 实际覆盖旧记录。新版保留旧磁盘字节，重建解析器后离线读回原皮肤和披风；全部来源确认空后清理 | `src/profile/resolver.rs` 对内存和磁盘使用同一权威性条件 |
| HTTP 200 / 304 | 0.2.4 在缓存目录被文件占用时丢弃已下载的 PNG。新版可解码。使用现有历史 body 和被目录占用的刷新目标复现重命名失败，200 与 304 均返回有效数据。304 无 body 返回网络错误 | `src/network.rs` 将保存失败从网络结果分离 |
| 原子更新 | 注入 `StorageFull`，写一部分临时数据后返回错误，原文件完整、临时文件删除；真实文件系统重命名失败另有测试 | `src/cache_file.rs` 共享原子替换 |
| Cache-Control | 0.2.4 错误保存 `no-store`。新版覆盖大小写、多个 header、空格、引号、重复、负数、`no-store`、`no-cache`、`must-revalidate`、条件请求及普通离线回退 | `src/network.rs` |
| `enableCacheAutoClean` | 新增本地缓存目录测试，验证默认关闭、离线缓存开启时保护及启动清理范围 | `src/horizon/runtime.rs`、`src/network.rs` |
| `forceUpdateSkull` | 单元测试覆盖 TTL、pending 合并、冷却、改配置后重新排队。实机重载时同时验证了头颅保持可用 | `src/horizon/runtime.rs`，关闭时保留有效快照，开启时到期后异步刷新 |
| `enableLogStdOut` | 隔离实例启用时官方启动器合并日志同时收到 stdout 和 stderr。原日志能力保留 | `src/lib.rs`，配置热加载更新开关 |

旧实现的三项失败见 `cache-before.log`。本机网络用例为限定端口的标准 HTTP 模拟服务。GameProfile 不可信字段、缓存信任隔离以及 URL/DNS/跳转的原有回归继续执行。

## 3. 高清 GPU 验证

正式 Native 客户端 `native-f1bb66f-4c12369b789d`。三个同时在线的角色分别使用原始 256、128、64 边长皮肤。`gpu-fixtures.json` 包含 PNG 原始尺寸和哈希。CPU 处理后保持原始比例和边长，日志记录实际送入 GPU 图集队列的 `128×128`、`256×256`、`128×64`、`256×128`，画面显示了次级像素棋盘纹。64 皮肤和 64×32 披风使用原有 GPU 路径。独立 128×64 鞘翅用蓝白条纹区分披风。

实机 `final-hd-tab-heads.png` 查看了实体、Tab、手持和放置头颅。`final-hd-capes.png`、`final-hd-elytra.png` 分别是披风与独立鞘翅。热更新后同一角色、对应头颅与 Tab 一起变色。F3+T 完成资源重载，日志记录重新上传，`resource-reload-messages.json` 保留游戏提示。固定 12 个槽位。使用 16 个 128×128 细棋盘头颅施压时，画面同时出现保留棋盘的头像和呈单色的原 64 路径回退。槽位重用和资源代次重建同时有自动化覆盖。未人工注入 GPU 设备丢失或全部注册失败。

## 4. 透明 GPU 验证

实机截图涵盖第一人称手臂、第三人称正背面、头部/身体/手脚外层、透明披风与不同玩家。共享 Atlas 记录分数 alpha，白色的半透明图案仍可看到 underlying 棋盘，alpha 0 的区域露出基础纹理或背景。使用默认 Horizon Vulkan 管线。第三方 Shader Pack、部分图形设备以及从所有视角观察的透明基底和深度排序仍待专项验证。

## 5. 启动器架构与影响

`profile::Property` 抽离进共享模型，原生网络和渲染仍由 Horizon Adapter 处理。Horizon 当前 SDK 和 Native 配置保留。隔离阶段脚本实际建立三个独立目标，比较各目标共享源码哈希，并测试不同同名产物、模拟 ABI 锁以及错误 SDK 失败后的隔离。NCLR 的公开 WASM std 已下载和哈希核验。它和现有 Horizon SDK 各用不同目录。尚无对应用户指定的 NCLR 锁和工具包，未运行 NCLR Native 或 WASM 构建。隔离阶段没有阻塞高清实现。详见 [启动器兼容性](launcher-compatibility-0.2.5.md)。

## 6. 构建和多人状态

| 核验 | 结果 |
| --- | --- |
| Rust | 61 通过，0 失败，0 跳过。全部 49 项基线保留 |
| `cargo horizon-mod check` | 基准 SDK host、wasm 通过 |
| 官方 HMOD 构建 | `cargo horizon-mod build` 通过，包条目与最终源码及 Native 摘要复核 |
| 官方 Native | `horizon-launcher native-build . --instance CSL025 --version nightly-2026-11-22-f1bb66f --trust-native-code`，标识 `native-f1bb66f-4c12369b789d`。检查了运行中客户端加载的 `horizon_csl.dll` 与 `horizon_patch.dll` |
| 实际本机原版离线多人 | 1 个 Horizon 观察客户端加 2 个官方测试机器人，3 个 UUID。实际离开时名单减至 2，重连回到 3。Nether 仍为 3。切换两台服与回到离线服，解码错误 0 |
| 本机原版在线模式 | 26.3 `online-mode=true`、`enforce-secure-profile=true`，1 个正式账号。日志确认真实 roster 皮肤验签和 UUID-only 头颅官方公网解析 |
| NCLR 与其他启动器 | 2 项隔离机制测试通过。实际 NCLR Native/WASM、其他启动器和真机 GPU 待验证 |

首次隔离构建遇到 GitHub 源包下载 404，采用之前官方启动器缓存的同一提交源码。Native Route 局部变量绑定和方法接收者限制通过改用官方 `MODIFY_EXPRESSION_VALUE` 接入已存在的 `take_drawn()` 解决。最终构建成功。`enableLogStdOut` 开启时，同一事件可在合并日志出现两行。

## 7. 尚未完成

- 用户确认仅有一个正式账号。公开 `online-mode` 服务器和至少两个正式账号同时在线的双签名 roster 未验收。真实公网故障恢复和所有已缓存资产的时序仍待专项验收。
- 第三方 Shader Pack、各种透明基底/排序的完整矩阵、3D 皮肤几何专项和动画披风待后续。开启 Horizon 原生 3D 皮肤时仍用 64×64 像素生成体素几何。
- 64、128、256 以外的高清 GPU 尺寸、iOS/NCLR Native、NCLR WASM、Linux/macOS Native、内联 Profile、旁观者及其余 Provider 公网可用性待补。已有 Horizon 上游 Profile 出站补丁继续独立交付于 0.2.4。
