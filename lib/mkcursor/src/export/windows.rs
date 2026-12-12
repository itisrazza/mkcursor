use mkcursor_core::windows::{Animation, CursorFrame, Role, encode};

use super::{Build, Error, Rendition, Warning, file_name, render_by_frame, write};
use crate::render::Artwork;
use crate::{io::ProjectStore, roles, target::Target};

/// Sizes Windows picks from as the cursor size setting changes.
const SIZES: &[u32] = &[32, 48, 64, 96, 128];
/// The size of a cursor at 100% scale.
pub(crate) const NOMINAL: u32 = 32;

/// What [`export`] writes for each cursor.
pub(super) fn renditions(artwork: &Artwork) -> Vec<Rendition> {
    SIZES
        .iter()
        .map(|&size| Rendition::nominal(artwork, size, NOMINAL))
        .collect()
}

pub fn export(build: &Build, output: &mut dyn ProjectStore) -> Result<Vec<Warning>, Error> {
    let fills = roles::fill::<Role>(build.project, Target::Windows);
    let slots: Vec<(Role, &str)> = fills
        .iter()
        .map(|fill| (fill.slot, fill.cursor.as_str()))
        .collect();

    let mut used: Vec<&str> = slots.iter().map(|(_, cursor)| *cursor).collect();
    used.sort();
    used.dedup();

    let files = used
        .iter()
        .map(|&cursor| write_cursor(build, cursor, output).map(|file| (cursor, file)))
        .collect::<Result<Vec<_>, _>>()?;

    let slot_files: Vec<(Role, String)> = slots
        .iter()
        .filter_map(|(slot, cursor)| {
            files
                .iter()
                .find(|(name, _)| name == cursor)
                .map(|(_, file)| (*slot, file.clone()))
        })
        .collect();

    let inf = encode::install_inf(&build.project.metadata.name, &slot_files);
    write(output, "install.inf", &inf_bytes(&inf))?;

    Ok(warnings(build))
}

pub(super) fn warnings(build: &Build) -> Vec<Warning> {
    build.unused(&roles::fill::<Role>(build.project, Target::Windows))
}

/// Setup reads INF files in the ANSI code page unless they are UTF-16 with a
/// byte order mark.
fn inf_bytes(inf: &str) -> Vec<u8> {
    if inf.is_ascii() {
        return inf.as_bytes().to_vec();
    }

    std::iter::once(0xfeff)
        .chain(inf.encode_utf16())
        .flat_map(u16::to_le_bytes)
        .collect()
}

fn write_cursor(
    build: &Build,
    cursor: &str,
    output: &mut dyn ProjectStore,
) -> Result<String, Error> {
    let artwork = &build.artwork[cursor];
    let steps: Vec<Vec<CursorFrame>> = render_by_frame(artwork, &renditions(artwork))
        .into_iter()
        .map(|sizes| sizes.into_iter().map(CursorFrame::from).collect())
        .collect();

    let (file, data) = if artwork.is_animated() {
        let animation = Animation {
            title: cursor.to_string(),
            author: build.project.metadata.author.clone(),
            steps,
        };
        (
            format!("{}.ani", file_name(cursor)),
            encode::ani(&animation),
        )
    } else {
        (format!("{}.cur", file_name(cursor)), encode::cur(&steps[0]))
    };

    write(output, &file, &data)?;
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inf_is_utf16_only_when_it_needs_to_be() {
        let cases: [(&str, &[u8]); 2] = [("ab", b"ab"), ("ș", &[0xff, 0xfe, 0x19, 0x02])];
        for (text, expected) in cases {
            assert_eq!(inf_bytes(text), expected, "{text:?}");
        }
    }
}
