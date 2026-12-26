use base64::{engine::general_purpose::STANDARD, Engine};
use png::{BitDepth, ColorType, Decoder, Encoder, Limits, OutputInfo};
use std::io::Cursor;

const MAX_IMAGE_BYTES: usize = 4 * 1024 * 1024;
const MAX_RASTER_BYTES: usize = 16 * 1024 * 1024;
const GUTTER: usize = 24;

struct Region {
    left: usize,
    top: usize,
    right: usize,
    bottom: usize,
}

impl Region {
    fn from_bounds(bounds: [f64; 4], size: &OutputInfo) -> Result<Self, String> {
        let [left, top, right, bottom] = bounds;
        if !bounds.iter().all(|edge| (0.0..=1.0).contains(edge)) || left >= right || top >= bottom {
            return Err("Focused image bounds are invalid".into());
        }
        Ok(Self {
            left: (left * f64::from(size.width)).floor() as usize,
            top: (top * f64::from(size.height)).floor() as usize,
            right: (right * f64::from(size.width)).ceil() as usize,
            bottom: (bottom * f64::from(size.height)).ceil() as usize,
        })
    }

    fn overlaps(&self, other: &Self) -> bool {
        self.left < other.right
            && other.left < self.right
            && self.top < other.bottom
            && other.top < self.bottom
    }
}

fn read_image(image: &str) -> Result<(Vec<u8>, OutputInfo), String> {
    if image.len() > MAX_IMAGE_BYTES {
        return Err("Focused image exceeds the visual input budget".into());
    }
    let bytes = STANDARD
        .decode(image)
        .map_err(|_| "Invalid focused image encoding")?;
    let mut decoder = Decoder::new(Cursor::new(bytes));
    decoder.set_limits(Limits {
        bytes: MAX_RASTER_BYTES,
    });
    let mut reader = decoder.read_info().map_err(|_| "Invalid focused PNG")?;
    if reader.info().animation_control.is_some() || reader.info().bit_depth != BitDepth::Eight {
        return Err("Focused PNG must be a still image with 8-bit samples".into());
    }
    let size = reader
        .output_buffer_size()
        .filter(|size| *size <= MAX_RASTER_BYTES)
        .ok_or("Focused PNG exceeds its raster budget")?;
    let mut pixels = vec![0; size];
    let info = reader
        .next_frame(&mut pixels)
        .map_err(|_| "Cannot decode focused PNG pixels")?;
    reader.finish().map_err(|_| "Incomplete focused PNG")?;
    Ok((pixels, info))
}

fn write_image(
    pixels: &[u8],
    width: u32,
    height: u32,
    color_type: ColorType,
) -> Result<String, String> {
    let mut bytes = Vec::new();
    let mut encoder = Encoder::new(&mut bytes, width, height);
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

/// Choose a clean starting column for a suffix read inside the native
/// overlap. The input's leftmost pixels can contain part of a letter. Keep
/// the last characters and leave enough shared text for an exact join.
pub(crate) fn suffix_bounds(
    source: &str,
    bounds: [f64; 4],
    viewport_width: u32,
    scroll_extent: u32,
) -> Result<Option<[f64; 4]>, String> {
    let Some(overlap) = viewport_width.checked_sub(scroll_extent).filter(|&n| n > 0) else {
        return Ok(None);
    };
    if scroll_extent == 0 {
        return Ok(None);
    }
    let (pixels, info) = read_image(source)?;
    let channels = image_channels(&info)?;
    let control = Region::from_bounds(bounds, &info)?;
    let width = control.right - control.left;
    let shared = (width as u64 * u64::from(overlap) / u64::from(viewport_width)) as usize;
    let search = shared / 4..shared / 2;
    if search.start == 0 || search.is_empty() || search.end >= width {
        return Ok(None);
    }
    let rows = (control.top..control.bottom).map(|y| {
        let start = y * info.line_size;
        &pixels[start + control.left * channels..start + control.right * channels]
    });
    let Some(backgrounds) = rows
        .clone()
        .map(|row| dominant_color(row, channels))
        .collect::<Option<Vec<_>>>()
    else {
        return Ok(None);
    };
    let gap = search.into_iter().find(|column| {
        rows.clone().zip(&backgrounds).all(|(row, &background)| {
            let byte = column * channels;
            row[byte..byte + channels] == *background
                && row[byte + channels..byte + 2 * channels] == *background
        })
    });
    Ok(gap.map(|column| {
        let mut suffix = bounds;
        // Round-trip to the same column when Region floors this coordinate.
        suffix[0] = (f64::from((control.left + column) as u32) + 0.5) / f64::from(info.width);
        suffix
    }))
}

fn dominant_color(row: &[u8], channels: usize) -> Option<&[u8]> {
    let mut counts = std::collections::HashMap::new();
    for pixel in row.chunks_exact(channels) {
        *counts.entry(pixel).or_insert(0usize) += 1;
    }
    let most = *counts.values().max()?;
    let mut candidates = counts.into_iter().filter(|(_, count)| *count == most);
    let (color, _) = candidates.next()?;
    candidates.next().is_none().then_some(color)
}

fn image_channels(info: &OutputInfo) -> Result<usize, String> {
    match info.color_type {
        ColorType::Rgb => Ok(3),
        ColorType::Rgba => Ok(4),
        _ => Err("Focused PNG must be RGB or RGBA".into()),
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Canvas {
    Original,
    PatchAligned,
    MatchedText,
}

impl Canvas {
    fn dimensions(self, width: usize, height: usize) -> (usize, usize) {
        // Qwen's reader merges 2x2 patches of 16 pixels. Pad the trailing
        // margins to spare small text a resize. A larger canvas would
        // trigger downsampling beyond the reader's 1024-token budget.
        if matches!(self, Self::PatchAligned | Self::MatchedText) {
            let columns = width.div_ceil(32);
            let rows = height.div_ceil(32);
            if matches!(self, Self::MatchedText) || columns <= 1024 / rows {
                return (columns * 32, rows * 32);
            }
        }
        (width, height)
    }
}

/// Separate pixel regions from one browser capture, in caption, label and widget order.
/// If regions share source pixels the original spatial view remains necessary.
pub(crate) fn separate(
    source: &str,
    captions: &[[f64; 4]],
    label: [f64; 4],
    control: [f64; 4],
    canvas: Canvas,
) -> Result<Option<String>, String> {
    if captions.len() > 16 {
        return Err("Focused image needs bounded caption regions".into());
    }
    let (pixels, info) = read_image(source)?;
    let channels = image_channels(&info)?;
    let regions = captions
        .iter()
        .copied()
        .chain([label, control])
        .map(|bounds| Region::from_bounds(bounds, &info))
        .collect::<Result<Vec<_>, _>>()?;
    if regions
        .iter()
        .enumerate()
        .any(|(index, region)| regions[..index].iter().any(|other| region.overlaps(other)))
    {
        return Ok(None);
    }
    render_regions(&pixels, &info, channels, &regions, canvas)
}

/// Experimental second view. Duplicate samples without interpolation so no
/// neighboring region or synthetic stroke enters the transcription input.
#[cfg(test)]
pub(crate) fn double_samples(source: &str) -> Result<String, String> {
    let (pixels, info) = read_image(source)?;
    double_pixels(&pixels, &info)
}

/// Select the second scale only for an explicitly requested Strata rehearsal.
#[cfg(windows)]
pub(crate) fn detail_zoom_enabled() -> bool {
    crate::strata_profile::selected(Some("SJS_STRATA_REHEARSAL")).unwrap_or(false)
        && std::env::var("SJS_STRATA_DETAIL_ZOOM").as_deref() == Ok("1")
}

/// Trial for the required blind read after a grouped text match. Keep the
/// native-scale strips separate from the enlarged detail experiment.
#[cfg(windows)]
pub(crate) fn grouped_readback_enabled() -> bool {
    std::env::var("SJS_STRATA_GROUPED_READBACK").as_deref() == Ok("1")
        && std::env::var_os("SJS_STRATA_DETAIL_ZOOM").is_none()
        && std::env::var_os("SJS_STRATA_REHEARSAL").is_some()
        && crate::strata_profile::selected(Some("SJS_STRATA_REHEARSAL")).unwrap_or(false)
}

/// Keep every original sample in an optional second-scale trial. The native
/// vision budget must accommodate the entire double-size patch grid.
pub(crate) fn zoom_aligned_detail(source: &str) -> Result<Option<String>, String> {
    let (pixels, info) = read_image(source)?;
    if !info.width.is_multiple_of(32)
        || !info.height.is_multiple_of(32)
        || u64::from(info.width / 32) * u64::from(info.height / 32) > 1024 / 4
    {
        return Ok(None);
    }
    double_pixels(&pixels, &info).map(Some)
}

/// Make small summary text legible without selecting rows or guessing labels.
/// Only entirely white outside margins may be trimmed. Include every other
/// sample, even a single near-white pixel, and retain the original separately.
pub(crate) fn zoom_summary(source: &str) -> Result<Option<String>, String> {
    let (pixels, mut info) = read_image(source)?;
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
    double_pixels(&aligned, &info).map(Some)
}

fn double_pixels(pixels: &[u8], info: &OutputInfo) -> Result<String, String> {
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
    write_image(&output, info.width * 2, info.height * 2, info.color_type)
}

#[cfg(test)]
pub(crate) fn isolate_heading(
    capture: &waypoint_browser::ReviewSectionCapture,
    index: usize,
) -> Result<Option<String>, String> {
    let (pixels, info) = read_image(&capture.image)?;
    let channels = image_channels(&info)?;
    let bounds = capture.sections.get(index).ok_or("Missing heading")?;
    let heading = Region::from_bounds(*bounds, &info)?;
    for (i, other) in capture
        .sections
        .iter()
        .chain([&capture.label, &capture.control])
        .enumerate()
    {
        if i != index && heading.overlaps(&Region::from_bounds(*other, &info)?) {
            return Ok(None);
        }
    }
    render_regions(&pixels, &info, channels, &[heading], Canvas::Original)
}

fn render_regions(
    pixels: &[u8],
    info: &OutputInfo,
    channels: usize,
    regions: &[Region],
    canvas: Canvas,
) -> Result<Option<String>, String> {
    let width = regions
        .iter()
        .map(|region| region.right - region.left)
        .max()
        .unwrap()
        + 2 * GUTTER;
    let height = regions
        .iter()
        .map(|region| region.bottom - region.top + GUTTER)
        .sum::<usize>()
        + GUTTER;
    let (width, height) = canvas.dimensions(width, height);
    // Use the original strip margins. The installed Muse projector uses
    // 28 px merged patches. Stay inside installed_strata.muse_grid's unit-scale range.
    if matches!(canvas, Canvas::MatchedText)
        && !(64 * 28 * 28..=1024 * 28 * 28).contains(&(width as u64 * height as u64))
    {
        return Ok(None);
    }
    let row_bytes = width * channels;
    let size = row_bytes
        .checked_mul(height)
        .filter(|size| *size <= MAX_RASTER_BYTES)
        .ok_or("Separated focused image exceeds its raster budget")?;
    let mut separated = vec![128; size];
    if channels == 4 {
        for pixel in separated.as_chunks_mut::<4>().0 {
            pixel[3] = 255;
        }
    }
    let mut destination_row = GUTTER;
    for region in regions {
        let left = region.left * channels;
        let right = region.right * channels;
        for source_row in region.top..region.bottom {
            let source_start = source_row * info.line_size;
            let destination = destination_row * row_bytes + GUTTER * channels;
            separated[destination..destination + (right - left)]
                .copy_from_slice(&pixels[source_start + left..source_start + right]);
            destination_row += 1;
        }
        destination_row += GUTTER;
    }
    write_image(&separated, width as u32, height as u32, info.color_type).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summary_zoom_keeps_every_nonwhite_sample_or_uses_the_original() {
        let mut pixels = vec![255; 800 * 600 * 4];
        let encode = |pixels: &[u8]| write_image(pixels, 800, 600, ColorType::Rgba).unwrap();
        assert!(zoom_summary(&encode(&pixels)).unwrap().is_none());
        pixels[4 * (10 * 800 + 40)] = 254;
        pixels[4 * (12 * 800 + 44) + 3] = 0;
        let zoom = zoom_summary(&encode(&pixels)).unwrap().unwrap();
        let (output, info) = read_image(&zoom).unwrap();
        assert_eq!((info.width, info.height), (128, 128));
        assert_eq!(output[4 * (48 * 128 + 48)], 254);
        assert_eq!(output[4 * (53 * 128 + 57) + 3], 0);
        assert_eq!(output.iter().filter(|&&c| c != 255).count(), 8);
        *pixels.last_mut().unwrap() = 254;
        assert!(zoom_summary(&encode(&pixels)).unwrap().is_none());
    }

    #[test]
    fn zoom_requires_alignment_and_preserves_every_sample_within_budget() {
        for (width, height, eligible) in [
            (864, 288, true),
            (512, 512, true),
            (544, 512, false),
            (865, 288, false),
            (864, 287, false),
        ] {
            let source = write_image(
                &vec![75; (width * height * 3) as usize],
                width,
                height,
                ColorType::Rgb,
            )
            .unwrap();
            let zoom = zoom_aligned_detail(&source).unwrap();
            assert_eq!(zoom.is_some(), eligible);
            if let Some(image) = zoom {
                assert_eq!(image, double_samples(&source).unwrap());
            }
        }
    }

    #[test]
    fn enlarged_view_preserves_samples_and_alpha() {
        for color in [ColorType::Rgb, ColorType::Rgba] {
            let channels = color.samples();
            let pixels: Vec<_> = (0..(channels * 6) as u8).collect();
            let original = write_image(&pixels, 3, 2, color).unwrap();
            let (output, info) = read_image(&double_samples(&original).unwrap()).unwrap();
            assert_eq!((info.width, info.height, info.color_type), (6, 4, color));
            for (i, sample) in output.chunks_exact(channels).enumerate() {
                let start = (i / 12 * 3 + i % 6 / 2) * channels;
                assert_eq!(sample, &pixels[start..start + channels]);
            }
        }
        assert!(double_samples("invalid").is_err());
    }

    #[test]
    fn isolated_heading_keeps_original_samples_and_refuses_intersections() {
        let pixels: Vec<_> = (0..256).flat_map(|i| [i as u8, 17, 200]).collect();
        let mut capture = waypoint_browser::ReviewSectionCapture {
            image: write_image(&pixels, 16, 16, ColorType::Rgb).unwrap(),
            sections: vec![[0.125, 0.125, 0.875, 0.25], [0.125, 0.25, 0.875, 0.5]],
            label: [0., 0.5, 1., 0.75],
            control: [0., 0.75, 1., 1.],
        };
        let isolated = isolate_heading(&capture, 0).unwrap().unwrap();
        let (output, info) = read_image(&isolated).unwrap();
        assert_eq!((info.width, info.height), (60, 50));
        for (i, pixel) in output.as_chunks::<3>().0.iter().enumerate() {
            let (x, y) = (i % 60, i / 60);
            if (24..36).contains(&x) && (24..26).contains(&y) {
                let from = 3 * ((y - 22) * 16 + x - 22);
                assert_eq!(pixel, &pixels[from..from + 3]);
            } else {
                assert_eq!(pixel, &[128; 3]);
            }
        }
        assert!(isolate_heading(&capture, 2).is_err());
        capture.sections[0][3] = 0.251;
        assert!(isolate_heading(&capture, 0).unwrap().is_none());
        capture.sections.remove(1);
        capture.label[1] = 0.25;
        assert!(isolate_heading(&capture, 0).unwrap().is_none());
        capture.label[1] = 0.5;
        capture.control[1] = 0.2;
        assert!(isolate_heading(&capture, 0).unwrap().is_none());
        capture.sections[0][0] = f64::NAN;
        assert!(isolate_heading(&capture, 0).is_err());
    }

    #[test]
    fn suffix_crop_begins_at_a_clean_column_inside_the_overlap() {
        let image = |gap| {
            let pixels: Vec<_> = (0..5)
                .flat_map(|_| {
                    (0..40).flat_map(move |column| {
                        [if column < 16 && !(gap && matches!(column, 10 | 11)) {
                            0
                        } else {
                            255
                        }; 3]
                    })
                })
                .collect();
            write_image(&pixels, 40, 5, ColorType::Rgb).unwrap()
        };
        let bounds = [0.0, 0.0, 1.0, 1.0];
        let cropped = suffix_bounds(&image(true), bounds, 40, 8).unwrap().unwrap();
        assert_eq!(cropped[0], 10.5 / 40.0);
        assert!(suffix_bounds(&image(false), bounds, 40, 8)
            .unwrap()
            .is_none());
        assert!(suffix_bounds(&image(true), bounds, 40, 40)
            .unwrap()
            .is_none());
    }

    #[test]
    fn grouped_text_keeps_one_capture_at_native_scale_or_declines() {
        let caption = [0.0, 0.0, 0.5, 0.1875];
        let label = [0.0, 0.25, 0.5, 0.4375];
        let control = [0.0, 0.5, 1.0, 0.8125];
        let read = |source: &str, mode| separate(source, &[caption], label, control, mode).unwrap();
        let image = |width: u32, height: u32, control_color: u8| {
            let mut pixels = vec![75; (width * height * 3) as usize];
            let offset = pixels.len() / 2;
            pixels[offset..].fill(control_color);
            write_image(&pixels, width, height, ColorType::Rgb).unwrap()
        };
        let before = image(544, 256, 150);
        let after = image(544, 256, 180);
        let strips = read(&after, Canvas::MatchedText).unwrap();
        assert_eq!(Some(&strips), read(&after, Canvas::PatchAligned).as_ref());
        assert_ne!(Some(&strips), read(&before, Canvas::MatchedText).as_ref());
        let (samples, info) = read_image(&strips).unwrap();
        assert_eq!((info.width, info.height), (608, 288));
        let input = (3 * GUTTER + 96) * info.line_size + 3 * GUTTER;
        assert_eq!(&samples[input..input + 3], &[180; 3]);
        assert!(
            separate(&after, &[label], label, control, Canvas::MatchedText)
                .unwrap()
                .is_none()
        );
        for source in [image(32, 32, 1), image(1024, 1024, 1)] {
            assert!(read(&source, Canvas::MatchedText).is_none());
            assert!(read(&source, Canvas::PatchAligned).is_some());
        }
    }

    #[test]
    fn preserves_pixels_in_native_scope_order_and_rejects_ambiguous_geometry() {
        // The nested caption sits below the input on the source page.
        let parts = [
            [0.25, 0.0, 0.75, 0.125],
            [0.0, 0.875, 0.5, 1.0],
            [0.0, 0.25, 0.5, 0.375],
            [0.0, 0.5, 1.0, 0.625],
        ];
        let source: Vec<_> = (0..8)
            .flat_map(|row| (0..8).flat_map(move |column| [row, column, row + column]))
            .collect();
        let image = write_image(&source, 8, 8, ColorType::Rgb).unwrap();
        let derived = separate(&image, &parts[..2], parts[2], parts[3], Canvas::Original)
            .unwrap()
            .unwrap();
        let (pixels, info) = read_image(&derived).unwrap();
        assert_eq!(info.width as usize, 8 + 2 * GUTTER);
        assert_eq!(info.height as usize, 4 + 5 * GUTTER);
        let source_ranges = [6..18, 168..180, 48..60, 96..120];
        for (index, range) in source_ranges.into_iter().enumerate() {
            let row = GUTTER + index * (GUTTER + 1);
            let start = row * info.line_size + GUTTER * 3;
            assert_eq!(&pixels[start..start + range.len()], &source[range]);
            assert_eq!(pixels[start + info.line_size], 128);
        }
        let aligned = separate(
            &image,
            &parts[..2],
            parts[2],
            parts[3],
            Canvas::PatchAligned,
        )
        .unwrap()
        .unwrap();
        let (padded, grid) = read_image(&aligned).unwrap();
        assert_eq!((grid.width, grid.height), (64, 128));
        for (i, row) in padded.chunks_exact(grid.line_size).enumerate() {
            let mut margin = row;
            if i < info.height as usize {
                let offset = i * info.line_size;
                assert_eq!(
                    &row[..info.line_size],
                    &pixels[offset..offset + info.line_size]
                );
                margin = &row[info.line_size..];
            }
            assert!(margin.iter().all(|&sample| sample == 128));
        }
        assert_eq!(Canvas::PatchAligned.dimensions(1025, 1024), (1025, 1024));
        assert!(separate(
            &image,
            &parts[..2],
            parts[1],
            parts[3],
            Canvas::PatchAligned
        )
        .unwrap()
        .is_none());
        assert!(separate(
            &image,
            &parts[..2],
            [f64::NAN; 4],
            parts[3],
            Canvas::PatchAligned
        )
        .is_err());
        assert!(separate(
            "not a PNG",
            &parts[..2],
            parts[2],
            parts[3],
            Canvas::PatchAligned
        )
        .is_err());
        let ungrouped = separate(&image, &[], parts[2], parts[3], Canvas::Original)
            .unwrap()
            .unwrap();
        let (pixels, info) = read_image(&ungrouped).unwrap();
        assert_eq!(info.height as usize, 2 + 3 * GUTTER);
        let value_start = (2 * GUTTER + 1) * info.line_size + 3 * GUTTER;
        assert_eq!(&pixels[value_start..value_start + 24], &source[96..120]);
    }
}
