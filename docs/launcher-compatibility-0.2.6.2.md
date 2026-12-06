# 0.2.6.2 平台与启动器

| 目标 | SDK 和工具链 | 本轮证据 |
| --- | --- | --- |
| Windows Horizon Native | `f1bb66f`、API 0.2、包格式 6、Rust 1.99.1 GNU，mixins `e59da9094f0c2fdda6c627fe9eff22dec6a906f0` | 官方 Native 构建 `native-f1bb66f-fca483b42ae2`。客户端加载与实机状态见测试报告 |
| Linux Horizon Native | 官方 `f1bb66f`，Rust `x86_64-unknown-linux-gnu`、`cc`、OpenSSL | Rust 单元测试、官方游戏资源准备和 Native 链接通过，构建 `native-f1bb66f-c2a261a807ff`。实际加载和 GPU 待验 |
| macOS Horizon Native | `native-tls 0.2.14` 在 `target_vendor=apple` 使用 Apple Security Framework；Rust 目标为 `aarch64-apple-darwin` 或 `x86_64-apple-darwin` | 已检查平台条件。当前 Windows/WSL 无 Xcode、macOS SDK 或实机，未交叉构建、链接或加载 |
| NCLR Native | 用户提供的 SDK 有 Native 模板，iOS 入口调用 `horizon_mod_wasm::load_installed` | 当前 iOS SDK 和源码未提供 f1bb66f Native Mixin 的可用加载契约，未生成、安装或运行 NCLR Native CSL |
| NCLR WASM | SDK `b6a0203699ba72f8a30815b5a66061b86200af51` / Horizon `69ab572dbd1bf2f2924a424f791014e09d9d0b50`，Rust 1.99.1 MSVC，`MOD_ABI=1` | `check-sdk.ps1` 通过。`where.exe link` 和最小链接探针确认缺少 MSVC `link.exe`。工具链未就绪，后续 `mod-build.ps1`、`verify_mod.py` 和 `cargo-horizon-mod check` 未执行。无成品或实际加载 |

NCLR WASM Loader 在 `horizon-mod-wasm/src/runtime.rs` 读取 `horizon_mod_abi`。当前 iOS 公开 Host API 仍缺少受控 HTTPS 下载、客户端完整签名 roster 快照及内置角色皮肤/披风/Tab 的纹理绑定。原生 Horizon target、NCLR Native 和 NCLR WASM 各有独立 SDK、Cargo Home、缓存及产物目录。

## Linux 官方资源准备

本轮以发行包 `research-lock.json` 内固定的 26.3 manifest SHA‑1 `11f1aefe473eefba0af62e3286c33b692807b2eb` 为准，下载原样 Mojang JSON。此前 PCL 的 26.3 元数据对应 `3.4.3-mojang-2.15.0`，此固定 manifest 指定 `3.4.3`。候选文件按官方 SHA‑1 校验；原 PCL 目录只读。

| 文件 | SHA-256 |
| --- | --- |
| `lwjgl-freetype-3.4.3.jar` | `b331b9d2a29c1b330c3887d33c14dab9d7eed3f763bb8f5ca559eec02d73f075` |
| `lwjgl-freetype-3.4.3-natives-linux.jar` | `cbc702aa1d9c8fece6fe46a4e606c7c164eb7f0f7ca79f668dd95544db53fb2c` |

WSL 启动器在 Linux 原生文件系统中准备资源，F 盘保留只从权威源码生成的 staging 和日志。 [测试报告](test-report-0.2.6.2.md) · [Mojang 固定版本清单](https://piston-meta.mojang.com/v1/packages/11f1aefe473eefba0af62e3286c33b692807b2eb/26.3.json)

Linux 构建环境缺少 `pkg-config`、ALSA 和 libudev 开发文件。使用 Ubuntu Noble 固定版本的软件包补到本轮私有目录，未修改 WSL 系统包。官方启动器安装了其固定的 Rust 1.99.1。GitHub codeload 对目标源码返回 404，之后复用此前从 Horizon 官方镜像保存、SHA-256 与调研记录匹配的源码归档。启动器按正常 Native 流程读取隔离源码缓存，项目和游戏版本均为同一 f1bb66f。 [官方镜像依据](research.md)

Linux 的官方 `play` 要求在该启动器内登录拥有 Java 版的 Microsoft 账号。Windows 隔离实例上的登录保持在原实例。当前 Linux 没有客户端加载和 GPU 功能观测。

Linux ELF 与 Windows DLL 均保留在各自的隔离实例。HMOD 的 54 个源码条目在两套 Native manifest 中使用相同的 SHA-256 摘要 `709545d801e48cf11a2572255da55699fa327c70e18e680d41b00e25919c7fc8`。各平台从交付 HMOD 经官方 Native Build 生成自己的库。

| Linux 文件 | 字节 | SHA-256 |
| --- | ---: | --- |
| `libhorizon_csl.so` | 16,450,448 | `8df89b609b48cc24f5b564240bb1528084caf4870bf77df91635d94ce387c974` |
| `libhorizon_patch.so` | 440,776 | `99ff80d813e7c4fd2c029b55a2686a1639d6a2e175c8c2b7f8a65c06bb5b4e2b` |
