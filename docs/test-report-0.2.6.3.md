# 0.2.6.3 验证记录

## 收尾修订 R2

本轮结论为 **B，部分通过**。Rust 84 通过，工作区 16 通过，均为 0 失败、0 跳过。Cargo 检查、SDK host/wasm、官方 HMOD 打包及 Windows/Linux Native 构建均完成。下方原候选记录仅适用于各自的构建。

Tab 的提交点逐 UUID 比较入口快照和最终表。一帧内宿主已删除的条目仍发出一次清除事件，同一回调中多个 UUID 分别记录。重复增删及临时重写后的相同结果不会再发事件。另有协议夹具覆盖 ADD、替换、REMOVE、重入、维度、登录及取消。游戏场次中的重复事件频率待测。

R1 的 DNS 测试先触发主机信任拒绝，83 通过、1 失败。R2 只将保留的测试主机列入夹具的 HTTPS Provider 列表后，全套通过。本机 TCP 故障测试覆盖 500、503、重试恢复、部分响应、超时及缓存回退。公开 Mojang 样本经协议夹具验证，两位 UUID 各有不同的 URL 和像素，2 个有效签名通过，4 个异常样本被拒。

Windows 实例 CSL0263Verify 使用 native-f1bb66f-cbee35db1578。桌面启动器显示 Microsoft 账号已登录。隔离实例的官方 Play 在用户报告登录后再次返回退出码 1，提示需要拥有 Java 版的账号。该次没有生成游戏控制端点或 CSL 场景 JSONL，未取得实体、披风和 Tab 截图。Linux native-f1bb66f-257a7748b01e 完成编译、链接和 ELF 校验，游戏加载待验。正式账号换肤、整机断网和第二个正版账号本轮不纳入验收范围，暂不执行。

## 原候选构建记录

2026-12-04，开发快照。起点为 0.2.6.2 源码 ZIP，232,069 字节，101 项，SHA-256 为 775af069029ece508ffffed4c01fb21eea96972ddf958029825841839219874a。修改前对照 C 盘权威源码与三份旧 staging。历史包与本轮构建证据分开归档。

| 测试 | 结果 | 证据范围 |
|---|---|---|
| Rust 自动化 | 80 通过，0 失败，0 忽略 | cargo test --lib --locked --offline；保留原有 77 项，新增峰值/重置、实际竞争/锁中毒和 Tab 最终状态 |
| 工作区 | 16 通过，0 失败，0 错误，0 跳过 | Python unittest；含版本目录、构建隔离、篡改、刷新回滚、历史交付保护 |
| SDK | host、wasm 通过；官方打包成功 | cargo horizon-mod check、cargo horizon-mod build；检查两个目标各自完成行及实际包内容 |
| Windows Native | 最终构建 6dd121ab9206 成功 | 原生 DLL 与最终包逐项比对见 package-verification.json |
| Linux Native | 最终构建 2ca9c1e43018 成功；游戏登录未完成 | ELF/依赖与 HMOD 对照，原始记录 linux-verify-final.log |
| 公网与协议夹具 | 已通过两份签名、四个拒绝，两个不同 UUID 和 RGBA | 当天公网获取正式签名资料；本机用真实 f1bb66f PlayerInfoUpdate/Remove 编解码进行加入、替换、移除、重入、换维度、登录清理和取消。模拟在线玩家数 2 |
| Provider | 部分通过 | 默认 Mojang 和 LittleSkin 均成功下载、解码 64×64，OptiFine 按名得到 64×32；其他逐站结果见 Provider 报告 |
| 缓存和恢复 | 针对本机故障已通过 | HTTP 200/304、缺失正文、原子改名故障、部分响应、服务中断再恢复、Profile 失效与回退、forceUpdateSkull。整机断网和正式账号换肤待人工验收 |
| 动画、高清和性能 | 单测及独立诊断进程通过 | atlas-probe-final.jsonl 三个实际回调线程窗口；12 槽及动画内存预算沿用上版，硬件上传耗时无测点 |
| Windows 先行实机 | 初版实例在正式账号世界加载；证据 pre-fix-session.json | 本轮实际包含 roster 签名校验及 skin/cape 解码。一次截取里 25,159 条中间 Tab 写入，25,170 次 atlas 回调因图集 revision 不符而跳过。无有效图集样本的窗口最大值记 null |
| 其他实机项目 | 待验 | 独立鞘翅、物品头颅、End、Linux GPU、正式公网服重连、真实硬件时序均未全量验收 |

**实机发现与修复**。Horizon 在一次 update_remote_skins 内会先重写 Remote.skins，CSL 随后恢复最终状态。旧诊断在恢复时逐次写事件，截取样本中同一玩家累计 25,159 条。最终构建复用 begin_revision 的既有快照，比较最终位置后再记录，未新增跨线程锁或玩家表。渲染和 skins_revision 的原有更新路径保持原语义。错误重现、修复后回归以及最终构建日志在交付目录 verification 下。

**验证条件**。生产 Rust 源、SDK 和上游输入来自本轮隔离 staging。详细命令、工作目录、工具版本、退出码及平台身份见平台报告、run-record.json 和原始日志。账号交互和整机断网步骤见安全说明。公开签名样本或仅收到 200 的结果不能证明游戏显示。

**最终场次交接状态**。最终实例 CSL0263Verify 已选中 6dd121ab9206；本机原版 26.3 服只监听 127.0.0.1:27147。服务端日志确认两个协议测试实体以 Notch、jeb_ 名称加入，并被定位到测试场景。该场次使用单独新配置，只保留未经改写的 LittleSkin 和 OptiFine 默认条目；连接观察客户端需要官方 Play 接受现有账号会话。记录时，最终构建的初始化、Tab 修复后实机事件频率、实体画面与重连仍待确认。
