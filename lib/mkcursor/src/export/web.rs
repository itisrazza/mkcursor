use std::fmt::Write;

use super::{Build, Error, Rendition, Warning, file_name, render_error, write};
use crate::{
    io::ProjectStore,
    render::{Artwork, encode_png},
    roles,
};

const SCALES: &[u32] = &[1, 2];

/// What [`export`] writes for each cursor.
pub(super) fn renditions(artwork: &Artwork) -> Vec<Rendition> {
    SCALES
        .iter()
        .map(|&scale| Rendition::scaled(artwork, scale))
        .collect()
}

pub fn export(build: &Build, output: &mut dyn ProjectStore) -> Result<Vec<Warning>, Error> {
    let metadata = &build.project.metadata;
    let mut css = format!(
        "/*\n * {} by {}\n{} */\n",
        metadata.name.replace("*/", "* /"),
        metadata.author.replace("*/", "* /"),
        metadata
            .license
            .as_ref()
            .map(|license| format!(" * {}\n", license.replace("*/", "* /")))
            .unwrap_or_default()
    );

    for (cursor, artwork) in web_cursors(build) {
        let base = file_name(cursor);
        let images = SCALES
            .iter()
            .zip(renditions(artwork))
            .map(|(&scale, rendition)| {
                let file = match scale {
                    1 => format!("{base}.png"),
                    scale => format!("{base}@{scale}x.png"),
                };
                let frame = rendition.render(artwork).swap_remove(0);
                let png = encode_png(&frame.bitmap).map_err(render_error(cursor))?;
                write(output, &file, &png)?;
                Ok((scale, file))
            })
            .collect::<Result<Vec<_>, Error>>()?;

        let (x, y) = artwork.render(1.0, artwork.base_size())[0].hotspot;
        let fallback = build.project.cursors[cursor]
            .assignment
            .map_or("auto", |assignment| assignment.name());
        let image_set = images
            .iter()
            .map(|(scale, file)| format!("url(\"{file}\") {scale}x"))
            .collect::<Vec<_>>()
            .join(", ");

        // Each declaration overrides the last only where the browser
        // understands it.
        writeln!(
            css,
            "\n.cursor-{class} {{\n  cursor: url(\"{base}.png\") {x} {y}, {fallback};\n  cursor: -webkit-image-set({image_set}) {x} {y}, {fallback};\n  cursor: image-set({image_set}) {x} {y}, {fallback};\n}}",
            class = css_identifier(cursor),
        )
        .expect("writing to a String never fails");
    }

    write(output, "cursors.css", css.as_bytes())?;
    Ok(warnings(build))
}

/// Cursors that only claim other targets' roles aren't for the web.
fn web_cursors<'a>(build: &'a Build) -> impl Iterator<Item = (&'a String, &'a Artwork)> {
    build
        .artwork
        .iter()
        .filter(|(cursor, _)| !roles::is_target_only(build.project, cursor))
}

pub(super) fn warnings(build: &Build) -> Vec<Warning> {
    web_cursors(build)
        .filter(|(_, artwork)| artwork.is_animated())
        .map(|(cursor, _)| Warning::StaticOnly {
            cursor: cursor.clone(),
        })
        .collect()
}

fn css_identifier(name: &str) -> String {
    name.chars()
        .map(|character| match character {
            'a'..='z' | 'A'..='Z' | '0'..='9' | '-' | '_' => character,
            _ => '_',
        })
        .collect()
}
