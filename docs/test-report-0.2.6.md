# Horizon CSL 0.2.6 测试报告

测试环境为 Minecraft Java Edition 26.3、Horizon `f1bb66f353cf67f2aa4665293fc75c8d91186fc7`、SDK API 0.2、Rust 1.99.1。原生构建使用官方预编译引擎与固定 mixins `e59da9094f0c2fdda6c627fe9eff22dec6a906f0`。

## 编译与自动测试

| 项目 | 结果 |
| --- | --- |
| `cargo test --lib` | 69 通过，0 失败，0 跳过。0.2.5 基线 61 项保留，新增 8 项 |
| `cargo horizon-mod check` | host、`wasm32-unknown-unknown` 均通过。保留 Rust 1.99.1 的 `fetch_update` 弃用提示，以及 WASM 只检查库时的原生上传辅助函数未使用提示 |
| 官方 Windows Native Build | `native-f1bb66f-9f5d0850d03d`，`left_out=[]`。`horizon_csl.dll` SHA-256 `9ef3296c7c11c21a89040cf1bdd804dd38c6bbfc9f44671deb8ece48c048a502` |
| `cargo horizon-mod build` | 成功，最终 HMOD 的规范化源码摘要与 `native-mods.json` 一致 |
| Windows staging 单元测试 | 14 通过，0 失败，0 跳过。官方目标与两个 NCLR 目标分别同步核验 |

实际 Native Build 命令如下。构建时 `HORIZON_LAUNCHER_HOME` 为目标私有启动器目录，`HORIZON_HOME` 为 `F:\Codex\Horizon-CSL\work\v026\game`。

```powershell
& 'F:\Codex\Horizon-CSL\work\launcher\horizon-launcher.exe' native-build 'F:\Codex\Horizon-CSL\work\v026\targets\horizon\project' --instance CSL026 --version nightly-2026-11-22-f1bb66f --trust-native-code
```

官方打包器拒绝将项目内 `.cargo/config.toml` 放入 Native 包，目标 Cargo 配置已移到项目目录的上一级。WSL SDK 检查和打包使用 Linux 原生文件权限的临时副本，避免 Windows 挂载把清单视为可执行文件。源码权威目录仍在 C 盘。

## 测试层级与实际观察

| 层级 | 实际结果 |
| --- | --- |
| Rust 单元与 Mock | 128 网格的 UV 掩模、Classic/Slim 缓存隔离、会话和图集代次、动画帧表与插值、帧数量限制、槽位复用、内联 Property 及旁观者目标状态有回归测试。保留 0.2.5 的签名、URL、Profile 缓存、HTTP 200/304 和过期回退测试 |
| 本地 HTTP 自动测试 | 拉取两种 `.png.mcmeta` 响应，覆盖 16 KiB 超限静态回退、PNG 与有效元数据缓存重用、服务器停止后的重读。请求路径和查询参数有断言 |
| Horizon 客户端实机 | f1bb66f 的 CSL026 实例加载本版 Native。截图验证第一人称手臂、第三人称正面与背面、透明外层、Tab、放置和手持头颅、独立鞘翅、两个不同内联头像。修改 128×128 皮肤后刷新，资源重载后披风与皮肤恢复 |
| 本机真实离线多人 | 1 个 Horizon 客户端与 2 个测试玩家，3 人同一实际 26.3 服务器。不同皮肤、静态披风、两套不同速度的 HTTP 动画披风同屏，旁观者相机在两名目标间切换。主世界、下界、重连状态的协议解码错误均为 0 |
| 本机真实 online-mode | 服务器配置 `online-mode=true`、`enforce-secure-profile=true`。1 个正式账号经认证加入，Tab 截图和连接状态已记录，协议解码错误为 0。同端口切换服务器模式单列记录 |
| 公网 Mojang 服务 | 会话端点返回 200 和带签名 `textures`，公钥端点返回 200。用官方公开密钥做独立 RSA/SHA-1 核验，修改后签名被拒绝，纹理主机为 `textures.minecraft.net`。该公开样本也作为游戏内联头像显示 |
| 公开 online-mode 双正式账号 | **待完成**。目前只有 1 个正式账号，未取得独立公开服务器与双账号 roster 证据 |
| NCLR Native / NCLR WASM | 分别完成目标 staging 和 SDK 状态核验。两者的 CSL 编译、安装和加载仍待验证 |

本机多人画面包含 20 帧的自身披风视频和 16 帧的多披风对比视频。画面中不同帧实际显示红、绿、蓝，远程请求日志含 PNG 与 `.png.mcmeta` 的 200 响应。完整取样和视频见交付目录 `verification/`。

## Provider 公网核验

保持 Java CSL v15.1 默认来源及顺序。公网探针以公开样本 `Notch` 发起 GET，校验证书、固定已检查的公网 DNS 地址，并在跳转时重复检查。表中 HTTP 状态表示实际请求的端点结果。自定义站点的 POST、完整渲染与每站多玩家数据另列。

| 来源 | 请求与实际结果 | 纹理字段和验收范围 |
| --- | --- | --- |
| LittleSkin | `GET https://littleskin.cn/csl/Notch.json` 200 | 空 JSON，此样本未返回皮肤、披风或鞘翅 |
| BlessingSkin | `GET https://skin.prinzeugen.net/Notch.json` 200 | 返回 `username`、`cape`。披风下载和显示未单独验收 |
| ElyBy | 官方默认 `http://skinsystem.ely.by/textures/{name}` | HTTP 默认策略阻止请求。兼容解析字段为 `SKIN/CAPE/ELYTRA` 对象中的 `url` |
| TLauncher | `GET https://auth.tlauncher.org/skin/profile/texture/login/Notch` 200 | 返回 `SKIN.url`，披风和鞘翅未见于本样本 |
| GlitchlessGames | `GET https://games.glitchless.ru/api/minecraft/users/profiles/textures/?nickname=Notch` | 本机 DNS 查询失败，公网数据待验 |
| LocalSkin | 本地按玩家名匹配 PNG | 64、128、256 的皮肤及本地/本机 HTTP 披风已在游戏验证 |
| MinecraftCapes | `GET https://api.minecraftcapes.net/profile/{compact Mojang UUID}` 200 | 响应包含 `cape_url` 及额外动画字段。稳定版 Provider 继续读取 `cape_url`，专用动画字段未接入 |
| OptiFine | `GET https://optifine.net/capes/Notch.png` 200 | 获得 PNG。OptiFine 原图尺寸和 padding 有自动测试，站点纹理未单独实机显示 |
| CloakPlus | 官方默认 `http://161.35.130.99/capes/{USERNAME}.png` | HTTP 默认策略阻止请求，本轮未授权该来源 |
| CustomSkinAPIPlus | 由用户配置端点，`POST {root}{name}.json` | 实际请求字段有本地测试。缺少可使用的 Plus 公网站点，未公测 |
| UniSkinAPI | 由用户配置端点，`GET {root}{name}.json` | `skins`、`model_preference`、`cape` 有解析测试。未验证公网站点 |
| WynntilsAPI | 由用户配置端点，按 UUID POST | `user.cosmetics.texture`、`hasCape`、`hasElytra` 有解析测试。未验证具有化妆品的公网账号及响应 |

## 待补验收

- 独立公网服务器切换、双正式账号 signed roster、变更签名后完整的在场双人渲染与缓存隔离。
- 旁观目标离开后再加入、跨维度观战与旁观菜单各页。当前已真实切换两名目标并退出旁观，名单快照和会话清理有纯逻辑覆盖。
- 游戏内最坏动画资源压力、下载中断、损坏和超限的完整矩阵。后两类已有自动测试。
- 区分 256 原纹理与 128 几何掩模的逐 UV 面截图对照。256 GPU 像素和 3D 外层已一起实测，几何细节上限见 [3D 说明](3d-skin-0.2.6.md)。
- NCLR 客户端加载、Linux/macOS Native 构建和其他启动器。
