# 0.2.5 游戏纹理管线

f1bb66f 的玩家模型、披风、鞘翅、Tab 头像及玩家头颅通过 `HudAtlas.sprites` 取 UV。`game/network/remote/skins.rs::store_skin_body` 的普通下载槽分辨率固定为 64×64。`register_texture_atlases` 可声明其他 Atlas，既有玩家实体不引用那些 Atlas。`register_runtime_sprites` 能在完整资源构建时提供图片，在 `TextureAtlas::Gui` 注册的矩形会进入这些模型实际共用的 `HudAtlas`。该注册回调只为新资源代次预留图集空间，动态内容需要 Native Route 的上传接入。

CSL 预留 12 个 256×256 矩形，共 786,432 像素，约 3 MiB RGBA8 槽位像素。底层 Atlas 打包和 GPU 分配由 Horizon 管理，实际显存会随整张 Atlas 布局变化。PNG 在现有后台队列中解码处理，生成 64×64 兼容数据及适用的原尺寸 RGBA。用处理后的内容哈希复用纹理，UUID 及资源引用仍由 Profile 的会话、代次和身份键控制。

| 内容 | 支持的 GPU 区域 | 保留的逻辑 UV |
| --- | --- | --- |
| 皮肤 | 64×64、128×128、256×256 | 64×64 模型布局，Legacy 64×32 镜像保持原有处理 |
| 披风与独立鞘翅 | 64×32、128×64、256×128 | 64×32 逻辑纹理，经典、OptiFine 和独立 Elytra 路径沿用 |

`src/mixins/store_hd_skin.rs` 在真实的 `store_skin_body` 选择矩形并发送 `font::Patch`，高度与宽度直接采用处理后的 RGBA 数据。普通 64×64 和高清无槽位时由原生函数上传此前准备好的兼容数据。`src/mixins/hd_frame.rs` 在原生槽维护阶段接收上一帧画过的键，高清槽保留本帧和上一帧仍被引用的纹理，重用未保护槽前移除旧的 Atlas 别名。图集 `revision` 变化后清空高清映射，随后按需重新上传。世界切换隔离 Profile，像素位置只按内容复用。

PNG 的 RGBA 原值随高清区域上传。带分数 alpha 的别名标记进 `HudAtlas.translucent`，Horizon 的动态实体路径使用已有 Blend，同时保留零 alpha 剔除。实机采用原生 Vulkan 默认路径，使用 alpha 0、182、255 测试夹具。第一人称手臂、第三人称正背面、外层、披风、Tab、手持和放置头颅的画面及上传尺寸见 [测试报告](test-report-0.2.5.md)。不同第三方 Shader Pack 的透明排序仍需实测。

Horizon 的可选 3D 皮肤层通过 `skin_3d_model` 按皮肤键和体型缓存体素层，读取 Downloader 所持的 64×64 图片。CSL 自定义换肤会调用原生生成入口，`Keep` 时保留已有状态。基础高清纹理和普通第二层使用高清区域，3D 皮肤几何仍按 64×64 采样，重连和 3D 几何专项留待看图验收。Java CSL v15.1 的皮肤下载和 TextureUtil 管理皮肤数据，Horizon 的体素层是客户端自己的功能。

`MinecraftCapesAPI.java` 的稳定版映射只提供 `cape_url`。Horizon 图集支持资源包 `.png.mcmeta` 的预注册动画，远端 CSL 披风没有接入对应的帧加载和更新时序。0.2.5 保留静态披风及独立鞘翅，动态披风仍待实现。
