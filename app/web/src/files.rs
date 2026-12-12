//! Zips, the built-in example and object URLs for showing images.

use std::{
    cell::RefCell,
    collections::HashMap,
    io::{Cursor, Read, Write},
};

use wasm_bindgen::JsValue;
use web_sys::{Blob, BlobPropertyBag, Url};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::host::Files;

/// Every file in a zip. When all of them sit in one folder, as when a
/// folder is zipped, that folder is dropped from their paths.
pub fn read_zip(data: &[u8]) -> Result<Files, String> {
    let mut archive = ZipArchive::new(Cursor::new(data)).map_err(|error| error.to_string())?;
    let mut files = Files::new();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|error| error.to_string())?;
        if entry.is_dir() {
            continue;
        }
        let Some(path) = entry.enclosed_name() else {
            continue;
        };
        let path = path.to_string_lossy().replace('\\', "/");
        if path
            .split('/')
            .any(|part| part.starts_with('.') || part == "__MACOSX")
        {
            continue;
        }
        let mut data = Vec::new();
        entry
            .read_to_end(&mut data)
            .map_err(|error| error.to_string())?;
        files.insert(path, data);
    }

    let first = files.keys().next().and_then(|path| path.split_once('/'));
    if let Some((folder, _)) = first {
        let prefix = format!("{folder}/");
        if files.keys().all(|path| path.starts_with(&prefix)) {
            files = files
                .into_iter()
                .map(|(path, data)| (path[prefix.len()..].to_string(), data))
                .collect();
        }
    }
    Ok(files)
}

pub fn write_zip<'a>(files: impl IntoIterator<Item = (&'a str, &'a [u8])>) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    for (path, data) in files {
        // Writing into memory only fails on malformed names, which paths
        // from a project never are.
        if zip.start_file(path, options).is_ok() {
            let _ = zip.write_all(data);
        }
    }
    zip.finish().map(Cursor::into_inner).unwrap_or_default()
}

macro_rules! example {
    ($($file:literal),* $(,)?) => {
        &[$(($file, include_bytes!(concat!("../../../example/", $file)))),*]
    };
}

const EXAMPLE: &[(&str, &[u8])] = example![
    "mkcursor.toml",
    "alias.svg",
    "cell.svg",
    "context-menu.svg",
    "copy.svg",
    "default.svg",
    "help.svg",
    "pointer.svg",
    "progress.svg",
    "text.svg",
    "vertical-text.svg",
    "wait.svg",
];

/// The project in `example/`, built into the app.
pub fn example() -> Files {
    EXAMPLE
        .iter()
        .map(|(path, data)| (path.to_string(), data.to_vec()))
        .collect()
}

pub fn mime(path: &str) -> &'static str {
    match path
        .rsplit('.')
        .next()
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("gif") => "image/gif",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("bmp") => "image/bmp",
        Some("css") => "text/css",
        Some("zip") => "application/zip",
        _ => "application/octet-stream",
    }
}

pub fn object_url(data: &[u8], kind: &str) -> String {
    let parts = js_sys::Array::of1(&js_sys::Uint8Array::from(data));
    let options = BlobPropertyBag::new();
    options.set_type(kind);
    Blob::new_with_u8_array_sequence_and_options(&parts, &options)
        .and_then(|blob| Url::create_object_url_with_blob(&blob))
        .unwrap_or_default()
}

thread_local! {
    static URLS: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
}

/// An object URL for one of the project's files, made once per file.
pub fn file_url(path: &str, data: &[u8]) -> String {
    URLS.with_borrow_mut(|urls| {
        urls.entry(path.to_string())
            .or_insert_with(|| object_url(data, mime(path)))
            .clone()
    })
}

/// Forgets the URLs of the project's files, when they may have changed.
pub fn forget_file_urls() {
    URLS.with_borrow_mut(|urls| {
        for url in urls.values() {
            revoke(url);
        }
        urls.clear();
    });
}

/// Frees a URL from [`object_url`], once the page has stopped showing it:
/// images still on screen until the next render would fail to load.
pub fn revoke(url: &str) {
    let url = url.to_string();
    leptos::prelude::set_timeout(
        move || {
            let _: Result<(), JsValue> = Url::revoke_object_url(&url);
        },
        std::time::Duration::from_secs(2),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zips_round_trip_and_drop_a_shared_folder() {
        let zip = write_zip([
            ("pack/a.png", b"a".as_slice()),
            ("pack/cursors/b", b"b".as_slice()),
            ("pack/.hidden", b"h".as_slice()),
            ("__MACOSX/pack/a.png", b"x".as_slice()),
        ]);
        let files = read_zip(&zip).unwrap();
        assert_eq!(
            files.keys().collect::<Vec<_>>(),
            ["a.png", "cursors/b"],
            "hidden files and macOS metadata are left out"
        );
        assert_eq!(files["cursors/b"], b"b");
    }

    #[test]
    fn example_holds_every_file_in_the_example_folder() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../example");
        let mut on_disk: Vec<String> = std::fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap())
            .filter(|entry| entry.file_type().unwrap().is_file())
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        on_disk.sort();
        let built_in: Vec<String> = example().into_keys().collect();
        assert_eq!(built_in, on_disk);
    }
}
