# Horizon CSL 0.2.6.5 验收记录

基线源码包 SHA-256 为 `8f96040012f8a388099e3d5df11d5a0a56e8dcf1cb5b9b47dace3b66ede8d44a`，开发前与 C 盘权威源码逐项比较 117 个文件。改动 Rust 文件为 `src/horizon/hd_face.rs`、`hd_face_tests.rs`、`geometry_masks.rs`、`skin_geometry.rs`、`src/mixins/hd_geometry.rs`、`hd_first_arm.rs`、`src/network.rs` 和 `build-targets/geometry_probe.rs`。另外更新 Cargo 版本及锁文件、模组清单、两份 README 和本版报告。网络改动保留 compat.4 用户代理产生的合法 HTTP 缓存读取路径；依赖集合沿用基线。

| 验证 | 实际执行与结果 |
|---|---|
| Rust 库 | `cargo test --lib --locked --offline -- --test-threads=1`，91 通过、0 失败、0 忽略。新增逐纹素几何对照和缓存键回归 |
| Cargo workspace | `cargo test --workspace --locked --offline`，91 通过、0 失败、0 忽略，文档测试 0 项；包含同一组库测试 |
| 工作区工具 | Python unittest 16 通过、0 失败、0 跳过。覆盖 staging、隔离与历史保护 |
| 26.3 实际模型输入 | 基础右臂横向跨度 Classic 4、Slim 3。两种模型各 36 个外层面，其中合计 40 面边长超过 32 纹素。空、全满和棋盘共 216 组通过面积、顶面数、侧壁数及侧壁 UV 检查 |
| HTTP / 缓存 | 本机夹具覆盖 200、304、HTTP 200 HTML、旧无效缓存恢复、后续 Provider 补齐、失败保持、签名/UUID/URL 拒绝。默认 OptiFine 的 Notch 公开端点真实返回 64×32 披风和一条 ProfileCache 记录 |
| 签名协议 | 两份归档的公开 Mojang Profile 经 f1bb66f 编解码、RSA/SHA-1 和纹理处理，2 份通过、4 个变体被拒，不同玩家像素不同。输入签名来自已保存样本；本轮没有登录公网在线服 |
| SDK / Native / HMOD | 官方 SDK host 和 wasm 检查、Windows 和 Linux Native 链接、HMOD 打包。构建标识和库摘要见平台报告，逐条校验见 verification/package-check.json |
| Windows 游戏 | 最终构建使用原 sandbox/launcher 账号环境加入本机原版 26.3，Vulkan。一个正式账号客户端与两个协议测试玩家同场。最终官方 play 正常退出，退出码 0 |

### 最终候选画面

下列文件均在交付目录 screenshots/。客户端加载 `0.2.6+compat.5`，两位协议玩家使用本机离线 UUID；正式签名验证另有独立的协议层证据。

| 场景 | 操作和证据 |
|---|---|
| Slim | 打开 threeDSkinLayers，加载带非对称透明图案的 256×256 Slim 皮肤。第一人称右袖口与第三人称外层使用同一模型缓存树。见 final-sleeve.png、final-slim.png。左臂有模型检查，未单独截取左手第一人称 |
| Cape / Elytra | 清空胸甲槽观察玫红、黄色披风，再装备鞘翅观察青色、紫条独立纹理。见 final-cape.png、final-elytra.png |
| 玩家头颅 | forceUpdateSkull 开启，方块位置、手持槽位不变，依次写入 Notch 和 jeb_ 的 minecraft:profile。红色头颅替换为绿色，见 final-head-before.png、final-head-after.png |
| 多人 Tab / 清理 | 三种皮肤、移除一名协议玩家、同 UUID 重入，最后仅更改该玩家的测试资源并触发更新。见 final-tab、final-remove、final-rejoin、final-refresh 四张截图。最终日志记录 4 次加入、1 次移除、18 次 Tab 变化，含空键清理和新键 |
| 旁观和维度 | 依次旁观两名不同实体，见 final-spectate-notch.png、final-spectate-jeb.png。实际往返下界与主世界，维度状态见 dimensions.json。诊断记录代次变化、清理和重建 |

### 开发中发现的问题

f1bb66f 第一人称原本取静态 player_arm，单改第三人称模型不会修复第一人称袖子。在宿主 arm 事件及其取消判断之后、原绘制调用之前使用可取消的 BEFORE_CALL，保留原有姿势；缺少几何或实际图集尺寸不匹配时回退宿主。最先试用的 helper 形式被官方 Native 编译器拒绝，最终两个平台的 Native 与 Windows 实机均使用修正后的代码。

首次新增几何测试的顶点维数写错，在编译时发现并修正。一轮复跑停在 non_authoritative_profile_cannot_replace_complete_disk_profile，调查时测试线程等待 join、夹具工作线程阻塞于 TCP accept。保留中断日志 lib-release.log。相同二进制单测独立复跑三次、完整串行和并行各一次均通过。此次少收到预期请求的具体原因没有复现，夹具仍存在无界 accept 的测试风险。

本轮没有逐项重做 64、128 路径的游戏画面对比、创造栏所有物品视图、跨服务器切换、透明动画逐帧视觉、公网多人在线服或 Linux 图形测试。正式账号换肤和整机断网均未执行。
