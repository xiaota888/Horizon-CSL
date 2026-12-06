// SPDX-License-Identifier: GPL-3.0-only
pub fn cases() -> Vec<(&'static str, usize, usize, Vec<u8>)> {
    [
        "empty",
        "solid",
        "contour",
        "hole",
        "checker",
        "vertical",
        "horizontal",
        "random-alpha",
        "isolated",
        "max-checker",
    ]
    .into_iter()
    .enumerate()
    .map(|(kind, label)| {
        let width = if kind == 9 { 48 } else { 32 };
        let height = 48;
        let mut pixels = vec![0; 256 * 256 * 4];
        let mut seed = 0x51783945u32;
        for y in 0..height {
            for x in 0..width {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                let painted = match kind {
                    0 => false,
                    1 => true,
                    2 => (4..width - 4).contains(&x) && (6..height - 6).contains(&y) && x + y > 18,
                    3 => x != width / 2 || y != height / 2,
                    4 | 9 => (x + y) % 2 == 0,
                    5 => x % 2 == 0,
                    6 => y % 2 == 0,
                    7 => true,
                    _ => x % 5 == 0 && y % 7 == 0,
                };
                let alpha = if kind == 7 {
                    (seed >> 24) as u8
                } else if painted {
                    255
                } else {
                    0
                };
                pixels[(y * 256 + x) * 4 + 3] = alpha;
            }
        }
        (label, width, height, pixels)
    })
    .collect()
}
