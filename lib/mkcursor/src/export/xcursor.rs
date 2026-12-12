use std::path::PathBuf;

use mkcursor_core::xcursor::{Role, encode};

use super::{Build, Error, Rendition, Warning, file_name, render_by_frame, write};
use crate::render::Artwork;
use crate::{io::ProjectStore, roles, target::Target};

/// Common cursor sizes across GNOME, KDE and XFCE scaling settings.
const SIZES: &[u32] = &[24, 32, 48, 64, 96];
/// The default `XCURSOR_SIZE`.
pub(crate) const NOMINAL: u32 = 24;

/// What [`export`] writes for each cursor.
pub(super) fn renditions(artwork: &Artwork) -> Vec<Rendition> {
    SIZES
        .iter()
        .map(|&size| Rendition::nominal(artwork, size, NOMINAL))
        .collect()
}

pub fn export(build: &Build, output: &mut dyn ProjectStore) -> Result<Vec<Warning>, Error> {
    let metadata = &build.project.metadata;
    let theme = PathBuf::from(file_name(&metadata.name));

    let comment = format!("{} by {}", metadata.name, metadata.author);
    write(
        output,
        theme.join("index.theme"),
        encode::index_theme(&metadata.name, &comment).as_bytes(),
    )?;

    let fills = roles::fill::<Role>(build.project, Target::Xcursor);

    let mut used: Vec<&str> = fills.iter().map(|fill| fill.cursor.as_str()).collect();
    used.sort();
    used.dedup();

    let encoded = used
        .iter()
        .map(|&cursor| {
            (cursor, {
                let artwork = &build.artwork[cursor];
                encode::cursor(&render_by_frame(artwork, &renditions(artwork)))
            })
        })
        .collect::<Vec<_>>();

    // Every name gets its own copy rather than a symlink, so the theme
    // survives being zipped or copied on systems without symlinks.
    for fill in &fills {
        let (_, data) = encoded
            .iter()
            .find(|(name, _)| *name == fill.cursor)
            .expect("every filled role's cursor is encoded");

        for name in fill.slot.file_names() {
            write(output, theme.join("cursors").join(name), data)?;
        }
    }

    Ok(warnings(build))
}

pub(super) fn warnings(build: &Build) -> Vec<Warning> {
    build.unused(&roles::fill::<Role>(build.project, Target::Xcursor))
}
