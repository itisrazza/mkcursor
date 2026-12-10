use mkcursor_core::{
    Bitmap,
    macursor::{Cursor, Role, Theme, encode},
};

use super::{Build, Error, Warning, file_name, render_error, write};
use crate::{io::ProjectStore, render::encode_png, roles, target::Target};

const SCALES: &[u32] = &[1, 2, 5, 10];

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

    let mut warnings = build.unused(&fills);

    let cursors = used
        .iter()
        .map(|&cursor| {
            let (entry, warning) = cursor_entry(build, cursor)?;
            warnings.extend(warning);
            Ok((cursor, entry))
        })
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

    Ok(warnings)
}

fn cursor_entry(build: &Build, cursor: &str) -> Result<(Cursor, Option<Warning>), Error> {
    let artwork = &build.artwork[cursor];
    let points = artwork.base_size();

    let representations = SCALES
        .iter()
        .map(|scale| {
            let frames = artwork.render(*scale as f64, points * scale);
            encode_png(&stack_vertically(frames.iter().map(|frame| &frame.bitmap)))
        })
        .collect::<Result<_, _>>()
        .map_err(render_error(cursor))?;

    let (duration_ms, warning) = match artwork.is_animated() {
        true => build.uniform_duration(cursor),
        false => (1000, None),
    };

    let entry = Cursor {
        points: (points as f64, points as f64),
        hotspot: artwork.hotspot_at(1.0),
        frame_count: artwork.durations.len(),
        frame_duration_s: duration_ms as f64 / 1000.0,
        representations,
    };

    Ok((entry, warning))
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
