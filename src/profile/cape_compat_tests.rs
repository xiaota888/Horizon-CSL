// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use image::{Rgba, RgbaImage};
use std::{io::Cursor, path::PathBuf};

fn patterned(width: u32, height: u32) -> RgbaImage {
    RgbaImage::from_fn(width, height, |x, y| {
        Rgba([y as u8, (x * 3) as u8, (x ^ y) as u8, (x + y) as u8])
    })
}

#[test]
fn second_phase_static_cape_independent_axes_and_subpixel_uv() {
    use crate::horizon::pack_wings;
    let wings = RgbaImage::from_fn(64, 32, |x, y| Rgba([x as u8, y as u8, 91, 255]));
    let wing_png = png(&wings);
    let wing_bytes = pack_wings::pack_wing_bytes(&pack_wings::decode_pack_wings_for_composite(&wing_png).unwrap());
    evidence("second-phase-wings.png", &wing_png);
    for (width, height) in [(200, 100), (192, 112)] {
        let raw = patterned(width, height);
        let bytes = png(&raw);
        let make = |bytes: &[u8]| {
            Textures::default()
                .prepare(bytes, 1, true, None, &AtomicBool::new(false))
                .unwrap()
                .0
        };
        let staged = make(&bytes).hd.unwrap();
        assert_eq!((staged.width, staged.height), (width, height));
        assert_eq!(&staged.rgba, raw.as_raw());
        let name = format!("second-phase-{width}x{height}");
        evidence(&format!("{name}.png"), &bytes);
        evidence(&format!("{name}.rgba"), &staged.rgba);

        let plain = RgbaImage::from_fn(width, height, |x, y| {
            if x < 22 * width / 64 && y < 17 * height / 32 {
                Rgba([x as u8, y as u8, 57, 197])
            } else {
                Rgba([0; 4])
            }
        });
        let plain_png = png(&plain);
        let cape = make(&plain_png);
        assert!(!cape.elytra_pixels);
        let (cw, ch, composite) = pack_wings::compose_fractional(
            &cape.hd.unwrap().rgba, (width, height), &wing_bytes,
        ).unwrap();
        assert_eq!((cw, ch), (width, height));
        evidence(&format!("{name}-plain.png"), &plain_png);
        evidence(&format!("{name}-pack.rgba"), &composite);
    }
}

fn png(image: &RgbaImage) -> Vec<u8> {
    let mut out = Cursor::new(Vec::new());
    image.write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

fn evidence(name: &str, bytes: &[u8]) {
    if let Some(root) = std::env::var_os("HORIZON_CSL_STAGE2_EVIDENCE") {
        let root = PathBuf::from(root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join(name), bytes).unwrap();
    }
}

#[test]
fn stage2_static_square_cape_keeps_every_row() {
    let original = patterned(128, 128);
    let png = png(&original);
    let (cape, _) = Textures::default()
        .prepare(&png, 1, true, None, &AtomicBool::new(false))
        .unwrap();
    assert!(cape.animation.is_none());
    let upload = cape.hd.as_ref().unwrap();
    println!(
        "128×128 PNG without .mcmeta staged {}×{}",
        upload.width, upload.height
    );
    assert_eq!((upload.width, upload.height), (128, 128));
    assert_eq!(upload.rgba.as_slice(), original.as_raw());
    evidence("static-128x128.png", &png);
    evidence("static-128x128-upload.rgba", &upload.rgba);
}

#[test]
fn stage2_missing_or_invalid_metadata_preserves_the_full_cape() {
    let textures = Textures::default();
    let cancel = AtomicBool::new(false);
    for (width, height) in [(64, 64), (128, 128), (192, 96), (256, 384), (512, 512)] {
        let original = patterned(width, height);
        let bytes = png(&original);
        for (name, metadata) in [
            ("absent", None),
            ("zero-bytes", Some(b"".as_slice())),
            ("no-animation-object", Some(b"{}".as_slice())),
            ("null-animation", Some(br#"{"animation":null}"#.as_slice())),
            ("invalid-json", Some(br#"{"animation":"#.as_slice())),
            (
                "empty-frames",
                Some(br#"{"animation":{"frames":[]}}"#.as_slice()),
            ),
            (
                "invalid-frame-type",
                Some(br#"{"animation":{"frames":["1"]}}"#.as_slice()),
            ),
            (
                "negative-index",
                Some(br#"{"animation":{"frames":[-1]}}"#.as_slice()),
            ),
            (
                "outside-sheet",
                Some(br#"{"animation":{"frames":[32]}}"#.as_slice()),
            ),
            (
                "bad-duration",
                Some(br#"{"animation":{"frames":[{"index":0,"time":0}]}}"#.as_slice()),
            ),
            (
                "invalid-height",
                Some(br#"{"animation":{"height":17}}"#.as_slice()),
            ),
        ] {
            let (cape, _) = textures
                .prepare(&bytes, 1, true, metadata, &cancel)
                .unwrap();
            assert!(cape.animation.is_none(), "{width}×{height}: {name}");
            let upload = cape.hd.as_ref().unwrap();
            assert_eq!((upload.width, upload.height), (width, height), "{name}");
            assert_eq!(upload.rgba.as_slice(), original.as_raw(), "{name}");
            if (width, height) == (128, 128)
                && let Some(metadata) = metadata
            {
                evidence(&format!("static-{name}.mcmeta"), metadata);
            }
        }
        println!("static {width}×{height}: full RGBA for absent metadata and ten invalid variants");
    }
}

#[test]
fn stage2_animation_budget_fallback_keeps_safe_frame_and_retries() {
    use crate::texture::cape_animation::with_animation_budget;

    let textures = Textures::default();
    let cancel = AtomicBool::new(false);
    let sheet = RgbaImage::from_fn(128, 192, |x, y| match y / 64 {
        0 => Rgba([255, 0, 0, 255]),
        1 if texture::in_elytra_uv(128, 64, x, y % 64) => Rgba([0, 255, 0, 255]),
        2 if !texture::in_elytra_uv(128, 64, x, y % 64) => Rgba([0, 0, 255, 255]),
        _ => Rgba([0, 0, 0, 0]),
    });
    let png = png(&sheet);
    let metadata = br#"{"animation":{"frames":[2,1]}}"#;
    let (fallback, _) = with_animation_budget(0, || {
        textures.prepare(&png, 1, true, Some(metadata), &cancel).unwrap()
    });
    assert!(fallback.animation.is_none());
    let hd = fallback.hd.as_ref().unwrap();
    assert_eq!((hd.width, hd.height), (128, 64));
    assert_eq!(hd.rgba.as_slice(), &sheet.as_raw()[..128 * 64 * 4]);
    assert!(!fallback.elytra_pixels);

    let (recovered, _) = textures.prepare(&png, 1, true, Some(metadata), &cancel).unwrap();
    assert!(recovered.animation.is_some());
    assert_ne!(recovered.location, fallback.location);
}

#[test]
fn stage2_valid_cape_metadata_controls_upload_frames_and_playback() {
    use crate::horizon::hd_atlas;
    use std::collections::HashSet;

    let textures = Textures::default();
    let cancel = AtomicBool::new(false);
    for width in [64, 128, 256] {
        let height = width / 2;
        let original = RgbaImage::from_fn(width, height * 3, |x, y| {
            Rgba([
                31 + (y / height) as u8 * 60,
                x as u8,
                (y % height) as u8,
                255,
            ])
        });
        let bytes = png(&original);
        let metadata = br#"{"animation":{"frametime":3,"frames":[2,{"index":0,"time":2},1]}}"#;
        let (cape, _) = textures
            .prepare(&bytes, 1, true, Some(metadata), &cancel)
            .unwrap();
        assert!(cape.animation.is_some());
        let initial = cape.hd.as_ref().unwrap();
        let frame = |index: usize| {
            let stride = (width * height * 4) as usize;
            &original.as_raw()[index * stride..(index + 1) * stride]
        };
        assert_eq!((initial.width, initial.height), (width, height));
        assert_eq!(initial.rgba.as_slice(), frame(2));

        for (meta, expected) in [
            (br#"{"animation":{}}"#.as_slice(), [0, 1, 2, 0]),
            (br#"{"animation":{"frametime":2}}"#.as_slice(), [0, 0, 1, 1]),
        ] {
            let (defaulted, _) = textures
                .prepare(&bytes, 1, true, Some(meta), &cancel)
                .unwrap();
            let animation = defaulted.animation.unwrap();
            for (tick, index) in expected.into_iter().enumerate() {
                assert_eq!(
                    animation.pixels(animation.sample(tick as u64)),
                    frame(index)
                );
            }
        }

        let revision = 290_200 + u64::from(width);
        hd_atlas::stage(&cape);
        let (slot, _) = hd_atlas::choose_slot(revision, &cape.location, |_| true).unwrap();
        let live = HashSet::from([cape.location.clone()]);
        hd_atlas::next_frame(revision, &live);
        let mut updates = Vec::new();
        for tick in 0..=8 {
            hd_atlas::animate_slots(
                revision,
                tick,
                |location| live.contains(location),
                |index, key, w, h| {
                    assert_eq!(
                        (index, key, w, h),
                        (slot, cape.location.as_str(), width, height)
                    );
                    Some(())
                },
                |(), w, h, rgba| {
                    assert_eq!((w, h), (width, height));
                    updates.push((tick, rgba));
                },
            );
        }
        assert_eq!(updates.len(), 4);
        for ((tick, pixels), (time, index)) in updates.iter().zip([(0, 2), (3, 0), (5, 1), (8, 2)])
        {
            assert_eq!(*tick, time);
            assert_eq!(pixels.as_slice(), frame(index));
            println!(
                "animated {width}×{height}: tick {tick}, frame {index}, {} RGBA bytes",
                pixels.len()
            );
            if width == 128 {
                evidence(
                    &format!("animation-128x64-tick{tick}-frame{index}.rgba"),
                    pixels,
                );
            }
        }
        if width == 128 {
            evidence("animation-128x192.png", &bytes);
            evidence("animation-128x192.png.mcmeta", metadata);
            evidence("animation-128x64-initial.rgba", &initial.rgba);
        }
    }
}

#[test]
fn two_k_skin_preserves_rgba_in_the_large_image_and_compatibility_image() {
    let translucent = [15, 30, 60, 139];
    let transparent = [91, 120, 17, 0];
    let source = RgbaImage::from_fn(2048, 2048, |_, y| {
        Rgba(if y < 1024 { translucent } else { transparent })
    });
    let budget = crate::horizon::hd_atlas::IsolatedLargeBudget::default();
    let (skin, _) = budget.run(|| {
        Textures::default()
            .prepare(&png(&source), 0, true, None, &AtomicBool::new(false))
            .unwrap()
    });
    let large = skin.hd.unwrap();
    assert_eq!((large.width, large.height), (2048, 2048));
    assert_eq!(
        (&large.rgba[..4], &skin.rgba[..4]),
        (translucent.as_slice(), translucent.as_slice())
    );
    assert_eq!(
        (&large.rgba[large.rgba.len() - 4..], &skin.rgba[skin.rgba.len() - 4..]),
        (transparent.as_slice(), transparent.as_slice())
    );
}

#[test]
fn post_preview_fractional_static_cape_preserves_original_pixels() {
    for (w, h) in [(224, 112), (288, 144)] {
        let original = patterned(w, h);
        let bytes = png(&original);
        let (cape, _) = Textures::default()
            .prepare(&bytes, 1, true, None, &AtomicBool::new(false))
            .unwrap();
        let hd = cape.hd.as_ref().expect("original static cape");
        assert_eq!((hd.width, hd.height), (w, h));
        assert_eq!(hd.rgba.as_slice(), original.as_raw());
        evidence(&format!("post-preview-{w}x{h}.png"), &bytes);
        evidence(&format!("post-preview-{w}x{h}.rgba"), &hd.rgba);
    }
}

#[test]
fn post_preview_fractional_plain_cape_pack_and_large_fallback() {
    use crate::horizon::pack_wings;
    let wings = RgbaImage::from_fn(64, 32, |x, y| Rgba([x as u8, y as u8, 55, 255]));
    evidence("post-preview-pack.png", &png(&wings));
    for (w, h) in [(224, 112), (288, 144)] {
        let mut original = RgbaImage::new(w, h);
        original.put_pixel(3, 4, Rgba([12, 34, 56, 200]));
        original.put_pixel(22 * w / 64 - 1, 17 * h / 32 - 1, Rgba([88, 99, 66, 255]));
        let bytes = png(&original);
        let (cape, _) = Textures::default()
            .prepare(&bytes, 1, true, None, &AtomicBool::new(false))
            .unwrap();
        assert!(!cape.elytra_pixels);
        let hd = cape.hd.unwrap();
        let (cw, ch, composite) = pack_wings::compose_fractional(
            &hd.rgba, (w, h), &pack_wings::pack_wing_bytes(&wings)
        ).expect("fractional pack composition");
        assert_eq!((cw, ch), (w, h));
        evidence(&format!("post-preview-plain-{w}x{h}.png"), &bytes);
        evidence(&format!("post-preview-plain-{w}x{h}-pack.rgba"), &composite);
    }
    // The newly supported fractional Cape above the atlas maximum must retain
    // the compatible fallback, while the compositor never allocates that size.
    let large = RgbaImage::from_pixel(2080, 1040, Rgba([18, 45, 66, 255]));
    let (texture, _) = Textures::default()
        .prepare(&png(&large), 1, true, None, &AtomicBool::new(false))
        .unwrap();
    let scaled = texture.hd.as_ref().expect("oversized cape retains bounded HD");
    assert_eq!((scaled.width, scaled.height), (2048, 1024));
    assert_eq!(&scaled.rgba[..4], &[18, 45, 66, 255]);
    assert_eq!(texture.rgba.len(), 64 * 64 * 4);
    assert_eq!(&texture.rgba[..4], &[18, 45, 66, 255]);
    assert!(pack_wings::compose_fractional(large.as_raw(), large.dimensions(),
        &pack_wings::pack_wing_bytes(&wings)).is_none());
}

#[test]
fn concurrent_hd_skin_requests_share_a_live_decode_and_release_pixels() {
    let textures = Textures::default();
    let cancel = AtomicBool::new(false);
    let shared = png(&RgbaImage::from_pixel(2048, 2048, Rgba([4, 148, 233, 255])));
    let ready = std::sync::Barrier::new(4);
    let decoded = std::thread::scope(|scope| {
        let requests: Vec<_> = (0..4)
            .map(|_| scope.spawn(|| {
                ready.wait();
                textures.prepare(&shared, 0, true, None, &cancel).unwrap().0
            }))
            .collect();
        requests.into_iter().map(|request| request.join().unwrap()).collect::<Vec<_>>()
    });
    let image = decoded[0].hd.as_ref().unwrap();
    let weak = Arc::downgrade(image);
    assert!(decoded.iter().all(|skin| {
        skin.hd.as_ref().is_some_and(|other| Arc::ptr_eq(image, other))
            && skin.location == decoded[0].location
    }));
    assert_eq!((image.width, image.height), (2048, 2048));
    drop(decoded);
    assert!(weak.upgrade().is_none());
    let (fresh, _) = textures.prepare(&shared, 0, true, None, &cancel).unwrap();
    assert_eq!(fresh.hd.as_ref().unwrap().width, 2048);
}

#[test]
fn distinct_two_k_skin_requests_exhaust_budget_until_final_owner_releases() {
    use crate::horizon::hd_atlas::IsolatedLargeBudget;

    let budget = IsolatedLargeBudget::default();
    let textures = Textures::default();
    let cancel = AtomicBool::new(false);
    let colors = [
        [12, 34, 56, 255],
        [61, 72, 83, 255],
        [101, 112, 123, 255],
        [141, 152, 163, 255],
        [181, 192, 203, 255],
    ];
    let images = colors.map(|color| png(&RgbaImage::from_pixel(2048, 2048, Rgba(color))));
    let prepare = |bytes: &[u8]| {
        budget.run(|| textures.prepare(bytes, 0, true, None, &cancel).unwrap().0)
    };
    let ready = std::sync::Barrier::new(4);
    let mut resident = std::thread::scope(|scope| {
        let requests: Vec<_> = images[..4]
            .iter()
            .map(|bytes| {
                let prepare = &prepare;
                let ready = &ready;
                scope.spawn(move || {
                    ready.wait();
                    prepare(bytes)
                })
            })
            .collect();
        requests
            .into_iter()
            .map(|request| request.join().unwrap())
            .collect::<Vec<_>>()
    });
    for (skin, color) in resident.iter().zip(&colors[..4]) {
        let image = skin.hd.as_ref().expect("each distinct skin fits in the 64 MiB budget");
        assert_eq!((image.width, image.height), (2048, 2048));
        assert_eq!(image.rgba.len(), 16 * 1024 * 1024);
        assert_eq!(&image.rgba[..4], color);
    }

    let check_fallback = || {
        let skin = prepare(&images[4]);
        assert!(skin.hd.is_none(), "four live images leave no space for the fifth");
        assert_eq!(skin.rgba.len(), 64 * 64 * 4);
        assert_eq!(&skin.rgba[..4], &colors[4]);
        skin
    };
    let fallback = check_fallback();
    let first_owner = resident.pop().unwrap();
    let last_owner = prepare(&images[3]);
    let shared = last_owner.hd.as_ref().unwrap();
    assert!(Arc::ptr_eq(first_owner.hd.as_ref().unwrap(), shared));
    let retired = Arc::downgrade(shared);
    std::thread::spawn(move || drop(first_owner)).join().unwrap();
    assert!(retired.upgrade().is_some());
    assert_eq!(check_fallback().location, fallback.location);

    std::thread::spawn(move || drop(last_owner)).join().unwrap();
    assert!(retired.upgrade().is_none());
    let promoted = prepare(&images[4]);
    let image = promoted.hd.as_ref().expect("retry fits after the final owner releases");
    assert_ne!(promoted.location, fallback.location);
    assert_eq!((image.width, image.height), (2048, 2048));
    assert_eq!(&image.rgba[..4], &colors[4]);
    assert!(resident.iter().all(|skin| skin.hd.is_some()));
}

#[test]
fn hd_prepare_recovers_after_budget_pressure_and_rejects_bad_png() {
    use crate::horizon::hd_atlas;
    let textures = Textures::default();
    let cancel = AtomicBool::new(false);
    let red = png(&RgbaImage::from_pixel(512, 256, Rgba([190, 8, 25, 141])));
    let green = png(&RgbaImage::from_pixel(512, 256, Rgba([9, 188, 27, 202])));
    assert!(textures.prepare(b"corrupt PNG", 1, true, None, &cancel).is_err());
    let (low, _) = hd_atlas::with_large_budget(0, || {
        textures.prepare(&red, 1, true, None, &cancel).unwrap()
    });
    assert!(low.hd.is_none());
    assert_eq!(&low.rgba[..4], &[190, 8, 25, 141]);
    std::thread::scope(|scope| {
        let first = scope.spawn(|| textures.prepare(&red, 1, true, None, &cancel).unwrap());
        let second = scope.spawn(|| textures.prepare(&green, 1, true, None, &cancel).unwrap());
        let (red, _) = first.join().unwrap();
        let (green, _) = second.join().unwrap();
        assert_ne!(red.location, low.location);
        assert_ne!(red.location, green.location);
        assert_eq!(&red.hd.unwrap().rgba[..4], &[190, 8, 25, 141]);
        assert_eq!(&green.hd.unwrap().rgba[..4], &[9, 188, 27, 202]);
    });
    let classic = png(&RgbaImage::from_pixel(64, 32, Rgba([19, 31, 55, 255])));
    let (ordinary, _) = textures.prepare(&classic, 1, true, None, &cancel).unwrap();
    assert!(ordinary.hd.is_none());
    assert_eq!(&ordinary.rgba[..4], &[19, 31, 55, 255]);
}

