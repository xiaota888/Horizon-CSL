# 0.2.1 Profile 与网络安全边界

目标仍为 Horizon f1bb66f / Minecraft 26.3。本轮不增加上传、服务端插件或 CSL 专用握手。0.2.0 交付快照保留。

## 状态与代次

`LoadResult` 区分 Textures、NoTextures、NetworkFailure、ProfileFailure。每个纹理槽位 `Change::Set / Clear / Keep` 分别表示替换、确认不存在、保留。HTTP 404/410 与本地文件明确不存在属于无资源；连接失败、超时、取消、JSON/base64/PNG 错误不是清理指令。某来源失败后仍获得部分 Profile 时，尚不明确的槽位保留。下载/解码结果逐槽位提交：成功的皮肤仍更新，失败的披风保留；Ready.failures 分别记录 Network/Profile 错误，不把 Keep 误认无资源。

同一个 UUID 的名称、原始 Property（含 signature）、属性 revision、会话 epoch 或服务器地址变化都会创建新身份记录并先清理旧绑定。配置重载发布新代次、重新查询；同身份查询失败时保留有效画面。队列在入队时记录配置代次，回答携带唯一请求 ticket；代次/记录/ticket 不匹配的晚到结果丢弃，避免离开前的请求写回重新加入的玩家。`poll_players` 剔除离开的玩家；头颅记录独立，不作为实体翼缓存。

Login 清空属性表并递增 epoch；Respawn 切换世界代次，保留当前服务器的属性并更新 snapshot epoch；PlayerInfoRemove 移除 snapshot 与运行记录。属性表最多 512 个玩家，value 最多 64 KiB、signature 最多 8 KiB；超限的新属性明确失效，不继续沿用旧值。

玩家替换在原版更新函数之后执行，Clear 把 Mob 皮肤恢复到 UUID 对应的原版默认模型，清 cape 和独立翼，移除 Remote.skins 的旧 CSL 项。原版函数可能先临时恢复原版映射，再被 CSL 覆盖；HEAD/RETURN 比较调用前后最终映射，只有最终映射变化才递增 skins_revision 一次，避免每帧临时覆盖造成版本反复增加。

## Property 与签名

完整 Property 为 `name: String, value: String, signature: Option<String>`，与目标协议 `packets/login.rs` 定义相同。PlayerInfoUpdate 的 actions 位来自 `packets/play/player_info.rs`：ADD_PLAYER=1、INITIALIZE_CHAT=2、UPDATE_GAME_MODE=4、UPDATE_LISTED=8、UPDATE_LATENCY=16、UPDATE_DISPLAY_NAME=32、UPDATE_LIST_ORDER=64、UPDATE_HAT=128。只有 ADD_PLAYER 携带 name/properties，其他动作不清理属性。

Mojang textures 的签名验证对象是**原始 base64 value 字符串的 UTF-8 字节**，不是解码后 JSON。算法为 RSA PKCS#1 v1.5 / SHA-1（authlib 的 SHA1withRSA）；生产验证调用目标 SDK 的 `horizon_protocol::rsa::RsaPublicKey::from_der` / `verify(SignatureHash::Sha1, ...)`。验证函数由真实 Native helper 注册；普通 crate 在验证器未注册时返回 Unavailable，不伪装成功。

通过系统 TLS 验证 HTTPS `https://api.minecraftservices.com/publickeys`，使用响应中 `profilePropertyKeys[].publicKey`（DER/SPKI 的 base64）。键只来自这一固定官方路径，服务器不能传入自选 key。签名状态明确区分 Unsigned、Verified、Invalid、Unavailable；签名格式错误/不匹配拒绝，密钥不可获取/验证器未就绪也不视为 Verified。签名携带的 profileId 若存在必须匹配实际玩家 UUID。

第三方 unsigned Property 可以使用，但仍需通过下面的逐主机信任与地址检查；它不获得 Mojang 身份真实性保证。第三方自签 signature 不会因域名已信任而被认作 Mojang 有效签名，本版拒绝此类签名，尚未实现独立第三方公钥信任链。不能通过关闭全部检查获得兼容。

Horizon 本身当前以签名字段存在判断 Signed 的兼容逻辑不被移植版用作回退依据：玩家查询不再从过滤后的 `remote.skin_textures` 回读旧 Property。服务器原始数据仅在工作线程验证，游戏回调只复制不可变字段。官方启动器认证数据不属于 Property，不读取、不导出。

## URL、DNS 与重定向

默认只允许 HTTPS。`textures.minecraft.net` 官方旧 HTTP 纹理地址提升为同一域名的 HTTPS；不自动提升或放行其他 HTTP 站点。Java CSL 官方默认源的名称、顺序与地址保持不变，其中 ElyBy 和 CloakPlus 的 HTTP 请求在未授权时会被安全策略拒绝；需要用户在本地配置中明确授权对应精确主机/端口。不会把 cloudskin.top 加入默认列表。

服务器 Property 默认只允许 `textures.minecraft.net:443`。用户 loadlist 中写入的 provider 主机只给 Provider 请求使用，**不自动授权服务器 textures**。跨站 CDN、重定向目的主机也需要逐项信任。用户写入配置是授权入口，服务器不能更改信任列表。

拒绝 URL 凭据、fragment、非 HTTP(S)、非授权端口、域名后缀伪装和通配信任。默认拒绝 loopback、RFC1918、link-local、CGNAT、unspecified、multicast、文档网段，以及 IPv4-mapped IPv6、NAT64、6to4、Teredo 等特殊范围。IPv6 仅接受经筛选的公网 global-unicast 范围。

每次请求先验证 URL，再解析 DNS，拒绝任何非公网答案，连接固定到**同一批已验证 SocketAddr**；不在验证后再次 DNS 解析，防 DNS rebinding。禁用从环境继承代理，避免代理绕过本机目标地址验证；本版未提供运行期代理支持。操作系统 hosts/DNS 返回私有地址时同样拒绝，除非用户明确授权该精确主机端口的 allowPrivate。

ureq 自动重定向关闭。最多手动处理 4 次，每一跳重新检查 scheme、主机、端口、DNS/连接地址；HTTPS 降级拒绝。POST 仅允许同 origin 的 307/308，不将 ClientID/serverAddress payload 转发到另一站点，也不自动改为 GET。Security 拒绝不会用旧 HTTP 缓存掩盖成功；404/410 是确认无资源，普通网络失败仍可使用允许的离线缓存。

HTTP 缓存路径格式、ETag/304、容量限制和 ProfileCache 目录保留；0.2.1 新网络缓存 key 增加用途与信任策略隔离，且能在**当前 URL 策略已验证通过之后**读取 0.2.0 的旧 key 与原始缓存格式，保留离线回退。旧文件不删除或覆盖，不允许它绕过新主机/HTTP/私网检查。ProfileCache 的身份 key 因配置快照变化可能不同，不承诺跨版本 ProfileCache 自动迁移。纯本地 Legacy 不经过网络策略，继续受 CustomSkinLoader 目录边界约束。

## 用户信任示例

在 CustomSkinLoader.json 添加 Horizon 扩展字段，Java 主要字段和未知字段保留规则不变：

```json
{
  "horizonSecurity": {
    "trustedHosts": [
      {"host":"skins.example.org","ports":[443],"serverTextures":true},
      {"host":"skinsystem.ely.by","ports":[80],"allowHttp":true},
      {"host":"127.0.0.1","ports":[18434],"allowHttp":true,"allowPrivate":true,"serverTextures":true}
    ]
  }
}
```

最后一项仅供用户自己运行的隔离测试；正常游戏不应授权未知服务的本机/内网访问。`allowHttp`、`allowPrivate`、`serverTextures` 默认 false；端口默认 [443]。最多 128 项，每项最多 16 个非零端口；不支持通配符，安全字段拼写错误会使配置验证失败并保留上一有效快照。修改后正常 reload 生效，不重置 loadlist。

## 审查的限制

本轮是具体修复与验证，不是形式化安全证明。第三方签名信任链未实现，官方键服务不可用时新的 signed Property 不能验证，Linux/macOS Native 行为未验证。Horizon 原生模组运行在同进程、具有用户权限；本模组的请求策略不约束 Horizon 自身或其他原生模组的网络代码。更严格的操作系统网络沙箱不在本轮范围。
