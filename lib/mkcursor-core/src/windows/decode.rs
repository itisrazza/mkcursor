use super::Animation;
use crate::{
    Bitmap, Frame,
    decode::{Error, bytes, i32_at, u16_at, u32_at},
};

const CURSOR_TYPE: u16 = 2;
const ICONDIR_SIZE: usize = 6;
const ICONDIRENTRY_SIZE: usize = 16;
const BI_RGB: u32 = 0;
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
const AF_ICON: u32 = 1;
/// Far beyond Windows' 256 px limit, but small enough that sizes can't
/// overflow.
const MAX_DIMENSION: i32 = 0x7fff;

/// Decodes a `.cur` file into one frame per size, in file order. Frames have
/// no duration.
pub fn cur(data: &[u8]) -> Result<Vec<Frame>, Error> {
    if u16_at(data, 0)? != 0 || u16_at(data, 2)? != CURSOR_TYPE {
        return Err(Error::NotFormat { format: ".cur" });
    }

    let count = u16_at(data, 4)? as usize;
    (0..count)
        .map(|index| entry(data, ICONDIR_SIZE + index * ICONDIRENTRY_SIZE))
        .collect()
}

fn entry(data: &[u8], entry: usize) -> Result<Frame, Error> {
    let hotspot = (
        u16_at(data, entry + 4)? as u32,
        u16_at(data, entry + 6)? as u32,
    );
    let length = u32_at(data, entry + 8)? as usize;
    let offset = u32_at(data, entry + 12)? as usize;
    let image = bytes(data, offset, length)?;

    if image.starts_with(PNG_SIGNATURE) {
        return Err(Error::Unsupported {
            what: "PNG-compressed cursor image".to_string(),
            offset,
        });
    }

    let bitmap = dib(image).map_err(|error| shift(error, offset))?;
    Ok(Frame {
        bitmap,
        hotspot,
        duration_ms: 0,
    })
}

/// Reports an error found inside a nested structure at its offset in the
/// whole file.
fn shift(error: Error, by: usize) -> Error {
    match error {
        Error::Truncated {
            offset,
            needed,
            length,
        } => Error::Truncated {
            offset: offset + by,
            needed,
            length,
        },
        Error::Invalid { what, offset } => Error::Invalid {
            what,
            offset: offset + by,
        },
        Error::Unsupported { what, offset } => Error::Unsupported {
            what,
            offset: offset + by,
        },
        error @ Error::NotFormat { .. } => error,
    }
}

/// Decodes a device-independent bitmap: the colour (XOR) image followed by a
/// 1-bit AND mask, each row padded to four bytes.
fn dib(data: &[u8]) -> Result<Bitmap, Error> {
    let header_size = u32_at(data, 0)? as usize;
    let width = i32_at(data, 4)?;
    let stored_height = i32_at(data, 8)?;
    let bit_count = u16_at(data, 14)?;
    let compression = u32_at(data, 16)?;
    let colors_used = u32_at(data, 32)?;

    let invalid = |what| Error::Invalid { what, offset: 0 };
    if !(1..=MAX_DIMENSION).contains(&width)
        || stored_height == 0
        || stored_height.unsigned_abs() > 2 * MAX_DIMENSION as u32
        || header_size < 40
    {
        return Err(invalid("bitmap header"));
    }
    if compression != BI_RGB {
        return Err(Error::Unsupported {
            what: format!("bitmap compression {compression}"),
            offset: 16,
        });
    }
    if !matches!(bit_count, 1 | 4 | 8 | 24 | 32) {
        return Err(Error::Unsupported {
            what: format!("{bit_count}-bit bitmap"),
            offset: 14,
        });
    }

    // The stored height covers both the colour image and the mask.
    let width = width as usize;
    let height = stored_height.unsigned_abs() as usize / 2;
    let bottom_up = stored_height > 0;

    let palette_length = match (bit_count, colors_used) {
        (24 | 32, _) => 0,
        (_, 0) => 1 << bit_count,
        (_, used) if used > 1 << bit_count => return Err(invalid("palette size")),
        (_, used) => used as usize,
    };
    let palette = bytes(data, header_size, palette_length * 4)?;

    let color_stride = (width * bit_count as usize).div_ceil(32) * 4;
    let mask_stride = width.div_ceil(32) * 4;
    let color_start = header_size + palette.len();
    let color = bytes(data, color_start, color_stride * height)?;
    let mask = bytes(data, color_start + color.len(), mask_stride * height)?;

    let row = |y: usize| match bottom_up {
        true => height - 1 - y,
        false => y,
    };
    let pixel = |x: usize, y: usize| -> Result<([u8; 3], u8, bool), Error> {
        let color_row = &color[row(y) * color_stride..][..color_stride];
        let masked = mask[row(y) * mask_stride + x / 8] & (0x80 >> (x % 8)) != 0;
        let (bgr, alpha) = match bit_count {
            32 => {
                let [b, g, r, a] = color_row[x * 4..][..4].try_into().expect("four bytes");
                ([b, g, r], Some(a))
            }
            24 => (
                color_row[x * 3..][..3].try_into().expect("three bytes"),
                None,
            ),
            bits => {
                let per_byte = 8 / bits as usize;
                let shift = (per_byte - 1 - x % per_byte) * bits as usize;
                let index = (color_row[x / per_byte] >> shift) as usize & ((1 << bits) - 1);
                let entry = palette
                    .get(index * 4..index * 4 + 3)
                    .ok_or(invalid("palette index"))?;
                (entry.try_into().expect("three bytes"), None)
            }
        };
        Ok((bgr, alpha.unwrap_or(0), masked))
    };

    let pixels = (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .map(|(x, y)| pixel(x, y))
        .collect::<Result<Vec<_>, _>>()?;

    // Old cursors leave the alpha channel empty and rely on the mask.
    let has_alpha = pixels.iter().any(|(_, alpha, _)| *alpha != 0);
    let rgba = pixels
        .into_iter()
        .flat_map(|([b, g, r], alpha, masked)| match (has_alpha, masked) {
            (true, _) => [r, g, b, alpha],
            (false, false) => [r, g, b, 255],
            // A masked pixel with colour inverts the screen beneath it, which
            // straight alpha can't express; black keeps it visible.
            (false, true) if [b, g, r] != [0, 0, 0] => [0, 0, 0, 255],
            (false, true) => [0, 0, 0, 0],
        })
        .collect();

    Ok(Bitmap {
        width: width as u32,
        height: height as u32,
        rgba,
    })
}

/// Decodes an `.ani` file. Steps follow its `seq ` chunk when there is one,
/// and take their durations from `rate`, else the header's default.
pub fn ani(data: &[u8]) -> Result<Animation, Error> {
    if bytes(data, 0, 4)? != b"RIFF" || bytes(data, 8, 4)? != b"ACON" {
        return Err(Error::NotFormat { format: ".ani" });
    }

    let riff_end = (8 + u32_at(data, 4)? as usize).min(data.len());
    let top_level = chunks(data, 12, riff_end)?;
    let find = |id: &[u8; 4]| top_level.iter().find(|chunk| &chunk.id == id);
    let list = |kind: &[u8; 4]| {
        top_level
            .iter()
            .find(|chunk| &chunk.id == b"LIST" && chunk.body.starts_with(kind))
    };

    let anih = find(b"anih").ok_or(Error::Invalid {
        what: "missing `anih` chunk",
        offset: 12,
    })?;
    let step_count = u32_at(anih.body, 8)? as usize;
    let default_rate = u32_at(anih.body, 28)?;
    if u32_at(anih.body, 32)? & AF_ICON == 0 {
        return Err(Error::Unsupported {
            what: "raw bitmap frames".to_string(),
            offset: anih.offset,
        });
    }

    let fram = list(b"fram").ok_or(Error::Invalid {
        what: "missing `fram` list",
        offset: 12,
    })?;
    let frames = chunks(fram.body, 4, fram.body.len())?
        .into_iter()
        .filter(|chunk| &chunk.id == b"icon")
        .map(|icon| cur(icon.body).map_err(|error| shift(error, fram.offset + icon.offset)))
        .collect::<Result<Vec<_>, _>>()?;

    let per_step = |id: &[u8; 4]| -> Result<Option<Vec<u32>>, Error> {
        find(id)
            .map(|chunk| {
                (0..step_count)
                    .map(|step| u32_at(chunk.body, step * 4))
                    .collect()
            })
            .transpose()
    };
    let rates = per_step(b"rate")?;
    let sequence = per_step(b"seq ")?;

    let steps = (0..step_count)
        .map(|step| {
            let index = sequence.as_ref().map_or(step, |seq| seq[step] as usize);
            let rate = rates.as_ref().map_or(default_rate, |rates| rates[step]);
            let sizes = frames.get(index).ok_or(Error::Invalid {
                what: "step refers to a missing frame",
                offset: anih.offset,
            })?;
            Ok(sizes
                .iter()
                .map(|frame| Frame {
                    duration_ms: milliseconds(rate),
                    ..frame.clone()
                })
                .collect())
        })
        .collect::<Result<_, Error>>()?;

    let info = list(b"INFO")
        .map(|chunk| chunks(chunk.body, 4, chunk.body.len()))
        .transpose()?
        .unwrap_or_default();
    let text = |id: &[u8; 4]| {
        info.iter()
            .find(|chunk| &chunk.id == id)
            .map(|chunk| zstr(chunk.body))
            .unwrap_or_default()
    };

    Ok(Animation {
        title: text(b"INAM"),
        author: text(b"IART"),
        steps,
    })
}

/// A RIFF chunk, with its body's offset in the data it was read from.
struct Chunk<'a> {
    id: [u8; 4],
    body: &'a [u8],
    offset: usize,
}

/// The RIFF chunks between `start` and `end`.
fn chunks(data: &[u8], start: usize, end: usize) -> Result<Vec<Chunk<'_>>, Error> {
    let mut found = Vec::new();
    let mut offset = start;
    while offset + 8 <= end {
        let id = bytes(data, offset, 4)?.try_into().expect("four bytes");
        let length = u32_at(data, offset + 4)? as usize;
        let body = bytes(data, offset + 8, length)?;
        found.push(Chunk {
            id,
            body,
            offset: offset + 8,
        });
        offset += 8 + length + length % 2;
    }
    Ok(found)
}

/// Converts the 1/60 s "jiffies" `.ani` files count in to milliseconds.
fn milliseconds(jiffies: u32) -> u32 {
    ((jiffies as u64 * 1000 + 30) / 60).min(u32::MAX as u64) as u32
}

fn zstr(data: &[u8]) -> String {
    let end = data
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(data.len());
    String::from_utf8_lossy(&data[..end]).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::windows::encode;

    fn frame(size: u32, hotspot: (u32, u32), duration_ms: u32) -> Frame {
        let rgba = (0..size * size)
            .flat_map(|index| match index % 3 {
                0 => [0, 0, 0, 0],
                1 => [10, 20, 30, 128],
                _ => [200, 100, 50, 255],
            })
            .collect();
        Frame {
            bitmap: Bitmap {
                width: size,
                height: size,
                rgba,
            },
            hotspot,
            duration_ms,
        }
    }

    #[test]
    fn cur_round_trips_through_the_encoder() {
        let cases = [
            vec![frame(32, (3, 4), 0)],
            vec![
                frame(32, (3, 4), 0),
                frame(48, (5, 6), 0),
                frame(256, (7, 8), 0),
            ],
            vec![frame(5, (0, 0), 0)],
        ];
        for sizes in cases {
            assert_eq!(cur(&encode::cur(&sizes)), Ok(sizes.clone()));
        }
    }

    #[test]
    fn ani_round_trips_through_the_encoder() {
        let animation = Animation {
            title: "Busy".into(),
            author: "Me".into(),
            steps: vec![
                vec![frame(32, (1, 1), 100), frame(48, (2, 2), 100)],
                vec![frame(32, (1, 1), 50), frame(48, (2, 2), 50)],
            ],
        };
        assert_eq!(ani(&encode::ani(&animation)), Ok(animation));
    }

    /// A 2×2 4-bit cursor in the style of Windows 3.x: a palette, no alpha,
    /// and an AND mask, with one transparent and one inverting pixel.
    fn paletted_cur() -> Vec<u8> {
        let palette: [[u8; 4]; 16] = std::array::from_fn(|index| match index {
            1 => [0, 0, 255, 0],
            2 => [255, 255, 255, 0],
            _ => [0; 4],
        });
        let header = [40u32, 2, 4]
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .chain(1u16.to_le_bytes())
            .chain(4u16.to_le_bytes())
            .chain([0u32; 6].into_iter().flat_map(u32::to_le_bytes));
        // Bottom-up rows of 4-bit indices, padded to 4 bytes: the bottom row
        // is (red, transparent), the top row is (inverting white, black).
        let color = [0x10, 0, 0, 0, 0x20, 0, 0, 0];
        let mask = [0x40, 0, 0, 0, 0x80, 0, 0, 0];
        let image: Vec<u8> = header
            .chain(palette.into_iter().flatten())
            .chain(color)
            .chain(mask)
            .collect();

        let directory = [0u16, 2, 1]
            .into_iter()
            .flat_map(u16::to_le_bytes)
            .chain([2, 2, 16, 0])
            .chain(1u16.to_le_bytes())
            .chain(0u16.to_le_bytes())
            .chain((image.len() as u32).to_le_bytes())
            .chain(22u32.to_le_bytes());
        directory.chain(image).collect()
    }

    #[test]
    fn paletted_cursors_take_transparency_from_the_mask() {
        let frames = cur(&paletted_cur()).expect("cursor decodes");
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].hotspot, (1, 0));
        assert_eq!(
            frames[0].bitmap.rgba,
            [
                [0, 0, 0, 255],
                [0, 0, 0, 255],
                [255, 0, 0, 255],
                [0, 0, 0, 0]
            ]
            .concat()
        );
    }

    #[test]
    fn rejects_malformed_files() {
        let valid = encode::cur(&[frame(4, (0, 0), 0)]);
        let mut png = valid.clone();
        png[22..30].copy_from_slice(PNG_SIGNATURE);
        let mut compressed = valid.clone();
        compressed[22 + 16] = 1;

        let cases: [(&str, Vec<u8>); 5] = [
            ("empty", vec![]),
            ("icon, not cursor", [0, 0, 1, 0, 0, 0].to_vec()),
            ("truncated", valid[..valid.len() - 1].to_vec()),
            ("PNG image", png),
            ("compressed bitmap", compressed),
        ];
        for (description, data) in cases {
            assert!(cur(&data).is_err(), "{description}");
        }

        let cases: [(&str, Vec<u8>); 2] = [
            ("not RIFF", b"RIFX\0\0\0\0ACON".to_vec()),
            ("no header", b"RIFF\x04\0\0\0ACON".to_vec()),
        ];
        for (description, data) in cases {
            assert!(ani(&data).is_err(), "{description}");
        }
    }

    #[test]
    fn jiffies_convert_to_milliseconds() {
        let cases = [(1, 17), (3, 50), (6, 100), (60, 1000), (u32::MAX, u32::MAX)];
        for (jiffies, expected) in cases {
            assert_eq!(milliseconds(jiffies), expected, "{jiffies}");
        }
    }
}
