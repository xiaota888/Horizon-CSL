# Secure Profile 验收

在隔离原版 Minecraft 26.3 服启用 `online-mode=true` 和 `enforce-secure-profile=true`，只监听 Windows 回环 127.0.0.1:27183。Linux 经本机回环转发连接同一服务。两个平台先后使用现有同一正式账号。

| 证据 | 结果 |
|---|---|
| Windows `native-f1bb66f-af3a6ca9fb55` | 通过官方认证和真实 ADD_PLAYER，签名验证、关联资料和 URL、Skin/Cape 下载解码、签名 Tab 均有诊断；单连接协议解码错误 0。 |
| Linux `native-f1bb66f-819fbc90c939` | 同一标准通过；单连接协议解码错误 0。 |
| 固定公开签名样本与包编码 | 两个不同 UUID 的有效 RSA/SHA-1 样本，四类无效输入拒绝；固定证据见 `roster.log`。 |
| 回环多人 | 两名协议测试玩家用于渲染、名册和重入回归。 |
| 公网远端玩家 | 本轮无获准且可核实强制 Secure Profile 的 26.3 测试服。仍需记录同一真实会话的多名远端 ADD_PLAYER、签名、UUID、皮肤、披风和离场更新。 |

`secure-profile` 验证记录保留签名 Property 的哈希和核验结果，截图及运行诊断保留在交付证据中。
