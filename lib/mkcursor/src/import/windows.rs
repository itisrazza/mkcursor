//! Reading Windows cursors: `.cur` and `.ani` files.

use std::path::{Path, PathBuf};

use mkcursor_core::{
    Frame,
    windows::{CursorFrame, Image, Role, decode},
};

use super::{Error, Pack, Warning, read_file};
use crate::{export::windows::NOMINAL, io::ProjectStore, render::decode_png, target::Target};

/// Turns one size of a `.cur` file into a frame, decoding it if it's a PNG.
/// `file` names the cursor file in errors.
pub fn frame(file: &str, frame: CursorFrame) -> Result<Frame, Error> {
    let bitmap = match frame.image {
        Image::Bitmap(bitmap) => bitmap,
        Image::Png(png) => decode_png(&png).map_err(|source| Error::Image {
            file: file.to_string(),
            source,
        })?,
    };
    Ok(Frame {
        bitmap,
        hotspot: frame.hotspot,
        duration_ms: frame.duration_ms,
    })
}

/// Reads the cursor scheme at the root of `store`: an `.inf` file and the
/// `.cur` and `.ani` files it lists. The scheme's name comes from the `.inf`,
/// else `fallback_name`; its author from the first `.ani` that names one.
///
/// Roles come only from the `.inf`'s scheme, never from file names.
pub fn read(
    store: &dyn ProjectStore,
    fallback_name: &str,
) -> Result<(Pack<Role>, Vec<Warning>), Error> {
    let files = store.list(Path::new("")).map_err(|source| Error::Read {
        path: PathBuf::new(),
        source,
    })?;
    let inf = find_inf(&files)?;
    let (scheme, roles) =
        decode::install_inf(&text(&read_file(store, &inf)?)).map_err(|source| Error::Decode {
            file: file_name(&inf),
            source,
        })?;

    let mut warnings = Vec::new();
    let mut author = String::new();
    let mut decoded: Vec<(String, Option<Vec<Vec<Frame>>>)> = Vec::new();
    let mut cursors = Vec::new();
    for (role, file) in roles {
        let key = file.to_lowercase();
        if !decoded.iter().any(|(name, _)| *name == key) {
            let steps = cursor(store, &files, &file, &mut author)?;
            if let Err(reason) = &steps {
                warnings.push(Warning::Skipped {
                    file: file.clone(),
                    reason: reason.clone(),
                });
            }
            decoded.push((key.clone(), steps.ok()));
        }
        let (_, steps) = decoded
            .iter()
            .find(|(name, _)| *name == key)
            .expect("each file is decoded once");
        if let Some(steps) = steps {
            cursors.push((role, steps.clone()));
        }
    }

    let pack = Pack {
        target: Target::Windows,
        nominal: Some(NOMINAL),
        name: match scheme.is_empty() {
            true => fallback_name.to_string(),
            false => scheme,
        },
        author,
        cursors,
    };
    Ok((pack, warnings))
}

/// Whether the root of `store` holds an `.inf` file or Windows cursors.
pub(super) fn recognize(store: &dyn ProjectStore) -> bool {
    store.list(Path::new("")).is_ok_and(|files| {
        files
            .iter()
            .any(|file| ["inf", "cur", "ani"].contains(&extension(file).as_str()))
    })
}

/// The `.inf` file: `install.inf`, else the only one.
fn find_inf(files: &[PathBuf]) -> Result<PathBuf, Error> {
    let mut infs: Vec<&PathBuf> = files
        .iter()
        .filter(|file| extension(file) == "inf")
        .collect();
    infs.sort();
    match infs.as_slice() {
        [] => Err(Error::NoScheme),
        [inf] => Ok(inf.to_path_buf()),
        several => several
            .iter()
            .find(|file| file_name(file).eq_ignore_ascii_case("install.inf"))
            .map(|file| file.to_path_buf())
            .ok_or_else(|| Error::SeveralSchemes {
                files: several.iter().map(|file| file_name(file)).collect(),
            }),
    }
}

/// Decodes the cursor file a scheme names, matching its name in any case as
/// Windows does. Problems with the file itself are returned as the reason
/// to skip it.
fn cursor(
    store: &dyn ProjectStore,
    files: &[PathBuf],
    name: &str,
    author: &mut String,
) -> Result<Result<Vec<Vec<Frame>>, String>, Error> {
    let Some(path) = files
        .iter()
        .find(|file| file_name(file).eq_ignore_ascii_case(name))
    else {
        return Ok(Err("the scheme names it, but it isn't in the folder".into()));
    };

    let data = read_file(store, path)?;
    let steps = match data.starts_with(b"RIFF") {
        true => decode::ani(&data).map(|animation| {
            if author.is_empty() {
                *author = animation.author;
            }
            animation.steps
        }),
        false => decode::cur(&data).map(|sizes| vec![sizes]),
    };
    let steps = match steps {
        Ok(steps) => steps,
        Err(error) => return Ok(Err(error.to_string())),
    };

    steps
        .into_iter()
        .map(|sizes| {
            sizes
                .into_iter()
                .map(|size| frame(name, size))
                .collect::<Result<Vec<_>, _>>()
        })
        .collect::<Result<Vec<_>, _>>()
        .map(Ok)
}

/// INF files are UTF-16 with a byte order mark, UTF-8, or else taken as
/// Latin-1, the nearest thing to the ANSI code page they were written in.
fn text(data: &[u8]) -> String {
    if let Some(utf16) = data.strip_prefix(&[0xff, 0xfe]) {
        let units: Vec<u16> = utf16
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    match std::str::from_utf8(data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(data)) {
        Ok(text) => text.to_string(),
        Err(_) => data.iter().map(|&byte| byte as char).collect(),
    }
}

fn extension(path: &Path) -> String {
    path.extension()
        .map(|extension| extension.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_inf_text_in_any_encoding() {
        let cases: [(&str, &[u8], &str); 4] = [
            ("ASCII", b"Scheme", "Scheme"),
            ("UTF-8", "Rareș".as_bytes(), "Rareș"),
            ("UTF-8 with a BOM", b"\xef\xbb\xbfA", "A"),
            ("UTF-16", &[0xff, 0xfe, 0x19, 0x02, b'a', 0], "șa"),
        ];
        for (description, data, expected) in cases {
            assert_eq!(text(data), expected, "{description}");
        }
        assert_eq!(text(b"caf\xe9"), "café", "Latin-1");
    }
}
