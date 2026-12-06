# Horizon CSL 0.2.4 Profile 安全说明

## 服务端组件边界

独立 Horizon 补丁只在 `item_sync.rs` 与 `lan/guest.rs` 中处理 f1bb66f 的保存结构和出站组件映射。`Component::Profile` 的既有 26.3 codec 负责网络序列化，保留名称、UUID、Property 名称和值、可选 signature 以及 `PlayerSkin.Patch`。保存态中协议没有表示方式的 NBT 字段仍保留在保存层。必需字段类型错误或违反 codec 边界的 Profile 整体跳过，其他物品组件继续同步。签名原样透传，客户端决定其可信性。

## UUID-only 请求及结果隔离

1. 先取有效 roster 纹理，再复用同会话 Profile 快照。只有未知 RFC 4122 v4 UUID 进入公网查询候选，UUID 版本仅用于筛选，所有权仍以官方服务响应和签名确认。已知离线 UUID 可以在本服解析。陌生 v3 或 nil 直接使用默认头颅。
2. 请求固定使用 HTTPS `sessionserver.mojang.com` 和 `unsigned=false`，核对返回 UUID 并限制 Profile 大小。Sessionserver 的公开响应存在独立的 HTTP 缓存，响应中的纹理需经验签和 URL 策略进入正常来源解析。没有有效签名的纹理不能获得已验签状态。
3. 使用既有有界请求和结果队列，各 64 条。工作线程执行 HTTP 与解码，渲染只读已就绪结果、入队并应用结果。相同身份的 pending 请求合并，通过当前会话 epoch、配置代次、请求 ticket 过滤已过期结果。
4. 网络失败 30 秒、Profile 错误 120 秒、确认无皮肤 300 秒后允许重试。成功按配置时间刷新，至少 60 秒。继续执行已有内存缓存与磁盘清理规则。旧版磁盘响应只有经当前来源、用途与网络策略检查后才可能读取。

## 签名和网络约束

- 保留完整 textures Property。对有签名属性以 Mojang `profilePropertyKeys` 做 RSA/SHA-1 验证，并在已知玩家身份时核对签名载荷 `profileId`。公钥服务异常、不可验证或签名无效均拒绝对应数据。UUID-only 官方响应若有 textures 属性则要求签名。
- HTTPS、域名信任、非公网 IP 拒绝、DNS 解析后的固定连接和逐跳重定向校验沿用 0.2.3。服务端纹理信任与用户配置的 Provider 信任分开。只有既有明确配置允许的域名可执行对应的例外。
- 网络、结构、签名或策略失败保持失败分类，可继续尝试允许的来源。逐槽位保留仍有效旧纹理，只有确认缺失才清理。当前会话失败状态和已验证来源缓存仍隔离。
- 运行日志标记已应用纹理来自 `roster`、`head` 或 `UUID-only` 路径，状态日志只需公开玩家 UUID。测试证据包含公开 Mojang Profile 和公钥夹具以及游戏内名称、截图和协议状态。安装包无需任何测试认证数据。

## 验证范围

固定样本覆盖合法签名、修改签名、修改已签名 value、错误 UUID 及无效或不可信 URL。Mock 覆盖公钥不可用、错误 Profile 和安全回退。原版在线专用服仅有一个正式账号实际认证并验签，离线三客户端验证与其独立。Mojang 公网的 UUID-only 解析、签名与纹理路径已实测。公开在线游戏服务器、多正式账号同时登录、真实恶意 DNS 和公钥服务实际停机仍待验证。详见 [测试报告](test-report-0.2.4.md)。
