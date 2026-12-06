# Horizon CSL 0.2.6.9 验收报告

基于 Java CSL v15.1 `5830503dfce07eb272a58754f3d748ba77415107`，从 0.2.6.8 完整源码包 SHA-256 `44829529341e0209690eee1b6ef254890d99ebe96e84ecde4e616b0b5c8a593b` 开始。开发前核对 145 个包内源码文件；交付复核覆盖 1,361 个历史文件。

## 本轮修改

| 源码 | 修复与证据 |
|---|---|
| src/config/mod.rs、src/security.rs | 无类型来源保留在解析结果但不参与请求和域名授权；同名官方项允许从 null 恢复协议。无效 JSON、参数类型错误仍按现有保护机制处理。真实测试配置首项刻意不设 type，最终双平台都加载后续皮肤。 |
| src/profile/resolver.rs | 名称查询只将合法空数组判作未找到；结构错误保留失败状态。命中名称缓存前验证端点，用实际请求头和信任范围隔离 UUID；名称响应大小限制 1 MiB。远端 Mojang、ElyBy、MinecraftCapes 在合并前逐槽检查 URI；拒绝的槽让出位置，合法兄弟槽保留。 |
| src/profile/resolver.rs、src/network.rs | 新的本地 Profile 副本标记已按新规则处理来源。旧混合来源副本仅恢复可以重新验证的 URL；合规旧 HTTP 缓存仍能按当前策略命中。验证工具分别读写新旧格式。 |
| src/test_suite/config_tests.rs、src/test_suite/resolver_tests.rs | 新增 4 个缺陷回归用例。原名称缓存测试仍要求更换 Profile 键后无需再 POST 并返回相同皮肤；其虚拟附件改用策略本已允许的官方纹理域名，另有新测试明确断言不可信地址被拒。 |

## 自动化、构建和重复测试

| 项目 | 结果 | 证据（verification/） |
|---|---|---|
| 修复前同组新用例 | 0 通过、4 失败、110 个未选入；退出 101，均复现预期差异 | pre-fix/red.log、red.exit |
| cargo test --locked --offline --lib -- --test-threads=1 | **114 通过、0 失败、0 忽略**，15.20 秒，退出 0 | final-serial.log / .exit |
| cargo test --locked --offline --workspace | **114 通过、0 失败、0 忽略**，1.94 秒，0 个文档测试，退出 0 | final-parallel.log / .exit |
| 工作区工具测试 | **16 通过、0 失败、0 跳过**，21.506 秒，退出 0 | workspace-tools.log / .exit |
| ProfileCache 稳定性 | 单项 100/100，超时 0；另 5 个测试连续 100 轮全部成功 | repeat-summary.json、repeat.jsonl、cache-suite-100.jsonl |
| 离线磁盘格式 | 新格式能恢复合法本地槽；旧混合来源缓存中保留已验证 HTTPS 披风。两者均为非权威结果 | migration.log、harness/cache-migration.rs |
| 本机 HTTP | 200/304、条件请求、no-cache/no-store、时间回拨、损坏及断流、Legacy 分槽、被拒 URI 回退通过 | final-serial.log；win-http.log、linux-http.log 为游戏实发请求 |
| 官方 SDK、HMOD | cargo horizon-mod check 的 host 与 wasm32-unknown-unknown 均通过；cargo horizon-mod build 成功 | sdk-final-check.log、sdk-final-build.log |
| 双平台 Native | 两个平台官方 native-build 退出 0，最终二进制均启动并进入世界 | windows-verify-native.log、final-linux-final-driver.log、两份 native-mods.json |
| 公开签名样本 | 2 个合法签名、4 次拒绝、两名不同 UUID 与不同皮肤像素；按 f1bb66f 包格式重放 | roster.log。公网安全服实时 roster 未测 |
| 工作区与历史 | Horizon / NCLR Native / NCLR WASM 分开暂存；历史包及 SDK 文件再校验 | workspace-audit.json、package-check.json |

并发运行的 Cargo 命令曾等待包缓存和构建目录锁；进程随后自行取得锁并以 0 结束，没有用例挂起。Linux 启动器创建实例的首个命令缺少 libxkbcommon-x11.so.0，补入已验证的本地运行库搜索路径后同一命令成功。首轮探针错误地要求所有第三方样本都先有公开 Mojang UUID；对名称型 LittleSkin、BlessingSkin 直接按用户名重跑。各站点失败与拒绝项保留在 Provider 报告。

## 游戏实测与画面

两个平台先进入本地测试世界，再分别加入 127.0.0.1:27161 的原版 26.3 服。每个多人场景由一个图形客户端和两个协议玩家组成。两次多人采样都是 3 人、0 次解码错误。场景配置依次包含无类型来源、返回空数组的 Mojang 测试端点、返回受限 Skin 与合法 Cape 的 ElyBy 测试端点以及 LocalSkin；逐项验证当前改动。远程混合响应和空数组均来自受控回环服务。测试后已正常停服，两个回环 HTTP 服务均关闭。

- Windows 的 12 个组合截图覆盖 64/128/256 × Classic/Slim × 第一人称左右手。Windows、Linux 的多人画面都拍到两名协议玩家同框、三行 Tab 以及聊天中 RED 和 GREEN 两个头像。
- Windows 在第三人称分别拍到紫红披风和青色条纹鞘翅，做了两个 Profile 的手持与放置头颅切换。两个旁观目标在诊断中具有不同 UUID；进入下界后读取 dimension，再验证返回主世界。Linux 有 256 Classic/Slim 的第一人称、正面、背面和披风截图。
- 独立的 Windows 会话将来源从空表切换至 LittleSkin；官方游戏实际加载 xfl03 的 Profile，放置头颅从金色外观变为灰白。游戏缓存所记 Skin、Cape 的 URL 与公网探针相同。截图视角显示头颅背面，不能证明正脸各纹素，也不能证明该玩家的披风上身。见 screenshots/win-multi-public-before.png、win-multi-public-after.png 和 verification/littleskin-game-profile.json。
- Windows 移除两个协议玩家，活动几何 3→1；清空列表后 1→0，3 次构建、3 次回收，活动容量 0。Linux 单人世界清空后活动模型、槽位和容量也都归零。

## 性能证据

Linux CPU 探针的 64 个复杂模型生成 4,096,000 个 Polygon，活动容量 393,216,000 B，分配器总可用块容量 394,782,720 B，累计生成 176.62 ms。轮转阶段 64 次构建、128 次命中；含后续快速切换总构建与回收各 85 次，最后活跃为 0。进程 RSS 峰值 395,284 KiB，结束 3,920 KiB。另有原始 72 面 × 三种遮罩组合全部通过。见 stress.csv、face.csv、model.log。

Windows 多人返回主世界时，全客户端渲染器已分配 220,337,904 B，预留 258,465,808 B。静态三人场景观测到 3 个活动模型、2,558,304 B 几何，以及 5 个纹理槽、0 个动画。Linux 单人 wait-ready 时全渲染器分配 299,397,188 B，预留 324,291,852 B。Linux 为软件 Vulkan。这里的读数没有用于估计 mod 独占显存或 64 人硬件 GPU 帧率。

安装使用交付 HMOD，精确引擎、构建 ID 和库摘要见平台报告。本版未进行正式账号换肤、整机断网、公开在线安全服、Linux 实体显卡或 macOS 测试。
