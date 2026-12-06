# Horizon CSL 0.2.6.11 测试报告

Minecraft 26.3、Horizon f1bb66f、Mod API 0.2。基线 0.2.6.10 的 158 个源码条目与 128 项 SHA-256 均通过核对。新增六个测试先在原版 Rust 基线复现，随后用 0.2.6.11 验证。

| 检查 | 结果 | 归档证据 |
|---|---|---|
| 0.2.6.10 加入同样六项测试 | 0 通过、6 失败、退出 101，126 个用例因名称筛选未运行 | verification/pre-fix/red.log、red.exit |
| `cargo test --locked --offline --lib -- --test-threads=1` | 132 通过、0 失败、0 忽略 | verification/final-serial.log |
| `cargo test --locked --offline --workspace` | 132 通过、0 失败、0 忽略；0 文档测试 | verification/final-parallel.log |
| `python -m unittest discover -s build-targets -p test_stage.py` | 16 通过、0 失败、0 跳过 | verification/workspace-tools.log |
| ProfileCache 重复测试 | 100 轮通过、0 超时 | verification/repeat-summary.json |
| `cargo horizon-mod check` / `cargo horizon-mod build` | Host 检查、WASM 检查及官方 HMOD 构建退出 0 | verification/sdk-final-check.log、sdk-final-build.log |
| Windows/Linux 官方 Native Build | 两端退出 0，PE/ELF 与清单摘要一致 | 平台报告、verification/native-mods 清单 |
| 固定公开样本验签重放 | 两个合法 RSA/SHA-1、四类无效输入拒绝，真实 f1bb66f roster 编解码路径 | verification/roster.log |

## 六项新增回归

- `compat11_gson_provider_scalars_preserve_ids_and_wynntils_flags` 覆盖 CustomSkinAPI、UniSkinAPI 数字纹理 ID、模型优先级和 Wynntils 字符串布尔。
- `compat11_malformed_profile_fields_are_never_authoritative_absence` 覆盖非零字符串 errno、错误容器和 URL 错型，并保持合法 null 的空资料行为。
- `compat11_rejected_metadata_does_not_stick_in_http_cache` 覆盖 HTTP 200 坏元数据、立即恢复、缓存 ETag 和 304。下一次请求不附坏正文的 ETag。
- `compat11_confirmed_http_absence_retires_stale_metadata_offline` 覆盖 204、404 后的资料退役。关掉回环源后不能复活旧缓存。
- `compat11_mojang_session_rejects_wrong_uuid_and_malformed_envelope` 覆盖 UUID 不符、错误封套和合法空会话。上游有效公网样本另外走独立探针。
- `compat11_wynntils_unpadded_base64_decodes_and_retains_security_policy` 覆盖受限内联 Base64 和 ServerTexture 安全拒绝。

## 真实 Mojang 签名与名册

原版 26.3 测试服仅监听 `127.0.0.1:27167`，使用 `online-mode=true`、`enforce-secure-profile=true`。使用现有授权账号通过官方 Horizon 启动器加入，Mojang 会话完成在线认证。Linux 客户端收到 ADD_PLAYER 属性、RSA/SHA-1 验证状态 `verified`。Skin、Cape 下载与解码成功，Tab 标为已签名，解码错误 0。截图 `screenshots/linux-secure-tab.png` 与 `verification/online-signature-evidence.json` 对应。此场景只有一个正式账号，覆盖自己的有效签名名册。

服务端启动阶段取得 Minecraft Services 公钥时曾报连接超时。保持原有验证设置，实际连接随后成功。归档保留白名单式错误摘要、模式和签名指纹。未取得经授权的公网 26.3 强制安全资料服及远端玩家现场。固定样本重放另列。

## 游戏内回归

- **Windows 硬件 Vulkan**。官方 Native 构建运行单人和本机三人世界。第一人称 64/128/256 × Classic/Slim × 左右手共 12 组合，另有实体披风、独立翼、两个手持/放置头颅、两个旁观者目标与下界往返。退场和配置清空最后使活动模型及活动 Polygon 容量归零。
- **Linux 软件 Vulkan**。官方 Native 构建运行 256 Classic/Slim 的第一、第三人称，以及本机三人服。两名测试玩家皮肤、三人 Tab、两种内联头像有同屏画面。单人重载为空后活动模型归零。
- **多人回归**。分别使用一个图形客户端与两个协议测试玩家，三人状态采样均为 0 次协议解码错误。两个图形客户端分别实发回环请求，反复收到标有 max-age 的错误 Profile，继续收到 404/损坏 PNG，并选择 LocalSkin 的独立皮肤，同时下载有效的 Cape/Elytra。交付 36 张 1280×720 游戏 PNG。
- **执行修正**。一次 Linux 单人驱动因 Windows 写入的 CRLF 不能解析 shell 命令，换成 LF 后从相同 Native 构建重跑，游戏和截图驱动均退出 0。自动化、回环网、实机及半完成情况均单独记录。Linux 独立翼 GPU 画面、完整资源包热重载、公开安全服远端玩家及正式换肤尚未验收。
