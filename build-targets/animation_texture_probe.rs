// SPDX-License-Identifier: GPL-3.0-only
use horizon_csl::{horizon::{Texture, hd_atlas::{self, HdImage}, pack_wings}, texture};
use image::{Rgba, RgbaImage};
use std::{env, fs, path::PathBuf, sync::Arc};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = PathBuf::from(env::args_os().nth(1).ok_or("output path required")?);
    fs::create_dir(&out)?;
    let size = (256, 128);
    let sheet = RgbaImage::from_fn(size.0, size.1 * 3, |x, y| {
        let frame = y / size.1;
        Rgba([(30 + 60 * frame) as u8, x as u8, y as u8,
            if x % 7 == 0 { 0 } else if frame == 1 { 119 } else { 255 }])
    });
    let animation = Arc::new(texture::cape_animation::Animation::from_sheet(sheet,
        br#"{"animation":{"frametime":2,"frames":[2,{"index":0,"time":3},1],"interpolate":false}}"#)
        .ok_or("invalid fixed clip")?);
    let wing = RgbaImage::from_fn(192, 96, |x, y| Rgba([0, x as u8, y as u8, 130]));
    wing.save(out.join("wings.png"))?;
    let wing = pack_wings::pack_wing_bytes(&pack_wings::decode_pack_wings(
        &fs::read(out.join("wings.png"))?,
    )?);
    let location = "capes/horizon_csl/plain-animated-probe";
    let first = animation.pixels(animation.sample(0));
    let texture = Texture {
        location: location.into(),
        rgba: Arc::new(Vec::new()),
        hd: Some(Arc::new(HdImage::from_processed(
            RgbaImage::from_raw(size.0, size.1, first).unwrap(), true,
        ).unwrap())),
        animation: Some(animation.clone()),
        elytra_pixels: false,
    };
    hd_atlas::stage(&texture);
    let revision = 17;
    pack_wings::load_atlas_wings(revision, || wing.clone());
    let (slot, _) = hd_atlas::choose_slot(revision, location, |_| true).unwrap();
    hd_atlas::mark_composed(revision, slot, location, true);
    let (mut last, mut uploads) = (None, 0);
    for (tick, frame) in [2, 2, 0, 0, 0, 1, 1, 2].into_iter().enumerate() {
        let pixels = animation.pixels(animation.sample(tick as u64));
        assert_eq!(pixels[0], 30 + 60 * frame);
        assert_eq!(pixels[7], if frame == 1 { 119 } else { 255 });
        let cape = RgbaImage::from_raw(size.0, size.1, pixels).ok_or("invalid frame size")?;
        cape.save(out.join(format!("{tick}-input.png")))?;
        let (w, h, composed) =
            pack_wings::compose_fractional(cape.as_raw(), size, &wing).ok_or("fixture must compose")?;
        RgbaImage::from_raw(w, h, composed).ok_or("invalid composite size")?
            .save(out.join(format!("{tick}-oracle-input-rust.png")))?;
        hd_atlas::animate_slots(revision, tick as u64, |key| key == location,
            |index, _, width, height| {
                assert_eq!((index, width, height), (slot, w, h));
                Some(())
            },
            |(), width, height, rgba| {
                last = RgbaImage::from_raw(width, height, rgba);
                uploads += 1;
            });
        last.as_ref().ok_or("animation upload was not committed")?
            .save(out.join(format!("{tick}-upload.png")))?;
        println!("tick={tick} frame={frame} size={}x{}", size.0, size.1);
    }
    assert_eq!(uploads, 4);
    hd_atlas::animate_slots(revision, 9, |_| false, |_, _, _, _| Some(()),
        |_, _, _, _| panic!("departed animation must not enqueue a patch"));
    hd_atlas::next_frame(revision + 1, &Default::default());
    pack_wings::retire_atlas(revision + 1);
    assert!(!hd_atlas::is_composed(revision + 1, location));
    hd_atlas::animate_slots(revision, 9, |_| true, |_, _, _, _| Some(()),
        |_, _, _, _| panic!("old atlas must not receive a patch"));
    for next in revision + 1..revision + 17 {
        let mut alternate = wing.clone();
        // Change a visible wing texel while keeping dimensions and alpha.
        let visible_texel = pixel_offset(192, 80, 12) + 8;
        alternate[visible_texel] = next as u8;
        pack_wings::load_atlas_wings(next, || alternate);
        let (current, _) = hd_atlas::choose_slot(next, location, |_| true).unwrap();
        hd_atlas::mark_composed(next, current, location, true);
        let mut committed = None;
        hd_atlas::animate_slots(next, 0, |key| key == location,
            |i, _, _, _| (i == current).then_some(()),
            |(), w, h, rgba| committed = Some((w, h, rgba)));
        let (w, h, rgba) = committed.unwrap();
        assert_eq!((w, h), size);
        assert_eq!(rgba[pixel_offset(256, 107, 16)], next as u8);
        hd_atlas::animate_slots(next, 2, |_| false, |_, _, _, _| Some(()),
            |_, _, _, _| panic!("left UUID must not reuse the old alias"));
        hd_atlas::next_frame(next + 1, &Default::default());
        pack_wings::retire_atlas(next + 1);
        assert_eq!(pack_wings::cache_sample(), (0, 0));
    }
    println!("16 ordered atlas exchanges retained only the current source and live upload");
    for side in [64, 128, 256, 512, 1024, 1088, 2048, 4096] {
        let original = RgbaImage::from_pixel(side, side, Rgba([30, 60, 120, 255]));
        let decoded = texture::decode(&pack_wings::encode(original)?)?;
        assert_eq!(decoded.dimensions(), (side, side));
        let normalized = texture::skin(decoded, false)?;
        let fallback = texture::atlas_image(&normalized, false);
        let original_slot = HdImage::from_processed(normalized, false).is_some();
        assert_eq!(original_slot, (128..=2048).contains(&side));
        assert_eq!(fallback.len(), 64 * 64 * 4);
        println!("skin={side} cpu_rgba_bytes={} full_size_slot={original_slot} fallback_bytes={}",
            u64::from(side).pow(2) * 4, fallback.len());
    }
    let oversized = pack_wings::encode(RgbaImage::new(4097, 64))?;
    assert!(texture::decode(&oversized).is_err());
    println!("skin=4097x64 rejected by PNG dimension limit");
    Ok(())
}

fn pixel_offset(width: usize, x: usize, y: usize) -> usize {
    (y * width + x) * 4
}
