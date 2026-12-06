# Horizon CSL 0.2.6.10 验收报告

开发基线为 0.2.6.9，源码包 SHA-256 为 `1b0e43849161224e4c00833f3b7c44ef76a20a663ac9396677a80748a9e9dbdb`。开发前校验 149 个源码条目及交付清单 136 项。功能对照为 Java CSL v15.1 `5830503dfce07eb272a58754f3d748ba77415107`。

## 自动化、构建与历史回归

| 命令或场景 | 结果 | 证据 |
|---|---|---|
| 0.2.6.9 源码加入第一批回归 | 4 项均按预期复现，0 通过、4 失败、退出码 101 | verification/pre-fix/red.log、red.exit |
| `cargo test --locked --offline --lib -- --test-threads=1` | 126 通过、0 失败、0 忽略 | verification/final-serial.log |
| `cargo test --locked --offline --workspace` | 126 通过、0 失败、0 忽略，另有 0 个 doc-test | verification/final-parallel.log |
| `python -m unittest discover -s build-targets -p test_stage.py` | 16 通过、0 失败、0 跳过 | verification/workspace-tools.log |
| ProfileCache 单项重复 | 100 轮全部通过，超时 0 | verification/repeat-summary.json、repeat.jsonl |
| `cargo horizon-mod check`、`cargo horizon-mod build` | Host 与 WASM 检查成功，官方构建生成 HMOD | verification/sdk-final-check.log、sdk-final-build.log |
| Windows / Linux 官方 Native Build | 两端退出码 0。构建选入独立实例，Native 清单的模组输入摘要相同 | verification/windows-verify-native.log、final-linux-final-driver.log、两份 Native 清单 |
| 公开签名样本重放 | 两个不同 Mojang UUID 合法 RSA/SHA-1 签名均通过，四种无效组合被拒；覆盖 f1bb66f PlayerInfo 更新和清理 | verification/roster.log |

Cargo 并发进程出现过构建目录锁等待。首轮测试、工作区测试与后续探针均结束。16 个并发纹理请求测试使用屏障及对已登记等待者的计数，超时用例使用回环服务等待客户端关闭连接。

### 新增的 12 项测试

| 测试名（去掉 compat10_ 前缀） | 场景和断言 |
|---|---|
| download_failures_fall_through_with_siblings_and_recover | Resolver 至 Ready 全链路；404、503、空正文、HTML 和损坏 PNG；后续 Skin 与前源 Cape/Elytra 同时有效，失败合并无完整磁盘记录，并能恢复 |
| texture_timeout_falls_through_without_clearing_unrelated_slots | 两次 HTTP 超时，后续 Skin 补位，合法 Cape 保留，已确定没有的独立 Elytra 正常清除 |
| remote_body_failure_then_conditional_and_forced_cache_recovery | 损坏 PNG 不保存 ETag，有效正文条件请求可用，304 和强制刷新像素复用 |
| same_url_does_not_cross_feed_skin_cape_or_elytra_processing | 同一个连接地址上的 PNG 按三种槽处理，验证不同垂直 UV 采样与独立资源 |
| sixteen_forks_share_one_http_transfer_and_decoded_pixels | 16 个解析器 Fork 共享一次回环 GET 和同一份像素；另一 Worker 命中 HTTP 缓存时复用解码 |
| different_trust_scopes_and_user_agents_do_not_share_http_cache | 相同 URL 分别切换有效信任作用域和 UA，得到三个实际响应与不同像素 |
| unrelated_urls_can_both_reach_their_servers_before_either_completes | 两个回环端点均收到请求后才释放响应 |
| cancelled_waiter_and_unwound_leader_release_other_waiters_and_allow_retry | 屏障确认三个参与者后取消一个等待者，Leader 异常退出会唤醒另一个，下一次请求可重新执行 |
| parallel_provider_finishing_first_cannot_overtake_priority_or_start_next_window | 高优先级服务器等待低优先级先发回；Skin 仍取高优先级，达到停止条件后第三个端点无连接 |
| gson_scalars_default_null_and_strict_security_values | 数字字符串、精确整值浮点、布尔字符串、null、元数据标量和严格安全字段 |
| custom_directories_follow_known_loaders_and_extralist | 建立 Legacy 模板父目录、本地 JSON 目录及 Wynntils 文件父目录；ExtraList 导入并维持次序 |
| unwritable_directory_reports_source_and_keeps_valid_config_on_reload | 普通文件占用父目录导致创建失败，错误有来源及字段，旧配置及磁盘原件保持可恢复 |

## 实际运行

- 两端先进入本地世界，再分别加入仅绑定 Windows 回环 `127.0.0.1:27163` 的 Minecraft 26.3 测试服。Linux 通过 WSL 回环转发接入。每次各有一个官方图形客户端和两个协议测试玩家。三人采样均为 0 次协议解码错误。
- Windows/Linux 游戏实际请求了一个回环 Mojang 空结果及一个回环 ElyBy Profile。两个测试玩家的 Skin 分别收到 404 和损坏 PNG，Cape 与 Elytra 返回有效 PNG，玩家改用后续本地来源的不同颜色 Skin。两端的实体、Tab 和聊天内联头像有游戏截图。超时与 HTTP 503 由独立回环测试覆盖。
- Windows 硬件 Vulkan 实测了 64/128/256 × Classic/Slim × 第一人称左右手共 12 种组合，实体披风与独立鞘翅、两种手持和放置头颅、两个旁观目标及下界往返。清退协议玩家和清空来源后，活动几何由 3→1→0。Linux 软件 Vulkan 单机实测 256 Classic/Slim 的第一、第三人称；清空配置后的活动几何归零。
- Windows 和 Linux 通过匹配的 Native 构建运行。检测到没有预建平台的 Linux 首轮多人画面依然可见 Tab 和聊天头像，平台准备后有一次复跑误用了 Windows 左右手测试配置，实体共用同一张测试皮肤。重建多人配置后再次取证，两名实体及其红绿头像同屏，见 linux-view 系列。绝对 GPU 占用以及各驱动像素级一致性未专项验收。

## 范围限制

本轮公开 Provider 网络结果见配套 Provider 报告。公开强制 secure profile 服务器现场 roster、Linux 实体 GPU、macOS、NCLR 实机、整机断网和正式账号换肤仍待验。Windows 镜像和 Linux 软件 Vulkan 截图分别保留。
