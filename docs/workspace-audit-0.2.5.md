# Horizon CSL 0.2.5 工作区审计

## 整理前现状

| 路径 | 实际状态 |
| --- | --- |
| `C:\Users\admin\Documents\Codex\2026-12-04\horizon-csl-rust-minecraft-horizon-mod` | 目录存在，最初只有 `.horizon-cache`、`outputs` 和 `work`。正式 Rust 源码和 Cargo 清单尚未落在根目录 |
| `F:\Codex\Horizon-CSL\work\v025\Horizon-CSL` | 旧开发树存在。与正式 0.2.5 ZIP 的 75 个条目逐项核对，仅启动器兼容表存在已记录的后续 SDK 接收更新 |
| `F:\Codex\Horizon-CSL\work\v025\targets\horizon` | 旧 staging 的 40 个 Rust 哈希全部匹配，64 个来自原始归档的文件一致。项目的 `.horizon/sdk` 尚不存在，已验证 SDK 在旧开发树 |
| `F:\Codex\Horizon-CSL\work\v025\targets\nclr-native` | Core-only staging 的 10 个 Rust 哈希全部匹配。SDK 目录为空 |
| `F:\Codex\Horizon-CSL\work\v025\targets\nclr-wasm` | Core-only staging 的 10 个 Rust 哈希全部匹配。接收后的目标配置把 `sdk_path` 指向 `sdk-tree`，而归档内模板仍指向外层 `sdk/` |
| `F:\Codex\Horizon-CSL\work\v025\targets\nclr-wasm\sdk\nclr-sdk-final` | SDK 锁、源码树、两份标准库、脚本、补丁、规范和 ABI 契约均存在 |

0.2.5 原始源码 ZIP 为 166,707 字节，SHA-256 为 `7fe2ea4be444ca9efd5e60dcf6e3237b482e99d5c60e431d5a923f62c2ce946d`。以该正式归档初始化 C 盘根目录，再从 C 盘刷新目标。旧 F 盘源码与已验收包都保留。NCLR 的新证据来自 SDK 接收记录和实物校验。

## 整理后目录与核验

- 唯一权威源码根为 `C:\Users\admin\Documents\Codex\2026-12-04\horizon-csl-rust-minecraft-horizon-mod`。后续在这里修改源码、目标配置和文档。`F:\Codex\Horizon-CSL\work\v025\Horizon-CSL` 保留作旧开发快照和官方 SDK 原件来源。
- F 盘独立构建根为 `F:\Codex\Horizon-CSL\work\v025`。三个目标各自使用目标目录下的 `project`、`toolchains`、`cargo-home`、`target` 和 `artifacts`。SDK 与锁文件的位置按各目标 `target.toml` 解析。
- 官方目标旧 staging 建立于 16:50，五份 0.2.5 文档随后于 16:56 至 16:58 创建。一次性旧清单迁移允许补齐这五份当时尚未纳入的文档。已有文件逐项校验，其他缺失和手动修改会停止刷新。

| 目标目录（相对于 `work\v025\targets`） | 源码同步 | SDK、工具链与路径预检 |
| --- | --- | --- |
| `horizon` | Native 项目，76 个清单条目，含 40 个 Rust 文件及 Cargo、模组清单 | 官方 `f1bb66f` SDK 使用 `project\.horizon\sdk`。从原件复制后，1,674 个文件逐一核对一致。原有 Rust GNU 1.99.1 的目标内副本已核对 `rustc.exe` 哈希与版本。路径预检通过 |
| `nclr-native` | 共享 Core，16 个清单条目，含 10 个 Rust 文件 | 独立的 `sdk`、`toolchains` 已预留。SDK、工具链、Native ABI 和加载契约待验证 |
| `nclr-wasm` | 共享 Core，16 个清单条目，含 10 个 Rust 文件 | `sdk\nclr-sdk-final` 下的 SDK 锁、两份 `std` 和 `mod_abi=1` 校验通过。独立 Rust MSVC 1.99.1 已核对。待解决 `link.exe`、SDK 构建工具及 CSL WASM Host 接口 |

`source-sha256.json` v2 列出目标相对路径、C 盘来源相对路径与 SHA-256。生成的 Cargo 路径配置单独记录哈希。SDK、工具链、缓存和产物由目标各自管理，不写入源码同步清单。旧 NCLR WASM 的 `wasm-std` 目录保留，现用标准库位于 SDK 根下的 `std`。

## 验证与报告

Windows 上实际执行 `python -m unittest discover -s build-targets -v`，14 项通过，0 失败、0 错误、0 跳过。覆盖工作区隔离、原始文档迁移、人工修改检测、错误回滚以及 SDK、工具链、缓存和产物保留。`check-sdk.ps1` 实际输出 `ok`。本轮仅运行工作区检查和工具链只读版本探针。

C 盘 40 个 Rust 文件、`Cargo.toml`、`Cargo.lock`、`horizon-mod.toml` 和许可证文件与 0.2.5 原始 ZIP 一致。`outputs/` 的 588 个文件逐一匹配整理前快照，覆盖 0.2.0 至 0.2.5 的历史交付。本轮未执行 Native Build、WASM Build 或重新打包。

| 原始交付 | 大小 | SHA-256 |
| --- | ---: | --- |
| `Horizon-CSL-0.2.5.hmod` | 99,069 字节 | `54e27704662612847bdfa61801b528e75c8102f0507db2b7ed16491b4bf73f10` |
| `Horizon-CSL-0.2.5-source.zip` | 166,707 字节 | `7fe2ea4be444ca9efd5e60dcf6e3237b482e99d5c60e431d5a923f62c2ce946d` |

逐项结果、路径与待处理项位于 `F:\Codex\Horizon-CSL\work\v025\reports\workspace-source-integrity.json` 和 `workspace-layout.txt`，同目录保存整理前快照及测试日志。

## 后续刷新与构建前检查

从权威源码目录运行下列命令。示例只执行同步与预检。

```powershell
$targets = 'F:\Codex\Horizon-CSL\work\v025\targets'
python build-targets/stage.py horizon $targets --refresh
python build-targets/stage.py horizon $targets --check
```

实际构建前，在该目标的专用 PowerShell 子进程中设置对应的环境变量并执行预检。工具链路径使用对应目标的 `toolchain_path`。NCLR 目标各自运行检查，`--preflight` 会返回待处理状态，直到所需 SDK、适配清单和工具齐备。

```powershell
$targets = 'F:\Codex\Horizon-CSL\work\v025\targets'
$targetRoot = Join-Path $targets 'horizon'
$env:CARGO_HOME = Join-Path $targetRoot 'cargo-home'
$env:CARGO_TARGET_DIR = Join-Path $targetRoot 'target'
$env:RUSTC = Join-Path $targetRoot 'toolchains\1.99.1-x86_64-pc-windows-gnu\bin\rustc.exe'
python build-targets/stage.py horizon $targets --preflight
```
