# 0.2.2 安全审查补充

基于现有 0.2.1，保留其签名、逐主机信任、逐跳重定向、DNS 地址检查和固定连接机制。没有增加皮肤上传、服务端插件或专用握手。

## GameProfile 失败与回退

原 `runtime::load_inner` 对 `server_property` 使用 `?`，签名/URL/公钥获取失败直接终止整个查询。现在将验证结果送入 `Resolver::resolve_server_result`，在 loadlist 的 GameProfile 位置作为来源结果处理；按照原配置顺序继续其他来源。原签名验证实现没有放宽。

- 验证成功时原优先级与纹理用途保持；无效签名、公钥无法验证、UUID/JSON 错误、不可信 URL 都不得使用属性内容。
- 后续可信来源成功：应用其纹理。已遇失败时结果 `authoritative=false`，缺失槽位是 Keep，不误作 Clear。
- 所有来源都没有纹理且遇到失败：保留优先级最高的失败类型。网络/IO/公钥服务明确 404 属于 NetworkFailure；签名/结构/信任拒绝属于 ProfileFailure。
- 只有全部已查询来源都确认没有纹理才返回 NoTextures。
- 验证失败时不读写 Profile 内存/磁盘缓存，避免上一成功 Profile 或部分来源结果绕过新属性验证。原始 Property、signature、身份 revision/epoch 和任务票据检查不变。
- 同一身份失败时保留最后有效纹理；新身份/新属性仍先失效旧绑定。该规则与跨玩家、跨服务器复用旧 Profile 不同。
- 首个失败有意保留，低优先级网络错误不会掩盖高优先级的签名拒绝。配置顺序及 forceLoadAllTextures 的停止条件不变。

0.2.2 的网络 User-Agent 带新版本号。增加读取 0.2.1 缓存键的路径，必须匹配当前序列化信任策略与 Provider/ServerTexture 用途；旧文件不删除。0.2.0 旧格式兼容路径仍在当前 URL 策略验证之后。新版本没有放宽缓存或 HTTP 权限。

## IPv6 与 IANA 注册表

于 2026-12-04 直接获取官方 CSV：
https://www.iana.org/assignments/iana-ipv6-special-registry/iana-ipv6-special-registry-1.csv

新增拒绝 RFC 9637 的 `3fff::/20`（`3fff:0000::` 至 `3fff:0fff:ffff:ffff:ffff:ffff:ffff:ffff`），包括首尾边界。测试覆盖紧邻的 `3fff:1000::`，避免错误拒绝整个 /16。

既有规则仅默认接受 2000::/3 内的普通单播，并排除 2002::/16、2001::/23 与 2001:db8::/32。因此 CSV 中的未指定、回环、映射、NAT64、本地转换、丢弃、Dummy、SRv6、ULA、链路本地地址均被拒绝。

该策略有意比 IANA 的 Globally Reachable 更严格：2001::/23 中某些全球可达的 anycast/AMT/AS112/ORCHIDv2/DETs 子项，以及 64:ff9b::/96 仍默认拒绝。本轮不放宽转换和协议专用段；2620:4f:8000::/48 仍可通过。`public_ip=true` 只表示通过地址过滤，不表示目标可路由或免除域名/端口/签名检查。非公网访问仍需用户对精确 host/port 显式授权。

## Revision

HEAD 保存进入时最终表，RETURN 比较本轮最终表；vanilla 的临时清空或递增不能造成额外变更。增加 HEAD→RETURN、乱序等价 map、Set/Remove/重新加入、失败 Keep、计数溢出和 snapshot 消费测试，没有修改生产 revision 算法，也没有把已排除的双重递增疑虑列作缺陷。
