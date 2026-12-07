# Horizon CSL 0.2.9 Preview.2 构建说明

## 前置条件

需要 Horizon 官方 Launcher、`cargo-horizon-mod`、Rust 1.99.1 和 Minecraft Java 26.3 资源。供实机使用的 Horizon 构建为 `f1bb66f353cf67f2aa4665293fc75c8d91186fc7`，SDK 格式 6，Native API 0.2，Mixin 修订 `e59da9094f0c2fdda6c627fe9eff22dec6a906f0`。玩家资源通过官方 Launcher 准备。源码 ZIP 不包含游戏资源或 SDK。 [Horizon 官方网站](https://playhorizon.dev/)

## Windows x64

固定工具链目标为 `x86_64-pc-windows-gnu`，需要与之匹配的 GNU 链接工具。HTTPS 使用 Schannel。

```powershell
cargo horizon-mod check
cargo test --locked --lib
cargo test --locked --workspace
python -B build-targets/test_stage.py -v
cargo build --locked
cargo horizon-mod build
```

## Linux x86_64

固定工具链目标为 `x86_64-unknown-linux-gnu`。Cargo 编译需要 C 工具链及 OpenSSL 开发库。官方 Launcher 的原生构建依赖随目标 Horizon 构建准备。

```sh
cargo horizon-mod check
cargo test --locked --lib
cargo test --locked --workspace
python3 -B build-targets/test_stage.py -v
cargo build --locked
cargo horizon-mod build
```

> [!TIP]
> 如果已缓存固定 SDK 和 registry 依赖，可按验收脚本为 Cargo 加上 `--offline`。请保留随项目提供的 `Cargo.lock`。

SDK 检查、HMOD 打包及本轮与历史 Linux 验证范围见 [测试报告](docs/test-report.md)。

## Native 模组和产物

官方 Launcher 中创建测试实例并导入 `.hmod`，启用后执行 Native Build。既有验收使用以下入口，实例应已启用待验收 HMOD。

```text
horizon-launcher native-build --instance "Horizon CSL Test" --version nightly-2026-11-22-f1bb66f --trust-native-code
```

- `cargo horizon-mod build` 输出 `target/horizon-mod/horizon_csl.hmod`。HMOD 是源代码包。
- 普通 Cargo 输出位于 `target/`，或由 `CARGO_TARGET_DIR` 指定。普通 Cargo 不编译作为宿主注入点的所有 Mixin helper。
- 原生库由 Launcher 放在它管理的版本目录。实际加载需使用同一个固定宿主。构建成功、SDK 检查通过和游戏实机显示应分别验收。

[适用环境](README.md#适用环境) · [反馈与联系](README.md#反馈与联系)
