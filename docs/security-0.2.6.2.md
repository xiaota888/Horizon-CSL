# 0.2.6.2 诊断与安全边界

诊断默认关闭。为隔离实例设置 `HORIZON_CSL_DIAGNOSTICS` 为尚不存在的绝对 JSONL 路径，可采集 `login`、`roster_add`、`profile_checked`、`signed_texture_decoded`、`tab_skin_changed`、`roster_remove` 和 `disconnect`。再启动时用新文件。文件由独立写入线程产生，队列最多 256 条。队列繁忙时丢弃诊断记录并计数，原生回调继续执行。

`roster_add` 报告 `PlayerInfoUpdate` 动作位、玩家名称、UUID、会话、revision 和原始 `textures` 与 `signature` 字符串的 SHA‑256。`profile_checked` 报告 Resolver 的判定，只有签名、UUID 与纹理 URL 校验都成功才标记 `verified`。纹理解码和 Tab 应用进一步提供关联事件。诊断文件含玩家名称和 UUID，适合留在测试工作区。原始 Base64、签名内容、完整纹理 URL、账号口令和会话令牌不写入诊断文件。

Horizon 重建 Tab 状态时，CSL 可能为相同皮肤再次写入 `tab_skin_changed`。本轮交付证据按同一会话、Profile 代次、纹理槽和判定去除重复，原始 JSONL 留在隔离实例。采样结果应按状态变化解读。

客户端正式断开时使用 f1bb66f SDK 的 `client_disconnecting` Hook 清理会话记录、撤下动画与取消后台请求。旧票据或代次的结果不能覆盖新玩家身份。显式 HTTP 授权、证书验证、公网 DNS 固定连接、重定向逐跳校验和签名校验仍使用同一策略。

[当前实测状态](test-report-0.2.6.2.md)
