// SPDX-License-Identifier: GPL-3.0-only
//! Exercise the actual public atlas callbacks without a display. Run in a fresh process and cache.
use horizon_csl::{
    horizon::{
        Texture, diagnostics,
        hd_atlas::{self, HdImage},
    },
    texture::{self, cape_animation::Animation},
};
use std::{
    collections::HashSet,
    env, fs,
    sync::{Arc, Barrier},
    thread,
    time::Duration,
};

fn tick(revision: u64, ticks: u64) {
    hd_atlas::animate_slots(revision, ticks, |_| true, |_, _, _, _| Some(()), |_, _, _, _| {});
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    diagnostics::start();
    assert!(diagnostics::enabled());
    let png = fs::read(env::args_os().nth(1).ok_or("supply a 128x128 PNG sheet")?)?;
    let sheet = texture::decode(&png)?;
    let clip = Arc::new(
        Animation::from_sheet(sheet.clone(), br#"{"animation":{}}"#).ok_or("invalid sheet")?,
    );
    let image = Arc::new(HdImage::from_processed(sheet, false).ok_or("invalid HD dimensions")?);
    for key in ["probe/a", "probe/b"] {
        hd_atlas::stage(&Texture {
            location: key.into(),
            rgba: Arc::new(Vec::new()),
            animation: Some(clip.clone()),
            hd: Some(image.clone()),
            elytra_pixels: false,
        });
        hd_atlas::choose_slot(7, key, |_| true).ok_or("slot unavailable")?;
    }
    let barrier = Barrier::new(2);
    thread::scope(|scope| {
        scope.spawn(|| {
            let mut first = true;
            hd_atlas::animate_slots(
                7,
                0,
                |_| true,
                |_, _, _, _| {
                    if first {
                        first = false;
                        barrier.wait();
                        barrier.wait();
                    }
                    Some(())
                },
                |_, _, _, _| {},
            );
        });
        barrier.wait();
        tick(7, 1);
        thread::sleep(Duration::from_millis(2100));
        tick(7, 1);
        barrier.wait();
    });
    tick(7, 1);
    drop(clip);
    hd_atlas::clear_animations();
    hd_atlas::next_frame(7, &HashSet::new());
    tick(8, 1);
    thread::sleep(Duration::from_millis(2100));
    tick(7, 1);
    let path = env::var_os("HORIZON_CSL_DIAGNOSTICS").ok_or("diagnostics path missing")?;
    // The writer is asynchronous. Bound the wait for the final complete record.
    for _ in 0..100 {
        if fs::read_to_string(&path)?
            .lines()
            .filter(|line| line.contains("atlas_window"))
            .count()
            >= 3
        {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(20));
    }
    Err("diagnostic windows were not written".into())
}
