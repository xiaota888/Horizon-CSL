# 动画披风与翼像素对照

Java CSL v15.1 的 `FakeCapeBuffer.parseUserSkin` 接收静态 `FakeImage`，`attachElytra` 按披风和资源包翼各轴最大值合成。上游 CSL 自身未定义动态披风 PNG 帧表、时钟或 GIF/APNG 动态解码器。Horizon 对 PNG 帧表和 `.png.mcmeta` 的实现属于宿主扩展，手工选择的帧次序、持续 tick 和可选 RGB 插值由 `texture/cape_animation.rs` 控制。

固定序列使用 256×128 披风的三个纵排帧和 192×96 资源包翼。采样 tick 0–7 帧索引为 2、2、0、0、0、1、1、2。透明列及半透明帧作每帧验证。用固定 Java commit 中的原始静态算法逐帧处理，再分别比较 Rust 静态合成器和独立 Sprite 的近邻采样模型。

| 对照 | 8 个采样时点的结果 |
|---|---|
| Rust 静态合成器 vs Java 静态参考 | 每个时点披风、翼及 Alpha 差异各 0 |
| 独立 Sprite 近邻采样模型 vs Java 静态参考 | 每个时点翼 RGB 有 3,640 个可见纹素差异，翼 Alpha 差异 0 |

游戏中 `animate_capes` 每次只更新原动画矩形，现行 `pack_wings` 合成只对普通静态披风启用。因此此实验提供逐帧 CPU 对照及一个可复现差异，实机帧缓冲未作逐像素比较，动画披风与分数比例翼仍缺少逐帧合成。APNG 和 GIF 动画播放未实现。

复现入口为 `build-targets/animation_texture_probe.rs` 与 `build-targets/compare_animated_wings.py`，交付证据位于 `verification/animation-uv`。
