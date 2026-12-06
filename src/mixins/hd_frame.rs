fn hd_frame(drawn: std::collections::HashSet<String>, game: &Game<'_>) -> std::collections::HashSet<String> {
    use horizon_csl::horizon::{diagnostics, hd_atlas, pack_wings};
    let revision = game.gui.atlas.revision;
    hd_atlas::next_frame(revision, &drawn);
    pack_wings::retire_atlas(revision);
    if diagnostics::enabled() {
        ::std::thread_local! {
            static FRAME: ::std::cell::Cell<(u64, Option<u64>)> = const {
                ::std::cell::Cell::new((0, None))
            };
        }
        let (frame, previous) = FRAME.with(|value| {
            let (frame, previous) = value.get();
            value.set((frame.wrapping_add(1), Some(revision)));
            (frame, previous)
        });
        if previous != Some(revision) || frame % 120 == 0 {
            let (slots, staged, large_bytes) = hd_atlas::lifecycle_sample(revision);
            let (composites, composite_bytes) = pack_wings::cache_sample();
            diagnostics::atlas_lifecycle(frame, revision, slots, staged, large_bytes, composites, composite_bytes);
        }
    }
    if let Some(stats) = horizon_csl::horizon::live_geometry::frame_sample() {
        horizon_csl::horizon::diagnostics::geometry(stats);
    }
    drawn
}
