# Horizon CSL 0.2.6.8 验收记录

0.2.6.7 源码包 SHA-256 为 `d223aa63eccd2cb4e87f478d472e122b6658f57b0f2045d3307b506829b31437`。修改前比对 C 盘 139 个源码包条目。Rust 实现修改在 `src/config/mod.rs`、`src/profile/resolver.rs`、`src/horizon/runtime.rs`、`src/network.rs`。新增用例在 `src/test_suite/config_tests.rs`、`src/test_suite/resolver_tests.rs` 和 `src/horizon/runtime_regression_tests.rs`。版本清单、Cargo.lock、README 和审计文档的逐文件差异见 review-pack 的 changes.patch。

| 验证 | 最终结果 | 可核验文件（交付目录 verification） |
|---|---|---|
| cargo test --locked --offline --lib -- --test-threads=1 | 110 通过，失败、忽略均 0，退出 0 | final-serial.log / .exit |
| cargo test --locked --offline --workspace | 110 通过，失败、忽略均 0；0 个 doctest，退出 0 | final-parallel.log / .exit |
| 工作区 Python 工具测试 | 16 通过，失败、跳过均 0，退出 0 | workspace-tools.log / .exit |
| ProfileCache | 原用例 100/100，未超时；另 5 个缓存测试 × 100 轮全部通过 | repeat-summary.json、repeat.jsonl、cache-suite-100.jsonl |
| 本机网络 | HTTP 200/304、协商缓存、离线、无效 PNG、写入失败、受限目标回退通过 | final-serial.log 中 network_tests、resolver_tests |
| 官方 SDK 与打包 | cargo horizon-mod check，两次目标检查完成；cargo horizon-mod build 退出 0 | sdk-final-check.log、sdk-final-build.log |
| Native | Windows、Linux 均成功，游戏诊断均报告 0.2.6+compat.8 | 两份 native-mods.json、windows-verify-native.log、final-linux-final-driver.log |
| 公网 Provider | Mojang Skin 与 OptiFine Cape 下载并解码。其他逐项见 Provider 报告 | provider.log |
| 公开签名样本 | 两个合法签名、四种拒绝、不同 UUID 与皮肤，覆盖加入/替换/移除/重入等 | roster.log；属于协议重放 |
| 模型轮转 | 1、16、24、25、32、64 个复杂模型通过；全部退场后活动容量为 0 | stress.csv、face.csv、model.log |
| 包一致性 | 校验包内路径、所有条目与权威源码、Native 清单归一化摘要、PE/ELF 哈希及可回放完整源码补丁 | package-check.json、workspace-audit.json、review-pack 的 changes.json |

**修复证据**　已有配置缺列表、同名缺项及无名条目、ExtraList 大小写、Legacy 分槽失败、本地 Wynntils 共五项最初全部失败（退出 101）。随后头颅专测在未修复实现上出现 109 通过、1 失败（退出 101）。六项修复后均在最终完整测试中通过。一次重复测试驱动读取 Cargo 输出过早关闭管道，退出 101；修正驱动后完整重跑，100 轮的逐轮状态均已留存。上述修复前记录在 verification/pre-fix。

## 游戏证据

每张 PNG 都来自当前最终构建的官方截图接口，分辨率 1280×720。Windows 和 Linux 分别进入监听 127.0.0.1:27159 的原版 26.3 隔离服；每场由一个图形客户端与两个协议测试玩家组成。两个平台的 wait-ready 均记录 3 个名字、0 次协议解码错误。该服务器验收完成后已正常停止。

- Windows 的 `on-尺寸-模型-手.png` 共 12 张，覆盖 64、128、256 和 Classic/Slim 左右手。分别可见左右臂配色，`on-captures.jsonl` 关联纹理键。另存有主手工具及副手盾牌操作后的画面，未据此验收所有手持物品的模型。
- `win-multi-players/tab/cape/elytra` 拍到两名不同皮肤的协议玩家、三行头像、紫红披风和青色条纹鞘翅。放置与手持头颅先用普通配置，再热载仅披风首源；两组 `*-head-SkinBot0/1.png` 均由红切绿。旁观日志有两个不同实体和 UUID；下界截图拍到加载过渡，随后 state 为 minecraft:the_nether、playing，返程 wait-ready 为 overworld。
- Linux 的 `linux-final-{slim,classic}-{first,back,front}.png` 记录 256 皮肤、双模型和背面披风。多人 Tab 截图显示三行头像，另有三个不同的皮肤键。Linux 多人普通视角未框入两个远端实体，故不据该图验收其同框外观。Linux 使用 WSLg 的 llvmpipe 软件 Vulkan。
- Windows 另开最终实例进行移除测试。两名协议玩家离开后，再清空本轮测试配置，诊断活动模型依次为 3、1、0；末次容量 0、3 次构建、3 次回收、419 次命中。Linux 清空配置后容量和活动纹理归零，2 次构建、2 次回收。未做系统整机断网或正式账号换肤。

## 资源指标

| 环境 | 条件 | 实测 |
|---|---|---|
| Linux CPU 探针 | 64 个 256 棋盘模型，128 命中、64 次初建 | 4,096,000 个 Polygon，活动 Vec 容量 393,216,000 B，分配器可用块合计 394,782,720 B；累计构建 216.03 ms；RSS 从 2,304 KiB 到 387,840 KiB，结束 3,956 KiB，峰值 395,320 KiB |
| 同一探针 | 64 个活跃模型再释放并快速轮换 | 轮转命中率 128/(128+64) = 66.7%；含后续轮换共构建 85、回收 85，活动容量为 0。RSS 受分配器影响 |
| CPU 单面 | 48×48 棋盘；32×48 连续轮廓 | 1,152 顶面 + 4,608 侧墙，容量 552,960 B，中位 25,668 ns；连续轮廓为 10 + 120、12,480 B、2,441 ns |
| Windows 三人实机 | RTX 5070 Ti，1280×720 | 一次窗口采到 3 个活动模型、2,558,304 B 几何容量、5 个活动纹理、0 个动画。返回主世界时整机渲染器分配 220,337,856 B，预留 258,465,808 B |
| Linux 实机 | llvmpipe 单人 | wait-ready 渲染器分配 265,842,752 B、预留 286,543,112 B；清空后 CSL 活动几何容量 0 |

GPU 字节数是 Horizon 渲染器进程级采样，不能分摊为 mod 独占显存。静态夹具的活动动画为零。64 模型的时间和内存来自 CPU 探针，不代表 64 名真人在线或硬件 GPU 帧时间。公开安全服务器实时签名、其余第三方有效账号样本、Linux 独显和 macOS 仍待验证。
