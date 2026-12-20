use std::io::{self, Read};

use image::{DynamicImage, GrayImage, RgbImage};
use pixcore_rs::compute::{Kernel, run};
use revayat_ir::ir::sha256_reader;

use crate::{IoError, geometry::validate_pixels, inputs::MAX_PAGE_PIXELS, invalid};

/// Refuse source sample formats that cannot be preserved in a PNG processing artifact.
pub fn validate_preservation_image(image: &DynamicImage) -> Result<(), IoError> {
    if !matches!(
        image,
        DynamicImage::ImageLuma8(_)
            | DynamicImage::ImageLumaA8(_)
            | DynamicImage::ImageRgb8(_)
            | DynamicImage::ImageRgba8(_)
            | DynamicImage::ImageLuma16(_)
            | DynamicImage::ImageLumaA16(_)
            | DynamicImage::ImageRgb16(_)
            | DynamicImage::ImageRgba16(_)
    ) {
        return Err(invalid(format!(
            "Native pixel preservation requires 8-bit or 16-bit integer samples; {:?} cannot be processed losslessly",
            image.color()
        )));
    }
    validate_pixels(image.width(), image.height(), MAX_PAGE_PIXELS)
}

enum Samples<'a> {
    Eight(&'a [u8]),
    Sixteen(&'a [u16]),
}

struct NativeImage<'a> {
    samples: Samples<'a>,
    channels: usize,
}

impl<'a> NativeImage<'a> {
    fn new(image: &'a DynamicImage) -> Result<Self, IoError> {
        validate_preservation_image(image)?;
        let (samples, channels) = match image {
            DynamicImage::ImageLuma8(data) => (Samples::Eight(data.as_raw()), 1),
            DynamicImage::ImageLumaA8(data) => (Samples::Eight(data.as_raw()), 2),
            DynamicImage::ImageRgb8(data) => (Samples::Eight(data.as_raw()), 3),
            DynamicImage::ImageRgba8(data) => (Samples::Eight(data.as_raw()), 4),
            DynamicImage::ImageLuma16(data) => (Samples::Sixteen(data.as_raw()), 1),
            DynamicImage::ImageLumaA16(data) => (Samples::Sixteen(data.as_raw()), 2),
            DynamicImage::ImageRgb16(data) => (Samples::Sixteen(data.as_raw()), 3),
            DynamicImage::ImageRgba16(data) => (Samples::Sixteen(data.as_raw()), 4),
            _ => return Err(invalid("Unsupported native image samples")),
        };
        Ok(Self { samples, channels })
    }

    fn rgba16(&self, index: usize) -> [u16; 4] {
        let offset = index * self.channels;
        let sample = |channel| match &self.samples {
            Samples::Eight(data) => u16::from(data[offset + channel]) * 257,
            Samples::Sixteen(data) => data[offset + channel],
        };
        match self.channels {
            1 => [sample(0), sample(0), sample(0), u16::MAX],
            2 => [sample(0), sample(0), sample(0), sample(1)],
            3 => [sample(0), sample(1), sample(2), u16::MAX],
            _ => [sample(0), sample(1), sample(2), sample(3)],
        }
    }
}

struct SampleBytes<I>(I);

impl<I: Iterator<Item = u8>> Read for SampleBytes<I> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let mut count = 0;
        for (byte, sample) in out.iter_mut().zip(&mut self.0) {
            *byte = sample;
            count += 1;
        }
        Ok(count)
    }
}

/// Hash the dimensions, layout and unconverted samples in a platform-independent format.
pub(crate) fn native_pixel_digest(image: &DynamicImage) -> Result<String, IoError> {
    let native = NativeImage::new(image)?;
    let depth = match &native.samples {
        Samples::Eight(_) => 8,
        Samples::Sixteen(_) => 16,
    };
    // The four layouts have distinct channel counts: Gray, Gray+Alpha, RGB and RGBA.
    let layout = [depth, native.channels as u8];
    let width = image.width().to_be_bytes();
    let height = image.height().to_be_bytes();
    let header = b"revayat:native-pixels:v1\0"
        .as_slice()
        .chain(layout.as_slice())
        .chain(width.as_slice())
        .chain(height.as_slice());
    let digest = match native.samples {
        Samples::Eight(samples) => sha256_reader(header.chain(samples)),
        Samples::Sixteen(samples) => {
            let bytes = SampleBytes(samples.iter().flat_map(|sample| sample.to_be_bytes()));
            sha256_reader(header.chain(bytes))
        }
    };
    Ok(digest?)
}

fn rgb8_sample(value: u16) -> u8 {
    // Match image's rounded u16-to-u8 conversion without allocating an RGB8 copy.
    ((u32::from(value) + 128) / 257) as u8
}

fn replace_color<T>(
    samples: &mut [T],
    index: usize,
    channels: usize,
    original: [u16; 4],
    edited: &[u8],
    convert: impl Fn(u8) -> T,
) {
    let colors = if channels <= 2 { 1 } else { 3 };
    for channel in 0..colors {
        if rgb8_sample(original[channel]) != edited[channel] {
            samples[index * channels + channel] = convert(edited[channel]);
        }
    }
}

/// Composite authorized RGB8 edits into an exact copy of the native source samples.
///
/// A nonzero mask value permits edits; RGB8 blending is already complete when this is
/// called. Unchanged color channels retain their exact source values even inside the
/// mask, and alpha is always retained. A colored grayscale edit promotes the result
/// to RGB/RGBA at the original bit depth, preserving every unedited grayscale value.
pub fn compose_original(
    original: &DynamicImage,
    edited: &RgbImage,
    allowed: &GrayImage,
) -> Result<DynamicImage, IoError> {
    let native = NativeImage::new(original)?;
    if (original.width(), original.height()) != edited.dimensions()
        || edited.dimensions() != allowed.dimensions()
    {
        return Err(invalid(
            "Native composition requires matching page and mask dimensions",
        ));
    }
    let count = (u64::from(original.width()) * u64::from(original.height())) as usize;
    let width = original.width() as usize;
    let promote = native.channels <= 2
        && run(
            Kernel::Promote,
            width,
            edited.as_raw(),
            &[],
            allowed.as_raw(),
            0,
        )
        .map(|bytes| bytes[0] != 0)
        .unwrap_or_else(|| {
            (0..count).any(|index| {
                let color = &edited.as_raw()[index * 3..index * 3 + 3];
                allowed.as_raw()[index] != 0 && (color[0] != color[1] || color[1] != color[2])
            })
        });
    let mut output = if promote {
        match original {
            DynamicImage::ImageLuma8(_) => DynamicImage::ImageRgb8(original.to_rgb8()),
            DynamicImage::ImageLumaA8(_) => DynamicImage::ImageRgba8(original.to_rgba8()),
            DynamicImage::ImageLuma16(_) => DynamicImage::ImageRgb16(original.to_rgb16()),
            DynamicImage::ImageLumaA16(_) => DynamicImage::ImageRgba16(original.to_rgba16()),
            _ => original.clone(),
        }
    } else {
        original.clone()
    };
    let channels = usize::from(output.color().channel_count());
    let wide = usize::from(output.color().bytes_per_pixel()) > channels;
    let format = channels + if wide { 16 } else { 0 };
    let kernel = if format == 3 {
        Kernel::Replace
    } else {
        Kernel::Native
    };
    if let Some(bytes) = run(
        kernel,
        width,
        output.as_bytes(),
        edited.as_raw(),
        allowed.as_raw(),
        format,
    ) {
        let destination: &mut [u8] = match &mut output {
            DynamicImage::ImageLuma8(data) => data.as_mut(),
            DynamicImage::ImageLumaA8(data) => data.as_mut(),
            DynamicImage::ImageRgb8(data) => data.as_mut(),
            DynamicImage::ImageRgba8(data) => data.as_mut(),
            DynamicImage::ImageLuma16(data) => bytemuck::cast_slice_mut(data.as_mut()),
            DynamicImage::ImageLumaA16(data) => bytemuck::cast_slice_mut(data.as_mut()),
            DynamicImage::ImageRgb16(data) => bytemuck::cast_slice_mut(data.as_mut()),
            DynamicImage::ImageRgba16(data) => bytemuck::cast_slice_mut(data.as_mut()),
            _ => return Err(invalid("Unsupported native image samples")),
        };
        destination.copy_from_slice(&bytes);
        return Ok(output);
    }
    for index in 0..count {
        if allowed.as_raw()[index] == 0 {
            continue;
        }
        let color = &edited.as_raw()[index * 3..index * 3 + 3];
        let before = native.rgba16(index);
        let same = (0..3).all(|channel| rgb8_sample(before[channel]) == color[channel]);
        if same {
            continue;
        }
        match &mut output {
            DynamicImage::ImageLuma8(data) => {
                replace_color(data.as_mut(), index, 1, before, color, |v| v)
            }
            DynamicImage::ImageLumaA8(data) => {
                replace_color(data.as_mut(), index, 2, before, color, |v| v)
            }
            DynamicImage::ImageRgb8(data) => {
                replace_color(data.as_mut(), index, 3, before, color, |v| v)
            }
            DynamicImage::ImageRgba8(data) => {
                replace_color(data.as_mut(), index, 4, before, color, |v| v)
            }
            DynamicImage::ImageLuma16(data) => {
                replace_color(data.as_mut(), index, 1, before, color, |v| {
                    u16::from(v) * 257
                })
            }
            DynamicImage::ImageLumaA16(data) => {
                replace_color(data.as_mut(), index, 2, before, color, |v| {
                    u16::from(v) * 257
                })
            }
            DynamicImage::ImageRgb16(data) => {
                replace_color(data.as_mut(), index, 3, before, color, |v| {
                    u16::from(v) * 257
                })
            }
            DynamicImage::ImageRgba16(data) => {
                replace_color(data.as_mut(), index, 4, before, color, |v| {
                    u16::from(v) * 257
                })
            }
            _ => return Err(invalid("Unsupported native image samples")),
        }
    }
    Ok(output)
}

/// Count exact sample changes outside the mask, including alpha and hidden colors.
///
/// Integer samples are normalized to RGBA16 without rounding. Grayscale replication
/// and exact 8-to-16-bit expansion compare equal; lost low bits and lost alpha do not.
/// This reads native buffers directly instead of allocating full-page RGBA16 copies.
pub fn count_changed_outside_mask(
    original: &DynamicImage,
    candidate: &DynamicImage,
    allowed: &GrayImage,
) -> Result<u64, IoError> {
    let before = NativeImage::new(original)?;
    let after = NativeImage::new(candidate)?;
    let dimensions = (original.width(), original.height());
    if dimensions != (candidate.width(), candidate.height()) || dimensions != allowed.dimensions() {
        return Err(invalid(
            "Native comparison requires matching page and mask dimensions",
        ));
    }
    let count = (u64::from(original.width()) * u64::from(original.height())) as usize;
    if original.color() == candidate.color()
        && let Some(bytes) = run(
            Kernel::OutsideSamples,
            dimensions.0 as usize,
            original.as_bytes(),
            candidate.as_bytes(),
            allowed.as_raw(),
            original.color().bytes_per_pixel() as usize,
        )
    {
        return Ok(u64::from(u32::from_le_bytes(
            bytes[..4].try_into().unwrap(),
        )));
    }
    Ok((0..count)
        .filter(|&index| {
            allowed.as_raw()[index] == 0 && before.rgba16(index) != after.rgba16(index)
        })
        .count() as u64)
}

pub(crate) fn same_sample_depth_and_alpha(
    original: &DynamicImage,
    candidate: &DynamicImage,
) -> Result<bool, IoError> {
    let before = NativeImage::new(original)?;
    let after = NativeImage::new(candidate)?;
    let size = (original.width(), original.height());
    if size != (candidate.width(), candidate.height())
        || std::mem::discriminant(&before.samples) != std::mem::discriminant(&after.samples)
        || before.channels.is_multiple_of(2) != after.channels.is_multiple_of(2)
    {
        return Ok(false);
    }
    let count = (u64::from(size.0) * u64::from(size.1)) as usize;
    Ok(!before.channels.is_multiple_of(2)
        || (0..count).all(|index| before.rgba16(index)[3] == after.rgba16(index)[3]))
}
