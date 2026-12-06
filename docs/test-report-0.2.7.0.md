# Horizon CSL 0.2.7.0 测试报告

基线 ZIP SHA-256 为 `e264e83583f2d7f3ea55c4eb328547af37f58c1606ed53d257b8ee7fd96d22a7`。Java CSL v15.1 与 Horizon 源码分别固定到 `5830503dfce07eb272a58754f3d748ba77415107` 和 `f1bb66f353cf67f2aa4665293fc75c8d91186fc7`。

| 验证项 | 实际结果 |
|---|---|
| Rust lib，`cargo test --locked --offline --lib -- --test-threads=1` | 138 通过，0 失败，0 跳过 |
| Rust Workspace，`cargo test --locked --offline --workspace` | 138 通过，0 失败，0 跳过。Doc-tests 0 |
| 边界测试重复执行 | 100 通过，0 失败，0 超时 |
| 工作区工具，`python -m unittest discover -s build-targets -p test_stage.py` | 16 通过，0 失败，0 跳过 |
| Horizon SDK，`cargo horizon-mod check` | Host、WASM 退出码 0。Native 源码包仍绑定 f1bb66f，有一条 Rust 1.99.1 的原子 API 弃用告警 |
| Horizon HMOD，`cargo horizon-mod build` | 退出码 0。包条目逐个核对源码及 Windows Native 实际输入。Windows/Linux Native 规范化输入 SHA 与 HMOD 一致 |
| Windows Native 官方构建 | `native-f1bb66f-5553597c5286`，退出码 0 |
| Linux Native 官方构建 | `native-f1bb66f-067c8c2ead67`，退出码 0 |
| Windows 与 Linux 实机 | Minecraft 26.3、每端一个客户端和两个协议测试玩家，协议解码错误各 0。两个远端头像退出时清除，头颅、旁观、维度往返和嵌套聊天对象有画面 |
| 资源包和高清 | 每端六次重载，涵盖连续切包、卸载与 F3+T。每代记录 512×512 和 1024×1024 原图上传。当前画面保留三名玩家不同纹理 |
| 本机回环 HTTP | 每端在运行游戏中遇到 404、截断 PNG 和 HTML。后续本地皮肤及成功的 Cape/Elytra 能显示 |
| 公网 Provider | Mojang、LittleSkin、OptiFine 实际下载并解码。MinecraftCapes 在测试专用 CDN 域信任下解码。缺正样本的来源见 Provider 报告 |
| 本机在线 Secure Profile | 最终 Linux 构建，正式账号、`online-mode=true` 和 `enforce-secure-profile=true`，ADD_PLAYER 的 Property 及签名哈希与已验证记录一致。Skin、Cape 解码，Tab 记录为 signed，协议错误 0 |
| 固定样本 | 两个公开签名 Profile 重放通过，四个修改样本拒绝。该组与本机在线验证分别归档 |

## 主要回归处理

- 0.2.6.11 的独立基线中新增 512 原图断言，先复现失败。本轮实现保留完整像素后通过。
- 披风处理的中间改动在 `compat10_same_url_does_not_cross_feed_skin_cape_or_elytra_processing` 中造成旧帧图首帧语义变化，恢复原有解析后全量重跑。
- 官方 mixin 工具分别报告宏歧义和不支持 `?` 注入上下文。最后以 SDK 的函数索引指纹固定资源入口，保留宿主行为并通过 Windows/Linux Native。
- Windows 中间实机仍记录 1024 回退，发现宿主普通 GUI sprite 高度限制。最终改用生成式 atlas 并重跑两端。
- Linux 首次资源包场景使用了剩余生命周期不足的回环转发，三个连接一同断开。启动本轮独立转发后相同源码完整通过。保留首次失败场景的日志。

官方构建命令在两端均为 `horizon-launcher native-build <本轮源码目录> --instance <本轮实例> --version nightly-2026-11-22-f1bb66f --trust-native-code`。实例为 `CSL0270`、`CSL0270Linux`，具体入口见 `verification/harness/`。Windows 和 Linux Native 构建输入及 DLL/SO 校验见 `verification/package-check.json` 和 Native 清单。

本轮使用宿主 Vulkan 游戏画面和图集上传诊断，GPU 计时、读回和单独显存采样没有执行。Linux 补测了 GUI 缩放 2 和 4，设置回执和截图独立留档。其他缩放与配包组合、公网强制 Secure Profile 远端玩家名册和 Linux 硬件 Vulkan 还需实测。