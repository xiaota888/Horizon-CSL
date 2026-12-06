fn resolve_item(mut state: ItemRenderState, stack: &ItemStack) -> ItemRenderState {
    let mut profile = None;
    for layer in &mut state.layers {
        if let item_render::LayerGeometry::Special { model, argument } = &mut layer.geometry
            && matches!(model.kind, horizon_assets::item_model::SpecialKind::PlayerHead)
            && argument.is_null()
        {
            let Some(tag) = stack.data().and_then(|d| d.other("minecraft:profile")) else {
                break;
            };
            // 恢复特殊模型丢失的参数，统一交给绘制入口解析。
            *argument = profile.get_or_insert_with(|| item_render::tag_json(tag)).clone();
        }
    }
    state
}
