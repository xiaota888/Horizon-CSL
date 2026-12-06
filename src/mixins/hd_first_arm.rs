// After the host arm event, skin lookup and cancellation, reuse the same
// posed model tree as the third-person pass. All other arms use the host draw.
fn hd_first_arm(
    game: &Game<'_>,
    left: bool,
    m: glam::Mat4,
    light: u32,
    out: &mut Vec<Vertex>,
) -> ::core::ops::ControlFlow<()> {
    use ::core::ops::ControlFlow::{Break, Continue};
    let Some(mob) = game.player_model.as_ref() else {
        return Continue(());
    };
    let Some(skin) = mob.skin.as_deref() else {
        return Continue(());
    };
    if !game.settings.extras.three_d_skin_layers || !skin.starts_with("skins/horizon_csl/hd256-") {
        return Continue(());
    }
    let atlas = &game.gui.atlas;
    let Some(r) = atlas.sprites.get(skin) else {
        return Continue(());
    };
    if r.texels((atlas.width, atlas.height)) != (256, 256) {
        return Continue(());
    }
    let name = if left { "left_arm" } else { "right_arm" };
    let Some(arm) = mob
        .skin_3d
        .as_ref()
        .and_then(|root| root.children.iter().find(|p| p.name == name))
    else {
        return Continue(());
    };
    let pose = |p: &horizon_client::mobs::Part| {
        let mut pose = p.pose;
        pose[3] = 0.;
        pose[4] = 0.;
        pose[5] = if p.name != name {
            0.
        } else if left {
            -0.1
        } else {
            0.1
        };
        pose
    };
    horizon_client::mobs::render_model(arm, m, &pose, [r.u0, r.v0, r.u1, r.v1], light, 0, out);
    Break(())
}
