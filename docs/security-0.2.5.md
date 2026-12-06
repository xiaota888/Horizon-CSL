# 0.2.5 安全说明

GameProfile 保留原始 `textures` Property 和可选 signature。RSA/SHA-1、UUID 验证、受信域名、非公网 IP 过滤、固定 DNS 连接、HTTPS 降级阻断和逐跳重定向校验沿用 0.2.4。新版 Profile 类型放在纯 Rust `profile.rs`，网络入口、玩家包和头颅继续通过同一验证过程。

- ProfileCache 仅写入来源解析结果具有权威性、服务器输入可缓存且缓存启用的记录。HTTP 503 等失败给出的部分 Profile 能用于当前会话，历史完整缓存仍保留。确认全部来源均无资料时移除旧记录。
- Profile 和 HTTP 使用同目录的独立临时文件，完整写入并同步后原子替换。保存报错记入诊断，已读完的 HTTP 200 或有效 304 仍可使用。网络失败、取消、无本地内容的 304 和信任失败各按自己的错误流程处理。
- Cache-Control 保留大小写不敏感、引号、多个 header 和 ETag/Last-Modified。`no-store` 清除同请求旧缓存且不保存响应。`no-cache` 强制每次验证，`must-revalidate` 在过期后限制离线复用。重复或非法 `max-age` 按过期处理，普通 stale 缓存仍允许离线回退。默认使用请求 TTL，最长 7 天，扣除合法 Age。Java CSL v15.1 还读取 Expires 和为默认 TTL 添加随机延迟，0.2.5 采用确定性的调用方 TTL。
- `enableCacheAutoClean` 只在启动时且未启用 `enableLocalProfileCache` 的情况下清理本模组拥有的 HTTP 缓存文件。Java 原有缓存及 Profile 目录继续保留。常驻容量保护独立生效。
- 默认 ElyBy 和 CloakPlus 地址仍按 Java v15.1，顺序和 JSON 均未改。HTTP 需要 `horizonSecurity.trustedHosts` 的逐域名显式 `allowHttp`。默认请求会被拒绝并在启动时给出来源提示。ElyBy 的同路径 HTTPS 探测得到 204，本轮缺少带已知有效皮肤的完整等价样本。CloakPlus 原 IP 的 HTTPS 连接超时。详见 [配置说明](configuration.md)。
- 高清上传仅接受 128 或 256 宽、固定比例的已处理 RGBA，资源有上限。GPU 失败或尺寸不符时保留既有 64 路径。NCLR WASM 元数据、SDK 和下载文件放在本轮独立环境。
