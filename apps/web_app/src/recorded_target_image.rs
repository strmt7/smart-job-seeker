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

/// Separate pixel regions from one browser capture, in caption, label and widget order.
/// If regions share source pixels the original spatial view remains necessary.
pub(crate) fn separate(
    source: &str,
    captions: &[[f64; 4]],
    label: [f64; 4],
    control: [f64; 4],
) -> Result<Option<String>, String> {
    if captions.len() > 16 {
        return Err("Focused image needs bounded caption regions".into());
    }
    let (pixels, info) = read_image(source)?;
    let channels = match info.color_type {
        ColorType::Rgb => 3,
        ColorType::Rgba => 4,
        _ => return Err("Focused PNG must be RGB or RGBA".into()),
    };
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
        let derived = separate(&image, &parts[..2], parts[2], parts[3])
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
        assert!(separate(&image, &parts[..2], parts[1], parts[3])
            .unwrap()
            .is_none());
        assert!(separate(&image, &parts[..2], [f64::NAN; 4], parts[3]).is_err());
        assert!(separate("not a PNG", &parts[..2], parts[2], parts[3]).is_err());
        let ungrouped = separate(&image, &[], parts[2], parts[3]).unwrap().unwrap();
        let (pixels, info) = read_image(&ungrouped).unwrap();
        assert_eq!(info.height as usize, 2 + 3 * GUTTER);
        let value_start = (2 * GUTTER + 1) * info.line_size + 3 * GUTTER;
        assert_eq!(&pixels[value_start..value_start + 24], &source[96..120]);
    }
}
