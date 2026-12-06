# 0.2.6.3 安全与人工验收

正式构建延用完整 textures 属性和签名、UUID 匹配、公钥 RSA/SHA-1 校验、HTTPS 优先、精确主机授权、公网地址过滤、DNS 固定连接及逐跳重定向检查。两个公开 Mojang Profile 在本轮重新下载并通过校验；修改签名、资料、UUID 和不可信 URL 四项被拒绝。两份样本用于协议夹具，样本所有者没有参加登录。HTTP 200 的 TLauncher 资料所指向的未授权明文纹理仍被拒绝。

**正式换肤**。在允许测试的 online-mode、enforce-secure-profile 服务上，以自己的正式账号入服并记录时间、Tab、第一/第三人称截图。用 Minecraft 官方账户页面自行换肤，记下提交时间。保持缓存，记录在线期间是否收到新的 ADD_PLAYER。正常退出并重连，再采一组画面和诊断。用 session_evidence.py 比较同一 UUID 的 epoch、revision、property_sha256、signature_sha256、profile_checked、signed_texture_decoded 和最终 Tab 位置。分别报告服务端有无新属性、验证结果、像素及显示变化。旧属性一直未变时，应记录上游未刷新。验收只需要一个账号。

**整机断网**。选择获准测试、非本机回环的服务器，先记录连接、纹理和缓存，然后由操作者短时手动断开网络。恢复连接前后各记录一次错误、重试、资源与画面；重连后重复对照 Profile 和缓存。回环服可能在外网断开时仍在线，不能证明远端重连。当前自动化覆盖本地 HTTP 故障与恢复。正式改肤、整机断网和公网在线服的完整重连均待人工验证。

在 PowerShell 中可运行 python build-targets/session_evidence.py <诊断文件>。该脚本仅读取显式指定的 CSL JSONL，输出摘要、计数、状态转换和残缺行数。保存各阶段独立截图，观察稳定后再采集；不要共享启动器目录、认证文件或控制套接字。
