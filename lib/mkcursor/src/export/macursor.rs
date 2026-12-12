use mkcursor_core::{
    Bitmap,
    macursor::{Cursor, Role, Theme, encode},
};

use super::{Build, Error, Rendition, Warning, file_name, render_error, write};
use crate::render::Artwork;
use crate::{io::ProjectStore, render::encode_png, roles, target::Target};

const SCALES: &[u32] = &[1, 2, 5, 10];

/// What [`export`] writes for each cursor.
pub(super) fn renditions(artwork: &Artwork) -> Vec<Rendition> {
    SCALES
        .iter()
        .map(|&scale| Rendition::scaled(artwork, scale))
        .collect()
}

pub fn export(build: &Build, output: &mut dyn ProjectStore) -> Result<Vec<Warning>, Error> {
    let metadata = &build.project.metadata;
    let fills = roles::fill::<Role>(build.project, Target::MaCursor);
    let slots: Vec<(Role, &str)> = fills
        .iter()
        .map(|fill| (fill.slot, fill.cursor.as_str()))
        .collect();

    let mut used: Vec<&str> = slots.iter().map(|(_, cursor)| *cursor).collect();
    used.sort();
    used.dedup();

    let cursors = used
        .iter()
        .map(|&cursor| Ok((cursor, cursor_entry(build, cursor)?)))
        .collect::<Result<Vec<_>, Error>>()?;

    let theme = Theme {
        name: metadata.name.clone(),
        creator: metadata.author.clone(),
        identifier: metadata
            .name
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .collect(),
        cursors: slots
            .iter()
            .map(|(slot, cursor)| {
                let (_, entry) = cursors
                    .iter()
                    .find(|(name, _)| name == cursor)
                    .expect("every slot's cursor has an entry");
                (*slot, entry.clone())
            })
            .collect(),
    };

    write(
        output,
        format!("{}.cursor", file_name(&metadata.name)),
        encode::theme(&theme).as_bytes(),
    )?;

    Ok(warnings(build))
}

pub(super) fn warnings(build: &Build) -> Vec<Warning> {
    let fills = roles::fill::<Role>(build.project, Target::MaCursor);
    let mut used: Vec<&str> = fills.iter().map(|fill| fill.cursor.as_str()).collect();
    used.sort();
    used.dedup();

    let mut warnings = build.unused(&fills);
    warnings.extend(
        used.into_iter()
            .filter(|cursor| build.artwork[*cursor].is_animated())
            .filter_map(|cursor| build.uniform_duration(cursor).1),
    );
    warnings
}

fn cursor_entry(build: &Build, cursor: &str) -> Result<Cursor, Error> {
    let artwork = &build.artwork[cursor];
    let points = artwork.base_size();

    let representations = renditions(artwork)
        .iter()
        .map(|rendition| {
            let frames = rendition.render(artwork);
            encode_png(&stack_vertically(frames.iter().map(|frame| &frame.bitmap)))
        })
        .collect::<Result<_, _>>()
        .map_err(render_error(cursor))?;

    let duration_ms = match artwork.is_animated() {
        true => build.uniform_duration(cursor).0,
        false => 1000,
    };

    let entry = Cursor {
        points: (points as f64, points as f64),
        hotspot: artwork.hotspot_at(1.0),
        frame_count: artwork.durations.len(),
        frame_duration_s: duration_ms as f64 / 1000.0,
        representations,
    };

    Ok(entry)
}

fn stack_vertically<'a>(bitmaps: impl Iterator<Item = &'a Bitmap>) -> Bitmap {
    bitmaps.fold(
        Bitmap {
            width: 0,
            height: 0,
            rgba: Vec::new(),
        },
        |mut stacked, bitmap| {
            stacked.width = bitmap.width;
            stacked.height += bitmap.height;
            stacked.rgba.extend_from_slice(&bitmap.rgba);
            stacked
        },
    )
}
