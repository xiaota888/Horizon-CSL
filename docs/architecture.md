# 线程、资源与调用链

0.2.1 在此架构上增加显式 LoadResult/Change、完整 Property、会话 epoch、属性 revision、入队配置代次与请求 ticket。旧回答只有身份、配置代次和 ticket 全部匹配才可提交；玩家属性变化/离开/Respawn/Login 清理路径见 `security-0.2.1.md`。URL/DNS 校验与签名操作均在工作线程，不在 Native 包回调执行。

`update_remote_skins` 的原生 RETURN helper 在游戏所有者线程读取 UUID/名称/Textures 为不可变数据，调用非阻塞 `poll`。网络、配置读写和 PNG 解码仅在有界工作线程池执行。主线程接收已准备 RGBA 数据，调用原生 `again_skin` / `store_skin`，再更新对应玩家模型与 Remote.skins。

`horizon/runtime.rs` 持有全局运行期句柄：有界队列 64、玩家记录上限 512、每工作线程图像缓存 256。不保存 Game/Player/World/Inventory 指针。线程池由启动配置确定，关闭设置取消标志并释放接收端；没有在游戏线程 join/get 等待。

配置监视线程发布新的配置代次。工作线程只拿不可变快照；回答带代次，旧回答不会进入新业务。损坏重载保持旧配置。

`apply_packet` 的 HEAD helper 仅复制 PlayerInfoUpdate 中公开的 textures 属性，单条 64 KiB/总 512 条；Login 清理，PlayerInfoRemove 移除。原始 base64 在 worker 中解码，不在网络回调或头颅每帧渲染中解析。该快照与官方启动器账号凭据、会话认证文件无关。CustomSkinAPIPlus 的服务器地址来自真实 server_address/server_is_lan 快照，本地世界和 LAN 不传地址。

`profile/resolver.rs` 管理来源顺序、合并与 Profile 缓存；`provider.rs` 只解析协议；`network.rs` 负责超时、重试、取消检查和 HTTP 文件缓存；`texture/mod.rs` 负责受限 PNG 解码和像素处理。

纹理名称由处理后 RGBA 的 SHA-256 生成。相同内容共享名称；Horizon 自身 SkinSlots 决定驻留/淘汰，缺失后重新上传。不分配无法释放的独立 GPU 纹理。

Native Route helper 不属于普通 crate 模块，官方 launcher 将其编译进函数替换库。普通 cargo test 不能验证 helper 的类型、私有字段访问和链接；必须运行 native-build。
