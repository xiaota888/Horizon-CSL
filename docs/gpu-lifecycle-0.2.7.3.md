# Horizon CSL 0.2.7.3 纹理与 GPU 资源生命周期

| 阶段 | 对象、所有者与清理路径 |
|---|---|
| 下载与解码 | `Resolver::resolve_for_render`、`profile/textures.rs` 管理共享 HTTP 和解码工作，按信任域去重。Worker 输出进入有界通道。过期隐藏缓存按各自容量、TTL 和模块关闭策略回收。 |
| 玩家引用 | `horizon/runtime.rs` 本轮将名单筛选和结果接收置于同一个 Runtime 锁内。离场移除记录，取消尚未开始的任务。已运行任务可完成共享工作，旧输出不会提交给新会话。其他玩家或缓存仍可持有同一内容的 Arc。 |
| CPU 图集上传 | `store_hd_skin` 调用宿主 `SkinSlots::place` 成功后才提交高清槽。别名和动画状态在槽重用时更新。Horizon 接收 RGBA Patch，由渲染端上传到共享图集矩形。独立 Skin、Cape、Elytra 沿同一宿主图集路径，所用纹理内容键不同。 |
| 替换、重载和清理 | Horizon `game/world/packs/mod.rs` 替换 GUI、遗忘宿主槽并清除旧 Patch。CSL 在 `flush_skin_slots` 的帧边界采用已生效图集修订号，清除旧槽状态及 CPU 合成缓存。组件退出和客户端断开通过 SDK 生命周期回调清理 Runtime、暂存索引和 CPU 合成缓存。仍存活的宿主图集继续由 Horizon 管理。 |
| 原生图集与 GPU | SDK 提供 `register_runtime_sprites` 与资源重载事件。当前接入没有逐 CSL 别名对应的独立 GPU 纹理，也没有取得宿主共享图集旧纹理在 Vulkan 完成队列上的释放通知或独立显存计数。 |

最多配置 17 个高清槽，矩形 RGBA 像素合计 17 MiB。该值只是槽面积折算，未包含宿主图集空隙、其他资源、纹理层级或驱动内存。CPU 大图缓存使用 64 MiB 预算，合成缓存最多 4 个条目。主机图集可以在玩家离场后保留已分配区域供重用。

| 实机专项 | Windows RTX 5070 Ti | Linux WSLg llvmpipe |
|---|---:|---:|
| 带资源包切换的额外离场重入 | 8 | 8 |
| 生命周期采样数 | 26 | 14 |
| 高清位占用、暂存条目峰值 | 4 / 4 | 4 / 4 |
| CPU 大图像素采样 | 4–10 MiB | 4–10 MiB |
| CPU 包合成缓存峰值 | 1 项、98,312 字节（含源） | 1 项、98,312 字节（含源） |
| 协议解码错误 | 0 | 0 |

两端采样显示每次图集切换时旧合成计数归零，稳定期重新填充。CPU 测试 `atlas_swap_releases_cpu_composites_without_waiting_for_another_cape` 通过 32 次图集交换验证最后一个 CSL 缓存引用释放。测试 `host_decline_does_not_commit_replacement_in_the_same_frame` 按固定顺序验证宿主拒绝、旧槽保留与换代清空。

**GPU 释放验收仍待完成。** 实机统计只能支持此负载下 CPU 数据和宿主槽占用有界。累计内存趋势的直接证据需要带时间戳的宿主图集创建、提交、完成和销毁跟踪，以及设备分配统计。
