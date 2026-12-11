use super::{
    XCURSOR_FILE_HEADER_SIZE, XCURSOR_FILE_VERSION, XCURSOR_IMAGE_HEADER_SIZE, XCURSOR_IMAGE_TYPE,
    XCURSOR_IMAGE_VERSION, XCURSOR_MAGIC, XCURSOR_TOC_ENTRY_SIZE,
};
use crate::Frame;

/// Encodes an Xcursor file. Each step of the animation holds one frame per
/// size; static cursors have a single step.
pub fn cursor(steps: &[Vec<Frame>]) -> Vec<u8> {
    let mut images: Vec<&Frame> = steps.iter().flatten().collect();
    // Readers pick the images for a size in file order, so keep each size's
    // frames together and in sequence.
    images.sort_by_key(|frame| frame.bitmap.width);

    let toc_size = XCURSOR_TOC_ENTRY_SIZE * images.len() as u32;
    let chunks: Vec<Vec<u8>> = images.iter().map(|frame| image_chunk(frame)).collect();

    let positions = chunks
        .iter()
        .scan(XCURSOR_FILE_HEADER_SIZE + toc_size, |position, chunk| {
            let current = *position;
            *position += chunk.len() as u32;
            Some(current)
        });

    let toc = images
        .iter()
        .zip(positions)
        .flat_map(|(frame, position)| [XCURSOR_IMAGE_TYPE, frame.bitmap.width, position]);

    let header = [
        XCURSOR_FILE_HEADER_SIZE,
        XCURSOR_FILE_VERSION,
        images.len() as u32,
    ];

    XCURSOR_MAGIC
        .iter()
        .copied()
        .chain(header.into_iter().chain(toc).flat_map(u32::to_le_bytes))
        .chain(chunks.iter().flatten().copied())
        .collect()
}

fn image_chunk(frame: &Frame) -> Vec<u8> {
    let bitmap = &frame.bitmap;
    let header = [
        XCURSOR_IMAGE_HEADER_SIZE,
        XCURSOR_IMAGE_TYPE,
        bitmap.width,
        XCURSOR_IMAGE_VERSION,
        bitmap.width,
        bitmap.height,
        frame.hotspot.0,
        frame.hotspot.1,
        frame.duration_ms,
    ];

    // Xcursor pixels are premultiplied ARGB, as XRender expects.
    let pixels = bitmap.pixels().map(|[r, g, b, a]| {
        let premultiply = |channel: u8| (channel as u32 * a as u32 + 127) / 255;
        (a as u32) << 24 | premultiply(r) << 16 | premultiply(g) << 8 | premultiply(b)
    });

    header
        .into_iter()
        .chain(pixels)
        .flat_map(u32::to_le_bytes)
        .collect()
}

/// The `index.theme` placed at the root of a cursor theme directory.
pub fn index_theme(name: &str, comment: &str) -> String {
    let single_line = |text: &str| text.replace(['\r', '\n'], " ");
    format!(
        "[Icon Theme]\nName={}\nComment={}\n",
        single_line(name),
        single_line(comment)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Bitmap;

    fn frame(size: u32, rgba: [u8; 4], duration_ms: u32) -> Frame {
        Frame {
            bitmap: Bitmap {
                width: size,
                height: size,
                rgba: rgba.repeat((size * size) as usize),
            },
            hotspot: (1, 2),
            duration_ms,
        }
    }

    fn u32_at(data: &[u8], offset: usize) -> u32 {
        u32::from_le_bytes(data[offset..offset + 4].try_into().unwrap())
    }

    #[test]
    fn xcursor_groups_images_by_size_in_frame_order() {
        let steps = vec![
            vec![frame(32, [0; 4], 10), frame(24, [0; 4], 10)],
            vec![frame(32, [0; 4], 20), frame(24, [0; 4], 20)],
        ];
        let data = cursor(&steps);

        assert_eq!(&data[0..4], b"Xcur");
        assert_eq!(u32_at(&data, 4), 16);
        assert_eq!(u32_at(&data, 8), 0x1_0000);
        assert_eq!(u32_at(&data, 12), 4);

        let expected = [(24, 10), (24, 20), (32, 10), (32, 20)];
        for (index, (size, delay)) in expected.into_iter().enumerate() {
            let toc = 16 + index * 12;
            assert_eq!(u32_at(&data, toc), XCURSOR_IMAGE_TYPE);
            assert_eq!(u32_at(&data, toc + 4), size);

            let chunk = u32_at(&data, toc + 8) as usize;
            let fields: Vec<u32> = (0..9)
                .map(|field| u32_at(&data, chunk + field * 4))
                .collect();
            assert_eq!(
                fields,
                [36, XCURSOR_IMAGE_TYPE, size, 1, size, size, 1, 2, delay]
            );
        }

        let last_chunk = u32_at(&data, 16 + 3 * 12 + 8) as usize;
        assert_eq!(data.len(), last_chunk + 36 + 32 * 32 * 4);
    }

    #[test]
    fn xcursor_pixels_are_premultiplied_argb() {
        let cases = [
            ([255, 255, 255, 255], 0xffff_ffff),
            ([255, 0, 0, 128], 0x8080_0000),
            ([10, 20, 30, 0], 0x0000_0000),
        ];
        for (rgba, expected) in cases {
            let data = image_chunk(&frame(1, rgba, 0));
            assert_eq!(u32_at(&data, 36), expected, "{rgba:?}");
        }
    }
}
