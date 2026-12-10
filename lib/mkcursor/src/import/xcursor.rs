//! Reading an Xcursor theme folder: `index.theme` and `cursors/`.

use std::path::Path;

use mkcursor_core::{
    Frame, Slot,
    xcursor::{Role, decode},
};

use super::{Error, Pack, Warning, read_file};
use crate::{export::xcursor::NOMINAL, io::ProjectStore, target::Target};

/// Reads the theme at the root of `store`. Its name comes from
/// `index.theme`, else `fallback_name`; its author from a comment of the
/// form mkcursor writes, `<name> by <author>`.
///
/// Each file in `cursors/` named after a role, by its standard name or a
/// legacy alias, fills that role. When names for one role disagree, the
/// standard name wins, then aliases in order.
pub fn read(
    store: &dyn ProjectStore,
    fallback_name: &str,
) -> Result<(Pack<Role>, Vec<Warning>), Error> {
    let (name, comment) = match store.get(Path::new("index.theme")) {
        Ok(data) => decode::index_theme(&String::from_utf8_lossy(&data)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Default::default(),
        Err(source) => Err(Error::Read {
            path: "index.theme".into(),
            source,
        })?,
    };
    let name = match name.is_empty() {
        true => fallback_name.to_string(),
        false => name,
    };
    let author = comment
        .strip_prefix(&format!("{name} by "))
        .unwrap_or_default()
        .to_string();

    let mut warnings = Vec::new();
    let mut paths = store
        .list(Path::new("cursors"))
        .map_err(|source| Error::Read {
            path: "cursors".into(),
            source,
        })?;
    paths.sort();

    let mut decoded: Vec<(String, Vec<Vec<Frame>>)> = Vec::new();
    for path in paths {
        let file = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let known = Role::ALL
            .iter()
            .any(|role| role.file_names().contains(&file.as_str()));
        if !known {
            warnings.push(Warning::Skipped {
                file,
                reason: "it isn't a cursor name mkcursor knows".into(),
            });
            continue;
        }
        match decode::cursor(&read_file(store, &path)?) {
            Ok(steps) => decoded.push((file, steps)),
            Err(error) => warnings.push(Warning::Skipped {
                file,
                reason: error.to_string(),
            }),
        }
    }

    let cursors = Role::ALL
        .iter()
        .filter_map(|&role| {
            let mut found = role
                .file_names()
                .into_iter()
                .filter_map(|name| decoded.iter().find(|(file, _)| file == name));
            let (kept, steps) = found.next()?;
            warnings.extend(found.filter(|(_, other)| other != steps).map(|(file, _)| {
                Warning::Differs {
                    file: file.clone(),
                    kept: kept.clone(),
                }
            }));
            Some((role, steps.clone()))
        })
        .collect();

    let pack = Pack {
        target: Target::Xcursor,
        nominal: Some(NOMINAL),
        name,
        author,
        cursors,
    };
    Ok((pack, warnings))
}
