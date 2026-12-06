# 0.2.6 动画披风

Java CSL v15.1 的 `MinecraftCapesAPI` 从返回值读取 `cape_url`。本版将旁置 `.png.mcmeta` 披风定义为 Horizon 扩展，保留现有 Provider 字段和加载顺序。APNG、GIF 及服务商私有动画字段待支持。 [Java CSL v15.1 实现](https://github.com/xfl03/MCCustomSkinLoader/blob/v15.1/Common/src/main/java/customskinloader/loader/jsonapi/MinecraftCapesAPI.java)

使用一列竖排 PNG，单帧为 64×32、128×64 或 256×128。文件 `cape.png` 的旁置元数据为 `cape.png.mcmeta`。远程 URL 保留原有的查询参数，元数据在披风加载任务中读取。普通静态披风走原有路径。元数据缺失、下载失败、超限或无效时，识别出的竖排图使用第一帧作为静态图。

```json
{
  "animation": {
    "width": 128,
    "height": 64,
    "frametime": 8,
    "frames": [0, { "index": 1, "time": 16 }, 2],
    "interpolate": true
  }
}
```

时间单位为 50 ms。可省略 `frames` 按图中顺序播放。插值在刻边界混合 RGB，透明度沿用当前帧。元数据下载上限为 16 KiB。每个动画最多 32 个源帧、32 个播放条目和 524,288 个源像素，整个运行时的动画源像素缓冲总量受 24 MiB 上限约束。

复用 0.2.5 已注册的图集槽和 Horizon 原生 `font::Patch` 提交方式。新帧只上传到现存槽位，保持披风模型使用的同一纹理引用。槽失效时等待正常重传，重传后恢复时间轴。独立鞘翅仍走原有独立纹理，披风在兼容鞘翅路径中照常共享图集。 [测试记录](test-report-0.2.6.md)
