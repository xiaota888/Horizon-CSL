# Horizon CSL 0.2.7.0 资源包与鞘翅

Java v15.1 在 `fake/FakeCapeBuffer.java::loadElytra/attachElytra` 优先查旧资源 `entity/elytra.png`，再查 `entity/equipment/wings/elytra.png`。没有自带翼像素的披风会复制披风区域，然后按两轴的较大比例合成翼。判断翼 UV 时跳过顶部两端空角。

Horizon f1bb66f 在 `game/world/packs/mod.rs::startup_root/stage_pack/apply_staged_pack` 解析叠层并替换图集。CSL 的 Native helper `src/mixins/pack_sprites.rs` 固定宿主函数指纹，保留原包选择、服务器包叠层和数据来源。对有效旧版 PNG 按同一 UV 掩码准备独立 sprite，保留两轴整数比例和透明像素。 `src/mixins/elytra.rs` 在有自定义披风或独立翼时选择纹理，再交给同一宿主装备翼绘制。显式可用的独立翼优先，其次是披风内置翼、带披风时的旧版包翼、宿主现代装备翼。原游戏的适用 CIT 在宿主翼方法中优先决策。

| 测试场景 | 证据 |
|---|---|
| 普通宿主翼、无 Cape 时使用宿主翼 | `pack-*-no-pack.png`、`pack-*-no-cape.png` |
| 现代自定义翼 | `pack-*-modern.png` |
| 旧版 192×64 透明翼 | `pack-*-legacy.png`，紫红和橙色。CPU 测试核对被裁区域、透明孔、半透明像素和分轴尺寸 |
| 翼与 Cape 同时存在 | `pack-*-explicit.png`、`pack-*-embedded.png`，分别为独立蓝翼和披风内置绿翼 |
| 错尺寸旧翼、卸载 | `pack-*-invalid.png`、`pack-*-unloaded.png`，恢复宿主纹理 |
| F3+T、重载和角色生命周期 | `pack-*-full-reload.png`、`pack-evidence.json` 与双端 JSONL |

Java 写入每位玩家的披风纹理。本版本把包翼绑定为宿主图集的独立 sprite，因此避免为每个 Profile 再生成完整合成图。每次资源重载重新解析有效包，旧纹理随原图集代次退出，仍显示的高清资料重新上传。宿主设备内存释放缺少独立采样。重复上传总量也仍需优化。双端三连接场景覆盖连续更换、卸载、F3+T、维度往返和随后离场。尚缺同帧离场与重载、服务器下发资源包、所有叠层顺序、极端资源包图集预算，以及 Java 合成像素级对照。坏旧包回落到宿主现代翼，Java 在部分尺寸错误时可能沿用上次缓存的翼。