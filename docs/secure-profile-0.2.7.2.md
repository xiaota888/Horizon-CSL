# Horizon CSL 0.2.7.2 Secure Profile 证据

SDK 对照 `horizon-protocol packets/play/player_info.rs` 的 ADD_PLAYER 和 `packets/login.rs::Property`。Horizon Remote 进入名册后由现有 Native hook 保留 Property 与签名，`server_profiles` 以服务器代次、UUID 与 revision 关联。Core 验证签名、UUID、URL 后才下载和解码。标准诊断仅输出属性、签名摘要与状态。

| 验证范围 | 实际结果 |
|---|---|
| 单账号正式现场 | Linux 最终 Native 在 127.0.0.1:27179 的原版 26.3 在线服通过。online-mode 和 enforce-secure-profile 均为 true，实时 ADD_PLAYER 指纹一致、签名验证成功、Skin 与 Cape 解码、Tab 显示签名皮肤 |
| 固定公开样本 | 两个独立 UUID 的 Mojang 签名有效，四个修改样本拒绝。协议重放覆盖加入、替换、退出、重入、维度和取消 |
| 双端图形客户端及两个测试玩家 | 回环三连接。测试玩家只用于渲染和状态，未声称为真实正版账号 |
| 公网真实远端玩家 | 待验。已向用户确认可授权且能核实强制模式的公网 26.3 测试服，当前没有地址，未加入无法核实配置的服务器 |

公网仍需同一目标版本、允许验证且能确认强制 Secure Profile 的服务器，远端至少不同名册 UUID 的可验证 Skin/Cape 与头像证据，及真实加入、离场、重入。