# Horizon CSL 0.2.7.5 最终候选验证报告

基线为封存的 0.2.7.4，开发前核对 220 个源码文件和 335 项交付校验，并重放其 Review Pack。对外与目录版本为 0.2.7.5，Cargo、锁文件与 Horizon Manifest 使用合法 SemVer `0.2.7+compat.5`。交付对象通过 Native build ID 和源输入哈希识别。

| 项目 | 最终验证 |
|---|---|
| Windows 和 Linux Rust lib | 各 155 通过、0 失败、0 跳过 |
| Windows 和 Linux Workspace | 各 155 通过、0 失败、0 跳过 |
| Windows 和 Linux 工作区工具 | 各 16 通过、0 失败、0 跳过 |
| SDK / 官方 HMOD | Windows Host 与 WASM Cargo check；Linux 官方 SDK Host 与 WASM check，官方 HMOD 由 Linux 生成 |
| Windows Native 实机 | `native-f1bb66f-75ad99ce2ce0`，RTX 5070 Ti 硬件 Vulkan |
| Linux Native 实机 | `native-f1bb66f-63e64d02c4b4`，WSLg llvmpipe 软件 Vulkan |
| 多人场景与资源包 | 一个正式图形客户端和两个协议测试玩家。复测单人、跨维度、头颅、Tab、聊天、旁观、离场重入、服务器包覆盖和本地包反转。 |
| 高清 2048 场景 | 两个不同皮肤及披风、独立翼竞争。记录 64×64、64×32 兼容别名、归属精确换手、图集重载后空槽分配。 |
| 帧表 | 固定逐帧比较、双端游戏 RGBA、资源包覆盖、APNG 静态首图与 GIF 拒绝，以及混合内嵌翼帧边界。 |

本轮源码改动覆盖 2048 槽恢复、仍在使用的大图解码复用、对失效大图提交的防护、原生诊断及相应测试。普通尺寸档位、CPU 预算与既有安全限制保持。原版 Provider 顺序、配置语义和 Native 运行依赖保持。Windows 与 Linux 的官方 Native 输入和 HMOD 按 71 个文件逐项比对。Workspace 重跑了同一 Rust 库用例，155 的计数不与 Rust lib 相加。

两端均启动单人世界并进入回环多人服。普通两端回归各保留 35 张场景截图，整套交付含 89 张 1280×720 PNG，以及同场景的 JSON/JSONL 和运行输出。Windows 使用 NVIDIA 616.92 驱动进行硬件 Vulkan 验证，Linux 使用 Mesa 25.2.8 llvmpipe 软件 Vulkan。两端服务器资源包覆盖测试均成功，重载与离场压力回归各 8 轮。最终运行实例在本机强制 Secure Profile 下分别验证了同一正式账号的签名、Skin、Cape 和 Tab。两端单连接签名场景的协议解码错误均为 0。

基线 Windows 实测复现槽空闲后旧别名未提升。首次 Windows 修复版复测暴露重复解码会短暂耗尽 CPU 大图预算，保留红测和实机记录。中间 Linux 争用实例发现测试世界遗留的 SkinBot0 头颅仍在合法引用共享皮肤。夹具清理该头颅和观察者持有的测试头颅后，两端最终争用场景均通过。早期 Linux 并发场景因 Socket 使用了不同的日志前缀而超时，修正后通过。Linux 单人场景首次缺少隔离实例配置文件夹，场景数据就位后通过。中间 SDK 产物曾与 Native 输入不同，交付 HMOD 使用对应最终源码重建。

静态对照的首轮调用缺少独立 Rust 探针，可执行文件构建后重新运行 6 组测试。失败日志和成功的逐像素数据均保留。历史交付物复核覆盖 3,013 个文件，目标隔离审计覆盖 Horizon、NCLR Native 和 NCLR WASM。

## RC 评估

材料可交独立审查。当前建议保留 RC 前状态。GPU 图集实际销毁、设备提交完成和严格同真实渲染帧的各类交错仍缺直接证据。公网强制 Secure Profile 多玩家名册缺可核实测试环境，部分 Provider 无合规纹理样本。资源包动画翼动态混合、APNG/GIF 播放、混合内嵌翼逐帧回退、JVM Loader 执行，以及超过 2048 的原尺寸仍属于已知边界。软件 Vulkan 与硬件 Vulkan 分别记录。
