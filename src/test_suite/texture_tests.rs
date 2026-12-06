use horizon_csl::texture;
use image::{Rgba, RgbaImage};
fn png(img: &RgbaImage) -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}
#[test]
fn decodes_png_and_rejects_garbage() {
    assert_eq!(
        texture::decode(&png(&RgbaImage::new(64, 64)))
            .unwrap()
            .dimensions(),
        (64, 64)
    );
    assert!(texture::decode(b"not png").is_err());
}
#[test]
fn animated_png_retains_its_static_default_image_and_gif_is_rejected() {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let apng = STANDARD.decode(concat!(
        "iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAYAAABytg0kAAAACGFjVEwAAAACAAAAAPONk3AAAAAa",
        "ZmNUTAAAAAAAAAACAAAAAgAAAAAAAAAAAAAAAQAA2WEaUQAAABVJREFUeJxjFFTQL2dgYGBgAhEg",
        "DAAMmgDbP0miqQAAABpmY1RMAAAAAQAAAAIAAAACAAAAAAAAAAAAAAABAABCEvCFAAAAGWZkQVQA",
        "AAACeJxjTAr3+c/AwMDABCJAGAAejgIIot3fVwAAAABJRU5ErkJggg=="
    )).unwrap();
    let gif = STANDARD.decode(
        "R0lGODdhAgACAIEAABEgLwAAAAAAAAAAACwAAAAAAgACAAAIBgABCAQQEAAh+QQBAAABACwAAAAAAgACAIFiV0wAAAAAAAAAAAAIBgABCAQQEAA7"
    ).unwrap();
    assert_eq!(texture::decode(&apng).unwrap(), RgbaImage::from_pixel(2, 2, Rgba([17, 32, 47, 119])));
    assert!(!texture::cape_animation::png_may_be_sheet(&apng));
    assert!(texture::decode(&gif).is_err());
}
#[test]
fn legacy_uv_faces_are_mirrored_into_left_limbs() {
    let mut img = RgbaImage::new(64, 32);
    img.put_pixel(0, 20, Rgba([1, 2, 3, 255]));
    let converted = texture::skin(img, true).unwrap();
    assert_eq!(converted.dimensions(), (64, 64));
    assert_eq!(converted.get_pixel(27, 52), &Rgba([1, 2, 3, 255]));
}
#[test]
fn transparent_regions_and_auto_model_match_csl_rules() {
    let mut img = RgbaImage::from_pixel(64, 64, Rgba([12, 20, 30, 255]));
    img.put_pixel(1, 1, Rgba([12, 20, 30, 48]));
    assert!(texture::slim(&img));
    img.put_pixel(54, 20, Rgba([1, 2, 3, 255]));
    assert!(!texture::slim(&img));
    assert_eq!(
        texture::skin(img.clone(), true).unwrap().get_pixel(1, 1)[3],
        48
    );
    assert_eq!(texture::skin(img, false).unwrap().get_pixel(1, 1)[3], 255);
    let solid = texture::skin(
        RgbaImage::from_pixel(128, 128, Rgba([255, 255, 255, 255])),
        true,
    )
    .unwrap();
    assert_eq!(solid.get_pixel(0, 0)[3], 0);
    assert_eq!(solid.dimensions(), (128, 128));
}
#[test]
fn optifine_cape_is_padded_without_stretching_uv() {
    let img = RgbaImage::from_pixel(92, 44, Rgba([1, 2, 3, 90]));
    let cape = texture::cape(img).unwrap();
    assert_eq!(cape.dimensions(), (128, 64));
    assert_eq!(cape.get_pixel(91, 43), &Rgba([1, 2, 3, 90]));
    assert_eq!(cape.get_pixel(127, 63)[3], 0);
}
#[test]
fn malformed_dimensions_are_rejected() {
    assert!(texture::skin(RgbaImage::new(63, 64), true).is_err());
    assert!(texture::skin(RgbaImage::new(64, 63), true).is_err());
    assert!(texture::decode(&png(&RgbaImage::new(4097, 1))).is_err());
}

#[test]
fn plain_cape_and_wing_texture_are_distinguished_at_hd_scale() {
    for scale in [1, 2, 4] {
        let mut cape = RgbaImage::from_pixel(64 * scale, 32 * scale, Rgba([40, 50, 60, 255]));
        assert!(!texture::cape_has_elytra(&cape));
        cape.put_pixel(30 * scale, 10 * scale, Rgba([1, 2, 3, 255]));
        assert!(texture::cape_has_elytra(&cape));
    }
}
