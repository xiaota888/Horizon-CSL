# Horizon CSL 0.2.3 Profile 安全

## 头颅数据流

物品栏同步的 `ContainerSetContent`、`ContainerSetSlot`、`SetPlayerInventory` 经过 `Game::to_stack` 与 `item_sync::from_network`。f1bb66f 的 `item_sync::profile_tag` 将 name、四整数 UUID、原始属性值与可选签名放入 NBT。客户端保存 `StackData::other("minecraft:profile")`，`item_render::stack_view` 将其写入 JSON patch，再由 `SpecialKind::PlayerHead` 取出绘制。若特殊渲染层的参数为空但组件仍在，`resolve_item.rs` 从 StackData 恢复参数。分配仅发生在需要恢复的头颅层。

`item_head.rs` 把 SDK JSON 转为独立 Rust 模组可用的数据。每个绘制线程的组件解析缓存最多 128 项，解析输入最多 96 KiB。原始纹理签名保留原字节，错误签名字段、重复纹理 Property 和越界 UUID 被拒。没有嵌入属性时，可以从当前会话按 UUID 或唯一名称复用已验证有效的玩家皮肤，要求同一代配置及 Profile revision。UUID-only 动态 Profile 使用 Horizon 的异步 UUID 查询，返回的完整 Property 仍走 CSL 验证。显式资源包皮肤由 Horizon 的 `patch_skin` 处理，该入口验证资源标识并读取已加载的资源包。

物品及有 Profile 的放置头颅都使用同一个 `SpecialHost::player_skin` Hook。签名或网络失败时使用 CSL 可信来源或原版默认脸。旧的 Horizon 头颅下载路径只区分签名字段是否存在，因此 CSL 在此入口返回画面结果，避免把未经验证的原始属性再次交给它。头颅请求通过现有有界工作队列，嵌入属性和签名属于缓存身份，图集仍由 Horizon 管理。

有显式 UUID 的属性要求与 payload 内的 UUID 一致。缺少 UUID 的静态物品可以只提供可信纹理属性，仍须通过签名与 URL 检查，且不会写入连接玩家的 Profile 缓存槽位。缺少名称的静态头颅只可查询 GameProfile，无须为虚构用户名调用外部皮肤站。

## 签名、网络与故障

签名使用 f1bb66f 的 `RsaPublicKey::verify(SignatureHash::Sha1)`。生产公钥来自固定的 Minecraft Services HTTPS 端点。测试可在公钥读取边界传入受控故障，生产配置没有公钥 URL 替换项。私网、DNS 固定、协议、端口和逐跳重定向的判断继续由原有策略执行。0.2.2、0.2.1 HTTP 缓存继续按原信任策略和请求用途键查找。

固定 Mojang 样本的真实签名、篡改签名和篡改 payload 用同一 SDK RSA 实现验证。正式公网样本通过生产 Resolver 在禁用缓存时获取公钥并通过签名、域名、下载及 PNG 解码。独立本地游戏观察涵盖坏签名、坏结构、不可信 URL、HTTP 503 与端点停止。公网公钥服务故障由可控注入覆盖。

## Tab 作用范围

Horizon 的 `remote_tab_players` 返回玩家、用于头像布局的 online_mode 副本、倒置头像名单。Native RETURN Hook 只将这份绘制视图的头像开关设为 true。各既有调用方中，只有 Tab 布局读取该布尔值。真实连接认证保存在 Remote 自身，继续由登录包决定。皮肤仍来自 Remote.skins，经 `face_skin` 检查图集驻留，并使用原版默认头像。头像和玩家模型复用同 UUID 的皮肤结果，移除及换服由游戏名单和现有 CSL epoch/revision 管理。
