// SPDX-License-Identifier: GPL-3.0-only
use crate::error::{Error, Result};
use image::{GenericImage, ImageReader, RgbaImage};
use std::io::Cursor;

pub mod cape_animation;

pub const MAX_BYTES: usize = 16 * 1024 * 1024;
pub(crate) const PNG_SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
pub fn decode(bytes: &[u8]) -> Result<RgbaImage> {
    if bytes.len() > MAX_BYTES || !bytes.starts_with(PNG_SIGNATURE) {
        return Err(Error::Invalid("PNG 格式错误或超过 16 MiB".into()));
    }
    let mut reader = ImageReader::with_format(Cursor::new(bytes), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    Ok(reader.decode()?.into_rgba8())
}

/// 移植 CSL FakeSkinBuffer 的旧版 UV 镜像和透明区域规则，保留原始高清尺寸。
pub fn skin(image: RgbaImage, transparent: bool) -> Result<RgbaImage> {
    let (w, h) = image.dimensions();
    if w < 64 || w > 4096 || w % 64 != 0 || (h != w && h * 2 != w) {
        return Err(Error::Invalid("皮肤必须是 64×64 或 64×32 的整数倍".into()));
    }
    let ratio = w / 64;
    let mut out = if h == w {
        image
    } else {
        // Legacy UV mirroring starts from an exact copy, before applying transparency rules.
        let mut out = RgbaImage::new(w, w);
        out.copy_from(&image, 0, 0)?;
        for (sx, sy, ox, oy, rw, rh) in [
            (4, 16, 16, 32, 4, 4),
            (8, 16, 16, 32, 4, 4),
            (0, 20, 24, 32, 4, 12),
            (4, 20, 16, 32, 4, 12),
            (8, 20, 8, 32, 4, 12),
            (12, 20, 16, 32, 4, 12),
            (44, 16, -8, 32, 4, 4),
            (48, 16, -8, 32, 4, 4),
            (40, 20, 0, 32, 4, 12),
            (44, 20, -8, 32, 4, 12),
            (48, 20, -16, 32, 4, 12),
            (52, 20, -8, 32, 4, 12),
        ] {
            for y in 0..rh * ratio as i32 {
                for x in 0..rw * ratio as i32 {
                    let s = (sx * ratio as i32 + x, sy * ratio as i32 + y);
                    let d = (
                        (sx + ox + rw) * ratio as i32 - 1 - x,
                        (sy + oy) * ratio as i32 + y,
                    );
                    out.put_pixel(
                        d.0 as u32,
                        d.1 as u32,
                        *image.get_pixel(s.0 as u32, s.1 as u32),
                    );
                }
            }
        }
        out
    };
    for rect in [
        (0, 0, 32, 16),
        (16, 16, 40, 32),
        (40, 16, 56, 32),
        (0, 16, 16, 32),
        (32, 48, 48, 64),
        (16, 48, 32, 64),
    ] {
        alpha_region(&mut out, rect, ratio, !transparent);
    }
    for rect in [
        (32, 0, 64, 16),
        (16, 32, 40, 48),
        (40, 32, 56, 48),
        (0, 32, 16, 48),
        (48, 48, 64, 64),
        (0, 48, 16, 64),
    ] {
        alpha_region(&mut out, rect, ratio, false);
    }
    Ok(out)
}

fn alpha_region(img: &mut RgbaImage, (x0, y0, x1, y1): (u32, u32, u32, u32), r: u32, opaque: bool) {
    let first = *img.get_pixel(x0 * r, y0 * r);
    let filled = (first.0 == [0, 0, 0, 255] || first.0 == [255, 255, 255, 255])
        && (x0 * r..x1 * r).all(|x| (y0 * r..y1 * r).all(|y| *img.get_pixel(x, y) == first));
    if opaque || filled {
        for x in x0 * r..x1 * r {
            for y in y0 * r..y1 * r {
                img.get_pixel_mut(x, y)[3] = if opaque { 255 } else { 0 };
            }
        }
    }
}

pub fn slim(image: &RgbaImage) -> bool {
    if image.width() < 64 || image.height() < 32 {
        return false;
    }
    let r = image.width() / 64;
    let bg = *image.get_pixel(63 * r, 20 * r);
    (54 * r..=55 * r).all(|x| {
        (20 * r..=31 * r).all(|y| {
            let pixel = *image.get_pixel(x, y);
            if bg[3] == 0 {
                pixel[3] == 0
            } else {
                pixel == bg
            }
        })
    })
}

pub fn cape(image: RgbaImage) -> Result<RgbaImage> {
    let (w, h) = image.dimensions();
    if w > 0 && w % 46 == 0 && h == 22 * (w / 46) {
        let mut out = RgbaImage::new(64 * (w / 46), 32 * (w / 46));
        image::imageops::overlay(&mut out, &image, 0, 0);
        return Ok(out);
    }
    if w >= 64 && w % 64 == 0 && h >= 32 && h % 32 == 0 {
        Ok(image)
    } else {
        Err(Error::Invalid("披风/鞘翅纹理尺寸无效".into()))
    }
}

/// 静态披风允许 2:1 的细分尺寸，以及原宽度对齐的独立高度。
pub(crate) fn java_static_cape_layout(size: (u32, u32)) -> bool {
    let (width, height) = size;
    (64..=4096).contains(&width)
        && (32..=4096).contains(&height)
        && ((width % 8 == 0 && height == width / 2)
            || (width % 64 == 0 && height % 16 == 0))
}

/// Horizon 原生 64×64 槽位及原生 3D 皮肤外层使用的回退像素。
pub fn atlas_image(image: &RgbaImage, is_cape: bool) -> Vec<u8> {
    let h = if is_cape { 32 } else { 64 };
    let mut pixels =
        image::imageops::resize(image, 64, h, image::imageops::FilterType::Nearest).into_raw();
    pixels.resize(64 * 64 * 4, 0);
    pixels
}
pub fn cape_has_elytra(image: &RgbaImage) -> bool {
    cape_has_elytra_pixels(image.as_raw(), image.width(), image.height())
}

pub(crate) fn cape_has_elytra_pixels(rgba: &[u8], width: u32, height: u32) -> bool {
    if width < 64 || height < 32 {
        return false;
    }
    let pixel = |x, y| {
        let i = ((y * width + x) * 4) as usize;
        &rgba[i..i + 4]
    };
    let background = pixel(width - 1, height - 1);
    let x0 = (22 * width).div_ceil(64);
    let x1 = (46 * width).div_ceil(64);
    let y1 = (22 * height).div_ceil(32);
    for x in x0..x1 {
        for y in 0..y1 {
            if !in_elytra_uv(width, height, x, y) {
                continue;
            }
            let pixel = pixel(x, y);
            if if background[3] == 0 {
                pixel[3] != 0
            } else {
                pixel != background
            } {
                return true;
            }
        }
    }
    false
}

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub(crate) fn in_elytra_uv(width: u32, height: u32, x: u32, y: u32) -> bool {
    ((22 * width).div_ceil(64)..(46 * width).div_ceil(64)).contains(&x)
        && y < (22 * height).div_ceil(32)
        && (y >= (2 * height).div_ceil(32)
            || ((24 * width).div_ceil(64)..(44 * width).div_ceil(64)).contains(&x))
}
