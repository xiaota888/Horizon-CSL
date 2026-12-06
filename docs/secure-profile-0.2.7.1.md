# Horizon CSL 0.2.7.1 Secure Profile 远端验证

| 验证层次 | 实际结果 |
|---|---|
| 正式账号现场签名 | 最终 Linux Native 加入回环原版 Minecraft 26.3。服务端同时启用 `online-mode=true` 和 `enforce-secure-profile=true`。名册 ADD_PLAYER 的 Property 和签名 SHA-256 指纹与实际验证输入一致，解析 Skin/Cape，Tab 使用签名皮肤 |
| 固定公开样本重放 | 两个不同 UUID 的 Mojang 公开签名样本通过 RSA/SHA-1，并解码不同 Skin。四个变更样本被拒绝。远端协议重放验证加入、替换、移除、重新加入、维度、登录和取消 |
| 缺失签名、错误签名、错误 UUID、错误 URL | 安全单元测试与固定重放分别执行。服务端 URL 不继承 Provider 授信 |
| 公网强制 Secure Profile 多名真实远端玩家 | 未验证。本轮没有已知可使用且能核实 `enforce-secure-profile=true` 的公网 26.3 测试服务器。两名回环协议测试玩家只用于渲染、头像及状态回归 |

`verification/online-signature-evidence.json` 和 `screenshots/linux-secure-tab.png` 是单账号现场证据。 `verification/roster.log` 是固定样本重放，两项分别归档。