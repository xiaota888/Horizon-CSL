# Horizon CSL 0.2.9 Preview 测试报告

本轮复验日期为 2026-12-07（Asia/Shanghai），固定 Rust 1.99.1、Horizon `f1bb66f`、Minecraft Java 26.3。测试在独立工作区运行。原始日志、构建输入清单和结果汇总与源码 ZIP 一并交付在 Preview 工作区。

| 检查 | Windows x64 | Linux x86_64（WSL） |
| --- | --- | --- |
| `cargo test --locked --offline --lib` | 210 通过，0 失败，0 忽略 | 210 通过，0 失败，0 忽略 |
| `cargo test --locked --offline --workspace` | 210 通过，0 失败，0 忽略 | 210 通过，0 失败，0 忽略 |
| `build-targets/test_stage.py -v` | 16 通过 | 16 通过 |
| `cargo build --locked --offline` | 通过 | 通过 |
| `cargo fmt --check` | 继承的格式差异，完整检查失败 | 继承的格式差异，完整检查失败 |
| `cargo clippy --locked --offline --all-targets --no-deps` | 完成，有警告 | 完成，有警告 |
| `cargo horizon-mod check` | 通过 | 通过 |
| `cargo horizon-mod build` | 通过 | 通过 |
| 包对照 | Windows 和 Linux 所建 HMOD 解包后的 77 个文件逐字节相同 | Windows 和 Linux 所建 HMOD 解包后的 77 个文件逐字节相同 |

lib 与 Workspace 的 210 项是同一组带断言的测试，含配置、签名、UUID、独立逐槽撤权、gzip、200/304/503、重新启动缓存、静态披风、动画和晚到结果。测试数量不与 Workspace 重复累计。静态检查、单元测试、Native 编译及游戏实机证据在交付报告中分别记录。

本轮官方 Launcher 在 Windows RTX 5070 Ti 硬件 Vulkan 和 Linux WSLg llvmpipe 软件 Vulkan 上重新编译、加载 Native。两端均在本地世界画面中显示 128×128 皮肤和 160×80 静态披风。已有资源包叠加、多身份纹理生命周期、动画和物品组件 72 的记录来自封存验收。官方发送端限制、公网 roster 和平台缺口见 [已知限制](../KNOWN_ISSUES.md)。

早期 0.2.0 开发实测见 [历史报告](test-report-historical.md)。
