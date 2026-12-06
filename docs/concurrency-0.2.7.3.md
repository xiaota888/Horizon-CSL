# Horizon CSL 0.2.7.3 纹理并发排查

会话使用连接 epoch、名册修订、UUID 及 Profile 属性作为身份；配置生成和任务 ticket 则识别异步输出。玩家集合更新后，`poll_inner` 在同一锁内先淘汰旧身份，再读完成队列。游戏主线程串行回调内维护图集、别名和 Patch。

| 调度顺序 | 证据 | 仍缺的证据 |
|---|---|---|
| 下载进行中 → 离场 → 图集应用 → 放行旧响应 → UUID 重入 | 双端回环 HTTP 延迟门闩；确实收到 200；已观测到同 UUID 新纹理、未见旧纹理指纹应用。每端另有八轮离场重入与资源包切换。 | 游戏诊断定位到事件顺序，未证明同一渲染帧。 |
| 已解码 → 工作线程门闩 → 离场和同 UUID 重入 → 旧 Worker 输出 | `leave_rejoin_discards_completed_worker_payload_and_skips_queued_work`，同步通道控制先后顺序，Weak 引用证明测试输出被丢弃；旧 ticket 被拒、新 ticket 被接受。 | 解码库执行中的中断能力。 |
| 任务排队 → 会话淘汰 → Worker 取任务 | 同一测试通过真实 Job 调用，取消后闭包未执行。 | 已发出的共享 HTTP 仍可能服务其他请求。 |
| 上一帧仍用旧区域 → 宿主拒绝新上传 → 图集修订变化 | `host_decline_does_not_commit_replacement_in_the_same_frame`，模拟驱动上传之前的宿主槽拒绝，旧所有权保留；新代次空置。 | 无渲染队列 GPU fence 数据。 |
| 槽重复使用 → 新纹理可见 | `reused_slot_never_inherits_the_previous_owners_composite`，旧版断言失败，修复后两端通过。 | 未注入真实 GPU 提交与离场的重叠顺序。 |

取消覆盖未启动任务及不再发布的 Worker 结果。在途共享 HTTP、图片库解码和已提交的 GPU 上传按底层路径结束；已开始提交的 CPU Patch 由宿主管理。仍需通过宿主逐帧事件注入验证 HTTP 完成、解码、GPU 上传、图集交换和离场出现在同一帧的各个排列。
