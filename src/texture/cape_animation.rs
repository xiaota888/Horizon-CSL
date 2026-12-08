// SPDX-License-Identifier: GPL-3.0-only
use image::RgbaImage;
use serde::Deserialize;
use std::sync::atomic::{AtomicUsize, Ordering};

const MAX_FRAMES: usize = 32;
pub const MAX_METADATA: usize = 16 * 1024;
const MAX_PIXELS: usize = 512 * 1024;
const TOTAL_BYTES: usize = 24 * 1024 * 1024;
static LIVE_BYTES: AtomicUsize = AtomicUsize::new(0);

#[cfg(test)]
thread_local! {
    static TEST_BUDGET: std::cell::Cell<usize> = const { std::cell::Cell::new(TOTAL_BYTES) };
}

#[cfg(test)]
pub(crate) fn with_animation_budget<T>(limit: usize, action: impl FnOnce() -> T) -> T {
    struct Restore<'a>(&'a std::cell::Cell<usize>, usize);
    impl Drop for Restore<'_> {
        fn drop(&mut self) {
            self.0.set(self.1);
        }
    }
    TEST_BUDGET.with(|budget| {
        let _restore = Restore(budget, budget.replace(limit));
        action()
    })
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn live_source_bytes() -> usize {
    LIVE_BYTES.load(Ordering::Relaxed)
}

#[derive(Deserialize)]
struct Metadata {
    animation: Clip,
}

#[derive(Deserialize)]
struct Clip {
    width: Option<u32>,
    height: Option<u32>,
    frametime: Option<u16>,
    frames: Option<Vec<Frame>>,
    #[serde(default)]
    interpolate: bool,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Frame {
    Index(usize),
    Timed { index: usize, time: Option<u16> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sample {
    index: usize,
    next: usize,
    step: u16,
    duration: u16,
}

pub struct Animation {
    pub width: u32,
    pub height: u32,
    pub fractional_alpha: bool,
    pixels: Vec<u8>,
    frames: Vec<(usize, u16)>,
    total_ticks: u32,
    interpolate: bool,
}

/// A supported sheet is a single strip of 2:1 cape frames.
pub(crate) fn strip_frame_size(width: u32, height: u32) -> Option<(u32, u32)> {
    let dimensions = if matches!(width, 64 | 128 | 256)
        && height > width / 2 && height.is_multiple_of(width / 2)
    {
        (width, width / 2)
    } else if matches!(height, 32 | 64 | 128)
        && width > 2 * height && width.is_multiple_of(2 * height)
    {
        (2 * height, height)
    } else {
        return None;
    };
    let count = (width / dimensions.0) * (height / dimensions.1);
    (count <= MAX_FRAMES as u32
        && u64::from(width) * u64::from(height) <= MAX_PIXELS as u64)
        .then_some(dimensions)
}

fn png_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    let header = bytes.get(..24)?;
    if !header.starts_with(b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR") {
        return None;
    }
    let read = |i| u32::from_be_bytes([header[i], header[i + 1], header[i + 2], header[i + 3]]);
    Some((read(16), read(20)))
}

pub fn png_may_be_sheet(bytes: &[u8]) -> bool {
    png_dimensions(bytes).is_some_and(|(width, height)| strip_frame_size(width, height).is_some())
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn png_is_vertical_strip(bytes: &[u8]) -> bool {
    png_dimensions(bytes).is_some_and(|(width, height)| {
        strip_frame_size(width, height).is_some_and(|(frame_width, _)| width == frame_width)
    })
}

impl Animation {
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn contains_elytra(&self) -> bool {
        let stride = (self.width * self.height * 4) as usize;
        let mut inspected = [false; MAX_FRAMES];
        self.frames.iter().any(|&(index, _)| {
            !std::mem::replace(&mut inspected[index], true)
                && super::cape_has_elytra_pixels(
                    &self.pixels[index * stride..(index + 1) * stride], self.width, self.height,
                )
        })
    }

    pub fn from_sheet(image: RgbaImage, metadata: &[u8]) -> Option<Self> {
        Self::from_sheet_with_budget_fallback(image, metadata, &mut None)
    }

    pub(crate) fn from_sheet_with_budget_fallback(
        image: RgbaImage,
        metadata: &[u8],
        budget_fallback: &mut Option<(u32, u32)>,
    ) -> Option<Self> {
        let (sheet_width, sheet_height) = image.dimensions();
        if metadata.len() > MAX_METADATA {
            return None;
        }
        let (width, height) = strip_frame_size(sheet_width, sheet_height)?;
        let horizontal = sheet_width != width;
        let frame_count = ((sheet_width / width) * (sheet_height / height)) as usize;
        let Clip {
            width: frame_width,
            height: frame_height,
            frametime,
            frames,
            interpolate,
        } = serde_json::from_slice::<Metadata>(metadata).ok()?.animation;
        if frame_width.is_some_and(|w| w != width) || frame_height.is_some_and(|h| h != height)
            || (horizontal && (frame_width.is_none() || frame_height.is_none()))
        {
            return None;
        }
        let default_time = frametime.unwrap_or(1);
        if !(1..=1200).contains(&default_time) {
            return None;
        }
        let frames = frames.unwrap_or_else(|| (0..frame_count).map(Frame::Index).collect());
        if frames.is_empty() || frames.len() > MAX_FRAMES {
            return None;
        }
        let frames: Vec<_> = frames
            .into_iter()
            .map(|frame| {
                let (index, time) = match frame {
                    Frame::Index(index) => (index, default_time),
                    Frame::Timed { index, time } => (index, time.unwrap_or(default_time)),
                };
                (index < frame_count && (1..=1200).contains(&time)).then_some((index, time))
            })
            .collect::<Option<_>>()?;
        let total_ticks = frames.iter().map(|(_, time)| u32::from(*time)).sum();
        let mut pixels = image.into_raw();
        #[cfg(test)]
        let limit = TEST_BUDGET.with(std::cell::Cell::get);
        #[cfg(not(test))]
        let limit = TOTAL_BYTES;
        if LIVE_BYTES
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |used| {
                let next = used.checked_add(pixels.len())?;
                (next <= limit).then_some(next)
            })
            .is_err()
        {
            *budget_fallback = Some((width, height));
            return None;
        }
        if horizontal {
            // Normalize once so sampling and wing probes keep using contiguous frame slices.
            let stride = width as usize * 4;
            let row_stride = sheet_width as usize * 4;
            let mut ordered = Vec::with_capacity(pixels.len());
            for frame in 0..frame_count {
                let offset = frame * stride;
                for row in pixels.chunks_exact(row_stride) {
                    ordered.extend_from_slice(&row[offset..offset + stride]);
                }
            }
            pixels = ordered;
        }
        let fractional_alpha = pixels.chunks_exact(4).any(|p| (1..255).contains(&p[3]));
        Some(Self {
            width,
            height,
            fractional_alpha,
            pixels,
            frames,
            total_ticks,
            interpolate,
        })
    }

    pub fn sample(&self, ticks: u64) -> Sample {
        let mut tick = (ticks % u64::from(self.total_ticks)) as u16;
        for (n, &(index, duration)) in self.frames.iter().enumerate() {
            if tick < duration {
                let next = self.frames[(n + 1) % self.frames.len()].0;
                if self.interpolate && next != index && tick != 0 {
                    return Sample {
                        index,
                        next,
                        step: tick,
                        duration,
                    };
                }
                return Sample {
                    index,
                    next: index,
                    step: 0,
                    duration: 1,
                };
            }
            tick -= duration;
        }
        unreachable!("the sum of frame durations equals the loop length")
    }

    pub fn pixels(&self, sample: Sample) -> Vec<u8> {
        let len = (self.width * self.height * 4) as usize;
        let frame = |i| &self.pixels[i * len..(i + 1) * len];
        if sample.step == 0 {
            return frame(sample.index).to_vec();
        }
        let next = u32::from(sample.step);
        let total = u32::from(sample.duration);
        frame(sample.index)
            .iter()
            .zip(frame(sample.next))
            .enumerate()
            .map(|(i, (&a, &b))| {
                // Horizon's sprite animation interpolates RGB and retains the current frame's alpha.
                if i % 4 == 3 {
                    a
                } else {
                    ((u32::from(a) * (total - next) + u32::from(b) * next) / total) as u8
                }
            })
            .collect()
    }
}

impl Drop for Animation {
    fn drop(&mut self) {
        LIVE_BYTES.fetch_sub(self.pixels.len(), Ordering::Relaxed);
        #[cfg(not(target_arch = "wasm32"))]
        crate::horizon::diagnostics::released_animation();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn sheet() -> RgbaImage {
        RgbaImage::from_fn(64, 96, |_, y| Rgba([(y / 32 * 100) as u8, 0, 0, 255]))
    }

    #[test]
    fn pixel_budget_rejects_large_sheet_before_frames_are_built() {
        let max_height = 16 * 128;
        let metadata = br#"{"animation":{"frames":[0,15]}}"#;
        assert!(Animation::from_sheet(RgbaImage::new(256, max_height), metadata).is_some());
        assert!(Animation::from_sheet(RgbaImage::new(256, max_height + 128), metadata).is_none());
    }

    #[test]
    fn samples_horizontal_strip_in_metadata_order_and_retains_alpha() {
        let sheet = RgbaImage::from_fn(192, 32, |x, y| {
            Rgba([(x / 64 * 90) as u8, y as u8, (x % 64) as u8, 255 - (x / 64) as u8])
        });
        let metadata = br#"{"animation":{"width":64,"height":32,"frametime":2,"frames":[2,0,1],"interpolate":true}}"#;
        let clip = Animation::from_sheet(sheet.clone(), metadata).unwrap();
        let pixel = |ticks| clip.pixels(clip.sample(ticks))[260..264].to_vec();
        assert_eq!(pixel(0), [180, 1, 1, 253]);
        assert_eq!(pixel(1), [90, 1, 1, 253]);
        assert_eq!(pixel(2), [0, 1, 1, 255]);
        assert_eq!(pixel(6), pixel(0));
        for invalid in [
            br#"{"animation":{}}"#.as_slice(),
            br#"{"animation":{"width":64}}"#,
            br#"{"animation":{"width":128,"height":32}}"#,
            br#"{"animation":{"width":64,"height":32,"frames":[3]}}"#,
        ] {
            assert!(Animation::from_sheet(sheet.clone(), invalid).is_none());
        }
        assert!(Animation::from_sheet(RgbaImage::new(64 * 33, 32), metadata).is_none());
    }

    #[test]
    fn parses_frame_order_duration_interpolation_and_looping() {
        let clip = Animation::from_sheet(
            sheet(),
            br#"{"animation":{"width":64,"height":32,
            "frametime":3,"frames":[2,{"index":0,"time":2},1],"interpolate":true}}"#,
        )
        .unwrap();
        let red = |t| clip.pixels(clip.sample(t))[0];
        assert_eq!(
            [red(0), red(1), red(3), red(4), red(5), red(8)],
            [200, 133, 0, 50, 100, 200]
        );
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn an_embedded_wing_in_a_later_selected_frame_prevents_plain_cape_classification() {
        let mut strip = RgbaImage::new(64, 96);
        strip.put_pixel(30, 32 + 5, Rgba([0, 100, 0, 119]));
        let clip = |frames: &[u8]| Animation::from_sheet(strip.clone(), frames).unwrap();
        assert!(clip(br#"{"animation":{"frames":[2,0,1]}}"#).contains_elytra());
        assert!(!clip(br#"{"animation":{"frames":[2,0]}}"#).contains_elytra());
    }

    #[test]
    fn rejects_excess_frames_invalid_metadata_and_bad_indices() {
        assert!(
            Animation::from_sheet(RgbaImage::new(64, 33 * 32), br#"{"animation":{}}"#).is_none()
        );
        for invalid in [
            "{}",
            r#"{"animation":{"height":64}}"#,
            r#"{"animation":{"frames":[3]}}"#,
            r#"{"animation":{"frametime":0}}"#,
            r#"{"animation":{"frames":[]}}"#,
        ] {
            assert!(
                Animation::from_sheet(sheet(), invalid.as_bytes()).is_none(),
                "{invalid}"
            );
        }
    }

    #[test]
    fn rejects_invalid_default_frame_time_even_when_all_frames_override_it() {
        let metadata = [
            br#"{"animation":{"frametime":0,"frames":[{"index":0,"time":1}]}}"#.as_slice(),
            br#"{"animation":{"frametime":1201,"frames":[{"index":0,"time":1}]}}"#,
        ];
        assert_eq!(
            metadata.map(|bytes| Animation::from_sheet(sheet(), bytes).is_none()),
            [true, true]
        );
    }
}
