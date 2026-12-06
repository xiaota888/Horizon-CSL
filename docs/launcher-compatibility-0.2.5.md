# Horizon CSL 0.2.5 启动器兼容性

| 目标 | SDK、API 与 ABI | 构建与实际加载 | 功能与高清状态 |
| --- | --- | --- | --- |
| 官方 Horizon Windows Native | 官方 SDK `f1bb66f353cf67f2aa4665293fc75c8d91186fc7`，Minecraft 26.3，内容 API `0.2`，包格式 `6`，`x86_64-pc-windows-gnu`，mixins `e59da9094f0c2fdda6c627fe9eff22dec6a906f0` | 0.2.5 官方 `cargo horizon-mod check` 与 Native Build 已通过，构建 `native-f1bb66f-4c12369b789d` 已在实际客户端加载。官方 SDK 的 wasm 检查属于基准 SDK 验证 | 已实测普通皮肤、高清皮肤、高清披风和独立鞘翅。公网在线服签名 Profile 验收仍待进行 |
| NCLR Native | SDK 包中有 Native 模板。专用 Native SDK、ABI 和客户端加载契约待确认 | 共享 Core 已同步，未构建、未加载 | 未测试，高清 GPU 能力待确认 |
| NCLR WASM | NCLR iOS WASM SDK，`wasm32-unknown-unknown`，锁和 SDK 源码 `mod_abi=1` | SDK 完整性检查通过。缺少 MSVC `link.exe`，尚无可用 SDK 构建工具。CSL WASM 未构建，未加载 | 尚缺受控 HTTPS 下载和内置玩家纹理绑定的公开 WASM Host API。常规及高清 GPU 纹理均未实测 |
| 其他 Horizon 启动器 | 待确认各自 SDK、API、ABI 与构建目标 | 待验证 | 待验证 |

官方 Horizon 的构建、加载和功能结论来自正式 0.2.5 交付记录。此次工作区更新保留了这套已验证 SDK 与 Rust GNU 1.99.1，并校验目标副本。本轮只核验路径与同步。 [0.2.5 正式交付记录](../outputs/Horizon-CSL-0.2.5/DELIVERY-0.2.5_CN.md)

## NCLR SDK 接收与 WASM 边界

- 原始 `nclr-sdk-final.zip` 为 65,988,596 字节，SHA-256 为 `9c193a60a5f79f7801afdf9fdcdceb944363a676b18e45e5731e7619f00480cc`。NCLR 提交为 `b6a0203699ba72f8a30815b5a66061b86200af51`，Horizon 上游提交为 `69ab572dbd1bf2f2924a424f791014e09d9d0b50`。
- SDK 保留在 `F:\Codex\Horizon-CSL\work\v025\targets\nclr-wasm\sdk\nclr-sdk-final`。`sdk-lock.json` 和 `std/` 均位于该根目录，SDK 源码在 `sdk-tree/`。相对路径以 `nclr-wasm` 目标目录为基准。
- `check-sdk.ps1 -SdkAbi 1` 输出 `ok`，两份 `.wasm` 成员的大小与 SHA-256 均各自匹配锁。`horizon-wasm-std-1.99.1.wasm` 的 SHA-256 为 `3e961c6b0eaac00c85b7c8d203b41165b6f6337cbf6592bbd5e0410d875ee1c1`，`horizon-wasm-std.wasm` 为 `123d39c44516ea2fed47f9a8099b5a96e35a675cf802a7e9aa4d149cb781296b`。锁中 `mod_abi=1` 与 SDK `MOD_ABI` 一致，历史 IPA 的 ABI 属于锁中声明，实际加载仍待验。
- 已有独立 Rust 1.99.1 Windows MSVC 工具链，提交 `58cf8f9c35b355199727627d07ae34a4e2846d67`，`wasm32-unknown-unknown` 已安装。工具链先前的最小链接探针报告找不到 `link.exe`，指定路径仍无 `cargo-horizon-mod.exe`。公开 smoke 示例覆盖其自身入口，CSL 构建与客户端加载需单独验证。 [SDK 接收验证与 Host API 依据](../outputs/Horizon-CSL-0.2.5/NCLR-SDK-INTAKE-0.2.5_CN.md)

## NCLR Native 分阶段记录

| 阶段 | 状态 |
| --- | --- |
| SDK 包包含 Native 模板 | 已确认 `sdk-tree/crates/cargo-horizon-mod/template/native/horizon-mod.toml` 存在 |
| Native API 与 0.2.4 原生实现逐项对照 | 待完成 |
| CSL 使用该 Native API 编译 | 未执行，专用 SDK 与工具链待验证 |
| NCLR 客户端接受该模组 | 待核实加载契约 |
| 模组在 NCLR 实际加载 | 未测试 |
| CSL 功能在 NCLR 实际运行 | 未测试 |

## 工作区操作

在 Windows 上使用 Python 3.11 或更新版本，从权威仓库调用 `build-targets/stage.py`。`--refresh` 用上次同步清单检查人工改动，再验证临时拷贝并更新指定目标。`--horizon-sdk` 仅在官方目标缺少 SDK 时使用。`--nclr-sdk` 校验位于目标配置路径的 SDK。两套 NCLR staging 只同步共享 Core，目前无对应的 Cargo 与模组清单。

```powershell
$targets = 'F:\Codex\Horizon-CSL\work\v025\targets'
python build-targets/stage.py horizon $targets --refresh
python build-targets/stage.py nclr-native $targets --check
python build-targets/stage.py nclr-wasm $targets --check
python -m unittest discover -s build-targets -v
```

后续实际构建前，用专属 `CARGO_HOME`、`CARGO_TARGET_DIR` 和匹配的私有工具链运行对应目标 `--preflight`。路径、源码清单或 SDK 检查失败时先修正或确认差异。详情见 [工作区审计](workspace-audit-0.2.5.md)。
