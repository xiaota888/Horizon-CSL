# Horizon CSL 0.2.6.1 测试报告

0.2.6 基线源码 ZIP `f524441129765d5752a019b81624b14e2a73a570d93e6411eab90f2604e8173c`，HMOD `73d2eb28d6e35cb0a9ff60140671440261068f54d6432b6dfd89cb821330567b`。88 个权威源码条目与 ZIP 一致后开始工作，记录了 635 个历史交付文件的 SHA-256。目标 Minecraft 26.3、Horizon `f1bb66f353cf67f2aa4665293fc75c8d91186fc7`、API 0.2、Rust 1.99.1。

## 帐号与协议测试

| 层级 | 实际结果 |
| --- | --- |
| 公开 online-mode 单账号 | 缺少可用并能确定服务端安全档案参数的公开测试服，待完成 |
| 本机正式账号 | 真实 Java 26.3，`127.0.0.1:27139`，`online-mode=true`、`enforce-secure-profile=true`。1 个正式账号先后取得实体 ID 9 和 20，名单、Tab 与本人模型显示有截图，退出和重连均记录。两次解码错误均为 0。服务器记录账号认证成功，未在该实机记录中单独捕获完整 roster Property 与每次 RSA 判定，账号披风与换皮待验 |
| 独立签名 roster 协议测试 | 2 个公开 Mojang 样本、2 个不同 UUID、2 个不同 URI 和解码像素、2 个有效签名、4 个无效输入拒绝。使用 f1bb66f 的真实编码器与解码器模拟加入、更新、移除、重入、维度、Login 和取消。再次解析第一份记录仍取得原纹理。两个公开样本另通过独立内联对象在客户端同时显示 |
| 公开服务器双正式账号同时在线 | 受账号条件限制，未完成验证 |

## 游戏内生命周期与动画

官方 Windows Native `native-f1bb66f-153473666a28` 实际加载于 CSL0261。离线测试用 1 个 Horizon 客户端与同服机器人。旁观者依次观战主世界、下界、末地目标，末地目标离开后重入并再次被观察，退出旁观后回主世界。保存了各步骤画面和状态，解码错误 0。目标披风已实机进行故障切换，旁观时同时更换目标皮肤和披风仍是独立待验用例。

| 动画目标数 | 在线连接数 | 整体 GPU 使用 | 图集显存 |
| ---: | ---: | ---: | ---: |
| 1 | 2 | 209.6 MiB | 112 MiB |
| 3 | 4 | 231.9 MiB | 112 MiB |
| 5 | 6 | 215.6 MiB | 112 MiB |
| 13 | 14 | 231.9 MiB | 112 MiB |

峰值连接画面有 13 名测试目标。每份测试动画为 2–4 帧。5 名同屏的 24 帧视频记录了真实换帧。峰值样本的进程常驻内存为 659.9 MiB。共享图集分配稳定。整体 GPU 还包含场景数据，移除玩家后的单次记账不能推导 CSL 独占显存。GPU 单帧上传次数、命中比与 CSL 帧处理耗时未独立仪表化。槽位上限与回收有自动测试。

本机 HTTP 实际注入 `.mcmeta` 404/503、损坏 JSON、PNG 404/503、损坏 PNG，以及 256×2176 像素表超限。记录了故障请求、各阶段截图和切回正常后的画面。资源重载执行后留存截图。自动测试继续覆盖后台缓存与离线回退。整个网络断开、真实慢连接、每一类回退的逐槽位像素比对仍待专项验收。

## 构建与回归

- `cargo test --lib` 实际 72 通过，0 失败，0 跳过，原有 69 项保留。新增在途元数据合并边界、动画像素上限和旁观者实体 ID 重用三项。
- 官方 `cargo horizon-mod check` 的 host/wasm 均通过，`cargo horizon-mod build` 生成 `.hmod`，Windows Native 链接和实机通过。
- 实际 Windows 命令为 `horizon-launcher native-build F:\Codex\Horizon-CSL\work\v0261\targets\horizon\project --instance CSL0261 --version nightly-2026-11-22-f1bb66f --trust-native-code`。模组 DLL SHA-256 为 `1f4ac8afa4404fe727ce6465ee9af6ca4a352b77b438a597dd76c218bc8a4055`。
- Linux WSL 已链接 Rust 测试与真实签名探针。Linux 官方客户端发行版已下载。官方启动器要求准备其锁定的 `lwjgl-freetype-3.4.3.jar`，本机 26.3 元数据对应的库版本为 `3.4.3-mojang-2.15.0`。官方 Native 流程停在资源准备阶段。macOS 未构建或加载。
- NCLR 独立 SDK/ABI 检查通过。Windows MSVC 链接器探针仍缺 `link.exe`，NCLR Native 与 WASM 均没有可安装 CSL 成品。

[Provider 公网结果](provider-verification-0.2.6.1.md) · [启动器和平台](launcher-compatibility-0.2.6.1.md) · [功能矩阵](csl-feature-matrix-0.2.6.1.md)
