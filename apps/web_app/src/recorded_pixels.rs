//! Bounded PNG handling shared by the Windows recorder and saved review readers.
#[cfg(any(windows, test))]
use base64::{engine::general_purpose::STANDARD, Engine};
use png::{BitDepth, ColorType, Decoder, Limits, OutputInfo};
use std::io::Cursor;

const MAX_IMAGE_BYTES: usize = 4 * 1024 * 1024;
pub(crate) const MAX_RASTER_BYTES: usize = 16 * 1024 * 1024;
pub(crate) const GUTTER: usize = 24;

#[cfg(any(windows, test))]
fn image_bytes(image: &str) -> Result<Vec<u8>, String> {
    if image.len() > MAX_IMAGE_BYTES {
        return Err("Focused image exceeds the visual input budget".into());
    }
    STANDARD
        .decode(image)
        .map_err(|_| "Invalid focused image encoding".into())
}

#[cfg(any(windows, test))]
pub(crate) fn read_image(image: &str) -> Result<(Vec<u8>, OutputInfo), String> {
    decode_png(&image_bytes(image)?)
}

fn decode_png(bytes: &[u8]) -> Result<(Vec<u8>, OutputInfo), String> {
    bounded_raster(bytes)?.ok_or_else(|| "Focused PNG exceeds its raster budget".into())
}

/// Return the size of the complete, bounded review PNG, including offscreen content.
/// A header alone cannot establish that the saved page can be displayed.
pub(crate) fn review_dimensions(bytes: &[u8]) -> Result<(u32, u32), String> {
    let (_, info) = decode_png(bytes)?;
    image_channels(&info)?;
    Ok((info.width, info.height))
}

fn bounded_raster(bytes: &[u8]) -> Result<Option<(Vec<u8>, OutputInfo)>, String> {
    if bytes.len() > MAX_IMAGE_BYTES / 4 * 3 {
        return Err("Focused image exceeds the visual input budget".into());
    }
    let mut decoder = Decoder::new(Cursor::new(bytes));
    decoder.set_limits(Limits {
        bytes: MAX_RASTER_BYTES,
    });
    let mut reader = decoder.read_info().map_err(|_| "Invalid focused PNG")?;
    if reader.info().animation_control.is_some() || reader.info().bit_depth != BitDepth::Eight {
        return Err("Focused PNG must be a still image with 8-bit samples".into());
    }
    let size = reader.output_buffer_size().ok_or("Invalid PNG size")?;
    if size > MAX_RASTER_BYTES {
        return Ok(None);
    }
    let mut pixels = vec![0; size];
    let info = reader
        .next_frame(&mut pixels)
        .map_err(|_| "Cannot decode focused PNG pixels")?;
    reader.finish().map_err(|_| "Incomplete focused PNG")?;
    Ok(Some((pixels, info)))
}

#[cfg(any(windows, test))]
pub(crate) fn write_image(
    pixels: &[u8],
    width: u32,
    height: u32,
    color_type: ColorType,
) -> Result<String, String> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, width, height);
    encoder.set_color(color_type);
    let mut writer = encoder
        .write_header()
        .map_err(|_| "Cannot encode focused PNG")?;
    writer
        .write_image_data(pixels)
        .map_err(|_| "Cannot write focused PNG pixels")?;
    writer.finish().map_err(|_| "Cannot finish focused PNG")?;
    let image = STANDARD.encode(bytes);
    if image.len() > MAX_IMAGE_BYTES {
        return Err("Focused image exceeds the visual input budget".into());
    }
    Ok(image)
}

pub(crate) fn image_channels(info: &OutputInfo) -> Result<usize, String> {
    match info.color_type {
        ColorType::Rgb => Ok(3),
        ColorType::Rgba => Ok(4),
        _ => Err("Focused PNG must be RGB or RGBA".into()),
    }
}

/// Preserve every printed pixel while shortening a dominant, completely
/// white interior gap for a second read. Keep more separation than any
/// other interior gap. The original image remains authoritative for phase.
fn compact_review(pixels: &[u8], info: &OutputInfo) -> Option<(Vec<u8>, u32, u32)> {
    let channels = image_channels(info).ok()?;
    let (width, height) = (info.width as usize, info.height as usize);
    let mut previous = None;
    let (mut widest, mut second, mut end) = (0, 0, 0);
    for (y, line) in pixels.chunks_exact(info.line_size).enumerate() {
        // Count alpha too. A transparent sample is never safe to remove.
        if line.iter().all(|&b| b == 255) {
            continue;
        }
        if let Some(prev) = previous {
            let gap = y - prev - 1;
            if gap > widest {
                (widest, second, end) = (gap, widest, y);
            } else {
                second = second.max(gap);
            }
        }
        previous = Some(y);
    }
    let keep = (second + GUTTER).max(4 * GUTTER);
    if widest <= height / 2 || widest <= keep {
        return None;
    }
    // Align the secondary copy with the installed projector's merged grid.
    // The right and bottom padding are white. Never resample text.
    let skipped = widest - keep;
    let w = width.next_multiple_of(28);
    let h = (height - skipped).next_multiple_of(28);
    if w * h >= width * height || w * h * channels > MAX_RASTER_BYTES {
        return None;
    }
    let mut output = vec![255; w * h * channels];
    for (y, row) in pixels.chunks_exact(info.line_size).enumerate() {
        if (end - skipped..end).contains(&y) {
            continue;
        }
        let dest = (if y < end { y } else { y - skipped }) * w * channels;
        output[dest..dest + info.line_size].copy_from_slice(row);
    }
    Some((output, w as u32, h as u32))
}

#[cfg(any(windows, test))]
pub(crate) fn compact_summary(source: &str) -> Result<Option<(String, String)>, String> {
    let bytes = image_bytes(source)?;
    let Some((pixels, info)) = bounded_raster(&bytes)? else {
        return Ok(None);
    };
    compact_review(&pixels, &info)
        .map(|(data, w, h)| {
            let image = write_image(&data, w, h, info.color_type)?;
            Ok((image, waypoint_domain::sha256_hex(&bytes)))
        })
        .transpose()
}

/// Check the archived second read against the exact PNG samples of the original.
pub(crate) fn verify_compact_summary(source: &[u8], copy: &[u8]) -> Result<(u32, u32), String> {
    let (pixels, info) = decode_png(source)?;
    let (expected, width, height) =
        compact_review(&pixels, &info).ok_or("The saved page has no dominant white gap")?;
    let (actual, size) = decode_png(copy)?;
    if (size.width, size.height) != (width, height)
        || size.color_type != info.color_type
        || expected != actual
    {
        return Err("The reading copy differs from the original page".into());
    }
    Ok((info.width, info.height))
}

/// Make small summary text legible without selecting rows or guessing labels.
/// Only entirely white outside margins may be trimmed. Include every other
/// sample, even a single near-white pixel, and retain the original separately.
#[cfg(any(windows, test))]
pub(crate) fn zoom_summary(source: &str) -> Result<Option<String>, String> {
    // The full screenshot can fit the reader even if a decoded working
    // copy would exceed the transform's budget. Keep the original in that case.
    let Some(raster) = bounded_raster(&image_bytes(source)?)? else {
        return Ok(None);
    };
    aligned_summary(raster)?
        .map(|(aligned, info)| double_pixels(&aligned, &info))
        .transpose()
}

fn aligned_summary(
    (pixels, mut info): (Vec<u8>, OutputInfo),
) -> Result<Option<(Vec<u8>, OutputInfo)>, String> {
    let channels = image_channels(&info)?;
    let (mut left, mut top) = (info.width as usize, info.height as usize);
    let (mut right, mut bottom) = (0, 0);
    for (y, row) in pixels.chunks_exact(info.line_size).enumerate() {
        for (x, pixel) in row.chunks_exact(channels).enumerate() {
            if pixel.iter().any(|&v| v != 255) {
                left = left.min(x);
                top = top.min(y);
                right = right.max(x + 1);
                bottom = y + 1;
            }
        }
    }
    if right == 0 {
        return Ok(None);
    }
    let width = (right - left + 2 * GUTTER).next_multiple_of(32);
    let height = (bottom - top + 2 * GUTTER).next_multiple_of(32);
    if width / 32 * (height / 32) > 1024 / 4 {
        return Ok(None);
    }
    let mut aligned = vec![255; width * height * channels];
    for y in top..bottom {
        let start = y * info.line_size + left * channels;
        let dest = ((y - top + GUTTER) * width + GUTTER) * channels;
        let len = (right - left) * channels;
        aligned[dest..dest + len].copy_from_slice(&pixels[start..start + len]);
    }
    info.width = width as u32;
    info.height = height as u32;
    info.line_size = width * channels;
    Ok(Some((aligned, info)))
}

#[cfg(any(windows, test))]
pub(crate) fn double_pixels(pixels: &[u8], info: &OutputInfo) -> Result<String, String> {
    let output = doubled_samples(pixels, info)?;
    write_image(&output, info.width * 2, info.height * 2, info.color_type)
}

fn doubled_samples(pixels: &[u8], info: &OutputInfo) -> Result<Vec<u8>, String> {
    let channels = image_channels(info)?;
    let size = pixels
        .len()
        .checked_mul(4)
        .filter(|&n| n <= MAX_RASTER_BYTES)
        .ok_or("Enlarged image exceeds its raster budget")?;
    let mut output = Vec::with_capacity(size);
    for row in pixels.chunks_exact(info.line_size) {
        let start = output.len();
        for pixel in row.chunks_exact(channels) {
            output.extend_from_slice(pixel);
            output.extend_from_slice(pixel);
        }
        output.extend_from_within(start..);
    }
    Ok(output)
}

/// Check the exact projection used by the model, independent of PNG compression.
/// The caller has already checked both file identities and their joint byte budget.
pub(crate) fn verify_summary_zoom(original: &[u8], enlarged: &[u8]) -> Result<(), String> {
    let (aligned, info) =
        aligned_summary(decode_png(original)?)?.ok_or("The original review cannot be enlarged")?;
    let (visible, actual) = decode_png(enlarged)?;
    if actual.width != 2 * info.width
        || actual.height != 2 * info.height
        || actual.color_type != info.color_type
        || visible != doubled_samples(&aligned, &info)?
    {
        return Err("The enlarged review differs from the original screenshot".into());
    }
    Ok(())
}
