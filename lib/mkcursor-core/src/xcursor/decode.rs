use super::{XCURSOR_IMAGE_HEADER_SIZE, XCURSOR_IMAGE_TYPE, XCURSOR_MAGIC, XCURSOR_TOC_ENTRY_SIZE};
use crate::{
    Bitmap, Frame,
    decode::{Error, bytes, u32_at, unpremultiply},
};

/// Xcursor(3) limits images to 0x7fff pixels a side.
const MAX_DIMENSION: u32 = 0x7fff;

/// Decodes an Xcursor file into animation steps, each holding one frame per
/// size, smallest size first; static cursors have a single step. Comments
/// are skipped.
pub fn cursor(data: &[u8]) -> Result<Vec<Vec<Frame>>, Error> {
    if bytes(data, 0, 4)? != XCURSOR_MAGIC {
        return Err(Error::NotFormat { format: "Xcursor" });
    }

    let header_size = u32_at(data, 4)? as usize;
    let toc_length = u32_at(data, 12)? as usize;

    let images: Vec<(u32, Frame)> = (0..toc_length)
        .map(|index| toc_entry(data, header_size + index * XCURSOR_TOC_ENTRY_SIZE as usize))
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .filter(|(kind, _, _)| *kind == XCURSOR_IMAGE_TYPE)
        .map(|(_, nominal, position)| Ok((nominal, image(data, position)?)))
        .collect::<Result<_, Error>>()?;

    steps(images)
}

/// Reads the `Name` and `Comment` of an `index.theme` file's
/// `[Icon Theme]` group, as [`encode::index_theme`](super::encode::index_theme)
/// takes them. Missing keys are empty; localised ones (`Name[de]`) and other
/// groups are ignored.
pub fn index_theme(text: &str) -> (String, String) {
    let mut group = "";
    let (mut name, mut comment) = (String::new(), String::new());
    for line in text.lines().map(str::trim) {
        if let Some(header) = line
            .strip_prefix('[')
            .and_then(|line| line.strip_suffix(']'))
        {
            group = header;
            continue;
        }
        if group != "Icon Theme" || line.starts_with('#') {
            continue;
        }
        match line
            .split_once('=')
            .map(|(key, value)| (key.trim(), value.trim()))
        {
            Some(("Name", value)) => name = value.to_string(),
            Some(("Comment", value)) => comment = value.to_string(),
            _ => {}
        }
    }
    (name, comment)
}

/// A table of contents entry: chunk type, subtype (an image's nominal size)
/// and position.
fn toc_entry(data: &[u8], offset: usize) -> Result<(u32, u32, usize), Error> {
    Ok((
        u32_at(data, offset)?,
        u32_at(data, offset + 4)?,
        u32_at(data, offset + 8)? as usize,
    ))
}

fn image(data: &[u8], position: usize) -> Result<Frame, Error> {
    let field = |index: usize| u32_at(data, position + index * 4);
    let invalid = |what| Error::Invalid {
        what,
        offset: position,
    };

    if field(1)? != XCURSOR_IMAGE_TYPE {
        return Err(invalid("image chunk type"));
    }

    let header_size = field(0)?;
    let [width, height, x, y, delay] = [4, 5, 6, 7, 8].map(field);
    let (width, height) = (width?, height?);
    if width == 0 || height == 0 || width > MAX_DIMENSION || height > MAX_DIMENSION {
        return Err(invalid("image size"));
    }
    if header_size < XCURSOR_IMAGE_HEADER_SIZE {
        return Err(invalid("image header size"));
    }

    let pixels = bytes(
        data,
        position + header_size as usize,
        width as usize * height as usize * 4,
    )?;
    let rgba = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|&argb| {
            let [b, g, r, a] = argb;
            [
                unpremultiply(r, a),
                unpremultiply(g, a),
                unpremultiply(b, a),
                a,
            ]
        })
        .collect();

    Ok(Frame {
        bitmap: Bitmap {
            width,
            height,
            rgba,
        },
        hotspot: (x?, y?),
        duration_ms: delay?,
    })
}

/// Regroups images listed by nominal size into animation steps.
fn steps(images: Vec<(u32, Frame)>) -> Result<Vec<Vec<Frame>>, Error> {
    let mut sizes: Vec<u32> = images.iter().map(|(nominal, _)| *nominal).collect();
    sizes.sort();
    sizes.dedup();

    let per_size: Vec<Vec<Frame>> = sizes
        .iter()
        .map(|size| {
            images
                .iter()
                .filter(|(nominal, _)| nominal == size)
                .map(|(_, frame)| frame.clone())
                .collect()
        })
        .collect();

    let frame_count = per_size.first().map_or(0, Vec::len);
    if per_size.iter().any(|frames| frames.len() != frame_count) {
        return Err(Error::Unsupported {
            what: "sizes with different frame counts".to_string(),
            offset: 0,
        });
    }

    let mut per_size: Vec<_> = per_size.into_iter().map(Vec::into_iter).collect();
    Ok((0..frame_count)
        .map(|_| {
            per_size
                .iter_mut()
                .map(|frames| frames.next().expect("every size has `frame_count` frames"))
                .collect()
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xcursor::encode;

    fn frame(size: u32, rgba: [u8; 4], hotspot: (u32, u32), duration_ms: u32) -> Frame {
        Frame {
            bitmap: Bitmap {
                width: size,
                height: size,
                rgba: rgba.repeat((size * size) as usize),
            },
            hotspot,
            duration_ms,
        }
    }

    #[test]
    fn round_trips_through_the_encoder() {
        let cases = [
            ("static", vec![vec![frame(24, [1, 2, 3, 255], (4, 5), 0)]]),
            (
                "animated, several sizes",
                vec![
                    vec![
                        frame(24, [255, 0, 0, 255], (1, 2), 50),
                        frame(32, [255, 0, 0, 255], (2, 3), 50),
                    ],
                    vec![
                        frame(24, [0, 0, 255, 0], (1, 2), 70),
                        frame(32, [0, 0, 0, 0], (2, 3), 70),
                    ],
                ],
            ),
        ];
        for (description, steps) in cases {
            let decoded = cursor(&encode::cursor(&steps)).expect(description);
            let expected: Vec<Vec<Frame>> = steps
                .into_iter()
                .map(|sizes| {
                    sizes
                        .into_iter()
                        .map(|mut frame| {
                            // Fully transparent pixels lose their colour.
                            frame
                                .bitmap
                                .rgba
                                .as_chunks_mut::<4>()
                                .0
                                .iter_mut()
                                .for_each(|pixel| {
                                    if pixel[3] == 0 {
                                        *pixel = [0; 4];
                                    }
                                });
                            frame
                        })
                        .collect()
                })
                .collect();
            assert_eq!(decoded, expected, "{description}");
        }
    }

    #[test]
    fn rejects_malformed_files() {
        let valid = encode::cursor(&[vec![frame(2, [0; 4], (0, 0), 0)]]);
        let mut wrong_chunk = valid.clone();
        wrong_chunk[32..36].copy_from_slice(&0u32.to_le_bytes());

        let cases: [(&str, Vec<u8>); 4] = [
            ("empty", vec![]),
            ("wrong magic", b"Xcux".repeat(8)),
            ("truncated pixels", valid[..valid.len() - 1].to_vec()),
            ("image chunk isn't an image", wrong_chunk),
        ];
        for (description, data) in cases {
            assert!(cursor(&data).is_err(), "{description}");
        }
    }

    #[test]
    fn index_theme_round_trips_through_the_encoder() {
        let cases = [
            ("Razza Cursors", "Razza Cursors by Me"),
            ("A", ""),
            ("", ""),
        ];
        for (name, comment) in cases {
            assert_eq!(
                index_theme(&encode::index_theme(name, comment)),
                (name.to_string(), comment.to_string()),
                "{name:?}"
            );
        }
    }

    #[test]
    fn index_theme_reads_only_its_own_group() {
        let text = "# A theme\n[Other]\nName=Wrong\n\n[Icon Theme]\n Name = Spaced \nName[de]=Deutsch\n#Comment=Hidden\nInherits=Adwaita\n";
        assert_eq!(index_theme(text), ("Spaced".to_string(), String::new()));
    }

    #[test]
    fn rejects_uneven_frame_counts() {
        let mut steps = vec![vec![
            frame(24, [0; 4], (0, 0), 1),
            frame(32, [0; 4], (0, 0), 1),
        ]];
        steps.push(vec![frame(24, [0; 4], (0, 0), 1)]);
        assert!(matches!(
            cursor(&encode::cursor(&steps)),
            Err(Error::Unsupported { .. })
        ));
    }
}
