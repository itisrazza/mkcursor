use super::{Animation, CursorFrame, Image, PNG_SIGNATURE, Role};
use crate::{
    Bitmap,
    decode::{Error, bytes, i32_at, u16_at, u32_at},
};

const CURSOR_TYPE: u16 = 2;
const ICONDIR_SIZE: usize = 6;
const ICONDIRENTRY_SIZE: usize = 16;
const BI_RGB: u32 = 0;
const AF_ICON: u32 = 1;
/// Far beyond Windows' 256 px limit, but small enough that sizes can't
/// overflow.
const MAX_DIMENSION: i32 = 0x7fff;

/// Decodes a `.cur` file into one frame per size, in file order. Frames have
/// no duration. PNG images are returned still encoded.
pub fn cur(data: &[u8]) -> Result<Vec<CursorFrame>, Error> {
    if u16_at(data, 0)? != 0 || u16_at(data, 2)? != CURSOR_TYPE {
        return Err(Error::NotFormat { format: ".cur" });
    }

    let count = u16_at(data, 4)? as usize;
    (0..count)
        .map(|index| entry(data, ICONDIR_SIZE + index * ICONDIRENTRY_SIZE))
        .collect()
}

fn entry(data: &[u8], entry: usize) -> Result<CursorFrame, Error> {
    let hotspot = (
        u16_at(data, entry + 4)? as u32,
        u16_at(data, entry + 6)? as u32,
    );
    let length = u32_at(data, entry + 8)? as usize;
    let offset = u32_at(data, entry + 12)? as usize;
    let image = bytes(data, offset, length)?;

    let image = match image.starts_with(PNG_SIGNATURE) {
        true => Image::Png(image.to_vec()),
        false => Image::Bitmap(dib(image).map_err(|error| shift(error, offset))?),
    };
    if image.size().is_none() {
        return Err(Error::Invalid {
            what: "PNG header",
            offset,
        });
    }
    Ok(CursorFrame {
        image,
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
                .map(|frame| CursorFrame {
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

/// Reads the cursor scheme an INF file registers, as
/// [`encode::install_inf`](super::encode::install_inf) takes it: the
/// scheme's name, and each role's file name.
///
/// The scheme is the `HKCU,"Control Panel\Cursors\Schemes"` line, whose
/// value lists files by position in [`Role::SCHEME_ORDER`]. `%key%` is
/// replaced from `[Strings]` (keys ignore case), and `%%` is a `%`. Only file
/// names are kept: Setup puts them in the scheme's folder, whatever their
/// path says. Shorter lists, from before Windows 10 added roles, leave the
/// later roles empty.
pub fn install_inf(text: &str) -> Result<(String, Vec<(Role, String)>), Error> {
    let mut section = String::new();
    let mut strings: Vec<(String, String)> = Vec::new();
    let mut scheme: Option<Vec<String>> = None;

    for line in text.lines().map(str::trim) {
        if let Some(name) = line
            .strip_prefix('[')
            .and_then(|line| line.strip_suffix(']'))
        {
            section = name.trim().to_ascii_lowercase();
            continue;
        }
        if line.is_empty() || line.starts_with(';') {
            continue;
        }
        if section == "strings" {
            if let Some((key, value)) = line.split_once('=') {
                strings.push((key.trim().to_ascii_lowercase(), unquote(value.trim())));
            }
            continue;
        }

        let fields: Vec<String> = fields(line).iter().map(|field| unquote(field)).collect();
        let is_scheme = fields.len() >= 5
            && fields[0].eq_ignore_ascii_case("HKCU")
            && fields[1].eq_ignore_ascii_case("Control Panel\\Cursors\\Schemes");
        if is_scheme {
            scheme = Some(fields);
        }
    }

    let fields = scheme.ok_or(Error::Invalid {
        what: "INF without a cursor scheme",
        offset: 0,
    })?;
    let expand = |text: &str| expand(text, &strings);
    let files = Role::SCHEME_ORDER
        .iter()
        .zip(fields[4].split(','))
        .filter_map(|(&role, entry)| {
            let path = expand(entry.trim());
            let file = path.rsplit(['\\', '/']).next().unwrap_or_default().trim();
            (!file.is_empty()).then(|| (role, file.to_string()))
        })
        .collect();
    Ok((expand(&fields[2]), files))
}

/// Splits an INF line at commas outside quotes.
fn fields(line: &str) -> Vec<&str> {
    let mut fields = Vec::new();
    let (mut start, mut quoted) = (0, false);
    for (index, character) in line.char_indices() {
        match character {
            '"' => quoted = !quoted,
            ',' if !quoted => {
                fields.push(line[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }
    fields.push(line[start..].trim());
    fields
}

/// Removes a value's quotes, where `""` stands for one quote.
fn unquote(value: &str) -> String {
    match value
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'))
    {
        Some(inner) => inner.replace("\"\"", "\""),
        None => value.to_string(),
    }
}

/// Replaces `%key%` from `strings` and `%%` with `%`. Unknown keys, such as
/// directory IDs like `%10%`, are kept.
fn expand(text: &str, strings: &[(String, String)]) -> String {
    let mut expanded = String::new();
    let mut rest = text;
    while let Some(start) = rest.find('%') {
        expanded.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let Some(end) = after.find('%') else {
            expanded.push_str(&rest[start..]);
            return expanded;
        };
        let key = &after[..end];
        match strings
            .iter()
            .find(|(candidate, _)| candidate.eq_ignore_ascii_case(key))
        {
            _ if key.is_empty() => expanded.push('%'),
            Some((_, value)) => expanded.push_str(&value.replace("%%", "%")),
            None => expanded.push_str(&rest[start..start + end + 2]),
        }
        rest = &after[end + 1..];
    }
    expanded.push_str(rest);
    expanded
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

    fn frame(size: u32, hotspot: (u32, u32), duration_ms: u32) -> CursorFrame {
        let rgba = (0..size * size)
            .flat_map(|index| match index % 3 {
                0 => [0, 0, 0, 0],
                1 => [10, 20, 30, 128],
                _ => [200, 100, 50, 255],
            })
            .collect();
        CursorFrame {
            image: Image::Bitmap(Bitmap {
                width: size,
                height: size,
                rgba,
            }),
            hotspot,
            duration_ms,
        }
    }

    /// A PNG's signature and `IHDR` chunk, which is all the decoder reads;
    /// the rest is left to `mkcursor`.
    fn png(width: u32, height: u32) -> Vec<u8> {
        [PNG_SIGNATURE, &[0, 0, 0, 13], b"IHDR"]
            .concat()
            .into_iter()
            .chain(width.to_be_bytes())
            .chain(height.to_be_bytes())
            .chain([8, 6, 0, 0, 0])
            .chain(*b"rest of the PNG")
            .collect()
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
            vec![
                frame(32, (3, 4), 0),
                CursorFrame {
                    image: Image::Png(png(256, 256)),
                    hotspot: (70, 80),
                    duration_ms: 0,
                },
            ],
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

    /// A hand-built `.cur` holding a PNG at 48 px and a 1×1 bitmap, with
    /// offsets and sizes written out rather than taken from the encoder.
    fn png_and_bitmap_cur() -> Vec<u8> {
        let png = png(48, 48);
        let bitmap: Vec<u8> = [40u32, 1, 2]
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .chain(1u16.to_le_bytes())
            .chain(32u16.to_le_bytes())
            .chain([0u32; 6].into_iter().flat_map(u32::to_le_bytes))
            // One BGRA pixel, then its mask row padded to four bytes.
            .chain([0x30, 0x20, 0x10, 0xff])
            .chain([0, 0, 0, 0])
            .collect();

        let png_offset = 6 + 2 * 16;
        let bitmap_offset = png_offset + png.len();
        let entry = |size: u8, hotspot: u16, length: usize, offset: usize| {
            [size, size, 0, 0]
                .into_iter()
                .chain(hotspot.to_le_bytes())
                .chain(hotspot.to_le_bytes())
                .chain((length as u32).to_le_bytes())
                .chain((offset as u32).to_le_bytes())
                .collect::<Vec<u8>>()
        };
        [
            vec![0, 0, 2, 0, 2, 0],
            entry(48, 20, png.len(), png_offset),
            entry(1, 0, bitmap.len(), bitmap_offset),
            png.clone(),
            bitmap,
        ]
        .concat()
    }

    #[test]
    fn keeps_png_images_encoded() {
        let frames = cur(&png_and_bitmap_cur()).expect("cursor decodes");
        assert_eq!(
            frames,
            [
                CursorFrame {
                    image: Image::Png(png(48, 48)),
                    hotspot: (20, 20),
                    duration_ms: 0,
                },
                CursorFrame {
                    image: Image::Bitmap(Bitmap {
                        width: 1,
                        height: 1,
                        rgba: vec![0x10, 0x20, 0x30, 0xff],
                    }),
                    hotspot: (0, 0),
                    duration_ms: 0,
                },
            ]
        );
    }

    #[test]
    fn paletted_cursors_take_transparency_from_the_mask() {
        let frames = cur(&paletted_cur()).expect("cursor decodes");
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].hotspot, (1, 0));
        let Image::Bitmap(bitmap) = &frames[0].image else {
            panic!("a bitmap");
        };
        assert_eq!(
            bitmap.rgba,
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
        let mut truncated_png = png_and_bitmap_cur();
        truncated_png[6 + 8..6 + 12].copy_from_slice(&16u32.to_le_bytes());
        let mut compressed = valid.clone();
        compressed[22 + 16] = 1;

        let cases: [(&str, Vec<u8>); 6] = [
            ("empty", vec![]),
            ("icon, not cursor", [0, 0, 1, 0, 0, 0].to_vec()),
            ("truncated", valid[..valid.len() - 1].to_vec()),
            ("PNG without a header", png),
            ("PNG cut short", truncated_png),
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
    fn install_inf_round_trips_through_the_encoder() {
        let files = |entries: &[(Role, &str)]| -> Vec<(Role, String)> {
            entries
                .iter()
                .map(|(role, file)| (*role, file.to_string()))
                .collect()
        };
        let cases = [
            ("Razza Cursors", files(&[(Role::Arrow, "default.cur")])),
            (
                "100% \"Cursors\"",
                files(&[
                    (Role::Arrow, "default.cur"),
                    (Role::AppStarting, "wait.ani"),
                    (Role::Wait, "wait.ani"),
                    (Role::Hand, "50% pointer.cur"),
                    (Role::Person, "person.cur"),
                ]),
            ),
            ("Empty", files(&[])),
        ];
        for (scheme, files) in cases {
            let inf = encode::install_inf(scheme, &files);
            assert_eq!(
                install_inf(&inf),
                Ok((scheme.to_string(), files.clone())),
                "{scheme}"
            );
        }
    }

    #[test]
    fn install_inf_reads_older_hand_written_schemes() {
        let inf = "; A scheme from before Windows 10\r\n\
            [Version]\r\nsignature=\"$CHICAGO$\"\r\n\r\n\
            [scheme.reg]\r\n\
            HKCU , \"Control Panel\\Cursors\\Schemes\" , \"%Name%\" ,, \"%10%\\%Dir%\\%Arrow%,,%10%\\%Dir%\\%BUSY%, , %10%\\%Dir%\\unlisted.cur\"\r\n\r\n\
            [Strings]\r\nDir = \"Cursors\\Old\"\r\nname = \"Old, \"\"quoted\"\"\"\r\narrow=\"Old arrow.cur\"\r\nbusy = old busy.ani\r\n";
        let (scheme, files) = install_inf(inf).expect("scheme reads");
        assert_eq!(scheme, "Old, \"quoted\"");
        assert_eq!(
            files,
            [
                (Role::Arrow, "Old arrow.cur".to_string()),
                (Role::AppStarting, "old busy.ani".to_string()),
                (Role::Cross, "unlisted.cur".to_string()),
            ]
        );
    }

    #[test]
    fn install_inf_needs_a_scheme() {
        let cases = [
            "",
            "[Version]\nsignature=\"$CHICAGO$\"",
            "HKCU,\"Control Panel\\Cursors\",\"Arrow\",,\"a.cur\"",
        ];
        for inf in cases {
            assert!(install_inf(inf).is_err(), "{inf:?}");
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
