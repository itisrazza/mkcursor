//! Reading a MaCursor `.cursor` theme.

use std::path::{Path, PathBuf};

use mkcursor_core::{
    Bitmap, Frame,
    macursor::{Role, decode},
};

use super::{Error, Pack, Warning, read_file};
use crate::{io::ProjectStore, render::decode_png, target::Target};

/// Reads the `.cursor` theme at the root of `store`.
///
/// One point is one pixel at 1x, and each representation is used at its own
/// scale: its width over the cursor's width in points. Animation frames,
/// stacked from the top down, are split apart.
pub fn read(
    store: &dyn ProjectStore,
    fallback_name: &str,
) -> Result<(Pack<Role>, Vec<Warning>), Error> {
    let path = find(store)?.ok_or(Error::Unrecognized)?;
    let file = path.to_string_lossy().into_owned();
    let theme = decode::theme(&read_file(store, &path)?).map_err(|source| Error::Decode {
        file: file.clone(),
        source,
    })?;

    let mut warnings = Vec::new();
    let mut cursors = Vec::new();
    for (role, cursor) in theme.cursors {
        let duration_ms = (cursor.frame_duration_s * 1000.0).round() as u32;
        let mut steps: Vec<Vec<Frame>> = vec![Vec::new(); cursor.frame_count];
        for png in &cursor.representations {
            let stacked = decode_png(png).map_err(|source| Error::Image {
                file: file.clone(),
                source,
            })?;
            let scale = stacked.width as f64 / cursor.points.0;
            let hotspot = (
                (cursor.hotspot.0 * scale).floor() as u32,
                (cursor.hotspot.1 * scale).floor() as u32,
            );
            let Some(frames) = split(&stacked, cursor.frame_count) else {
                warnings.push(Warning::Skipped {
                    file: format!("{file}: {} at {scale}x", role_name(role)),
                    reason: format!(
                        "its height doesn't divide into {} frames",
                        cursor.frame_count
                    ),
                });
                continue;
            };
            for (step, bitmap) in steps.iter_mut().zip(frames) {
                step.push(Frame {
                    bitmap,
                    hotspot,
                    duration_ms: match cursor.frame_count {
                        1 => 0,
                        _ => duration_ms,
                    },
                });
            }
        }
        cursors.push((role, steps));
    }

    let pack = Pack {
        target: Target::MaCursor,
        nominal: None,
        name: match theme.name.is_empty() {
            true => fallback_name.to_string(),
            false => theme.name,
        },
        author: theme.creator,
        cursors,
    };
    Ok((pack, warnings))
}

/// The theme file: the only `.cursor` file at the root of `store`.
pub(super) fn find(store: &dyn ProjectStore) -> Result<Option<PathBuf>, Error> {
    let mut themes: Vec<PathBuf> = store
        .list(Path::new(""))
        .unwrap_or_default()
        .into_iter()
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("cursor"))
        })
        .collect();
    themes.sort();
    match themes.len() {
        0 | 1 => Ok(themes.pop()),
        _ => Err(Error::SeveralThemes {
            files: themes
                .iter()
                .map(|path| path.to_string_lossy().into_owned())
                .collect(),
        }),
    }
}

/// Splits frames stacked vertically, if they're of equal height.
fn split(stacked: &Bitmap, count: usize) -> Option<Vec<Bitmap>> {
    let height = stacked.height as usize;
    if count == 0 || !height.is_multiple_of(count) {
        return None;
    }
    let frame_height = height / count;
    let row = stacked.width as usize * 4;
    Some(
        stacked
            .rgba
            .chunks(row * frame_height)
            .map(|rgba| Bitmap {
                width: stacked.width,
                height: frame_height as u32,
                rgba: rgba.to_vec(),
            })
            .collect(),
    )
}

fn role_name(role: Role) -> &'static str {
    use mkcursor_core::Slot;
    role.name()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_stacked_frames() {
        let stacked = Bitmap {
            width: 1,
            height: 3,
            rgba: [[1, 0, 0, 255], [2, 0, 0, 255], [3, 0, 0, 255]].concat(),
        };
        let frames = split(&stacked, 3).expect("three rows split into three frames");
        let firsts: Vec<u8> = frames.iter().map(|frame| frame.rgba[0]).collect();
        assert_eq!(firsts, [1, 2, 3]);
        assert!(frames.iter().all(|frame| frame.height == 1));

        let cases = [(1, true), (2, false), (0, false)];
        for (count, splits) in cases {
            assert_eq!(split(&stacked, count).is_some(), splits, "{count} frames");
        }
    }
}
