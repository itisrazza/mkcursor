//! The mkcursor desktop app: the web app (`app/web`) in a native window.
//!
//! The web app does all the work in WebAssembly. This shell only gives it
//! what a browser can't: a folder picker that returns a path, reading and
//! writing files under folders the user picked, and showing files in the
//! system's file manager.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::{
    fs,
    path::{Component, Path, PathBuf},
};

use tauri::ipc::{InvokeBody, Request, Response};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

/// Asks for a folder; `None` if the user cancels.
#[tauri::command]
async fn pick_folder(app: tauri::AppHandle) -> Option<String> {
    app.dialog()
        .file()
        .blocking_pick_folder()
        .and_then(|path| path.into_path().ok())
        .map(|path| path.to_string_lossy().into_owned())
}

/// `path` under `root`, refusing paths that would leave it.
fn resolve(root: &str, path: &str) -> Result<PathBuf, String> {
    let relative = Path::new(path);
    let stays_inside = relative
        .components()
        .all(|component| matches!(component, Component::Normal(_) | Component::CurDir));
    if !stays_inside {
        return Err(format!("{path} isn't inside the project's folder"));
    }
    Ok(Path::new(root).join(relative))
}

/// Every file under `root`, as `/`-separated paths, leaving out hidden
/// files and folders and the folders in `skip`.
#[tauri::command]
fn list_files(root: String, skip: Vec<String>) -> Result<Vec<String>, String> {
    fn walk(
        directory: &Path,
        prefix: &str,
        skip: &[String],
        files: &mut Vec<String>,
    ) -> std::io::Result<()> {
        for entry in fs::read_dir(directory)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let path = format!("{prefix}{name}");
            let kind = entry.file_type()?;
            if kind.is_dir() {
                if !skip.contains(&path) {
                    walk(&entry.path(), &format!("{path}/"), skip, files)?;
                }
            } else if entry.path().is_file() {
                files.push(path);
            }
        }
        Ok(())
    }

    let mut files = Vec::new();
    walk(Path::new(&root), "", &skip, &mut files).map_err(|error| error.to_string())?;
    files.sort();
    Ok(files)
}

/// A file's bytes. A missing file is the error `NotFound`.
#[tauri::command]
fn read_file(root: String, path: String) -> Result<Response, String> {
    match fs::read(resolve(&root, &path)?) {
        Ok(data) => Ok(Response::new(data)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Err("NotFound".into()),
        Err(error) => Err(format!("reading {path}: {error}")),
    }
}

/// Decodes `%XX` escapes, as `encodeURIComponent` writes them.
fn decode(value: &str) -> Result<String, String> {
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            let hex = value
                .get(index + 1..index + 3)
                .and_then(|hex| u8::from_str_radix(hex, 16).ok())
                .ok_or("a header isn't URI-encoded")?;
            decoded.push(hex);
            index += 3;
        } else {
            decoded.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(decoded).map_err(|_| "a header isn't UTF-8".to_string())
}

/// Writes the request's body to the file named by the `root` and `path`
/// headers, creating folders as needed. Raw bytes skip JSON encoding.
#[tauri::command]
fn write_file(request: Request<'_>) -> Result<(), String> {
    let header = |name: &str| {
        request
            .headers()
            .get(name)
            .and_then(|value| value.to_str().ok())
            .ok_or_else(|| format!("missing the {name} header"))
            .and_then(decode)
    };
    let root = header("root")?;
    let path = header("path")?;
    let InvokeBody::Raw(data) = request.body() else {
        return Err("expected the file's bytes".into());
    };
    let target = resolve(&root, &path)?;
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("creating {}: {error}", parent.display()))?;
    }
    fs::write(&target, data).map_err(|error| format!("writing {path}: {error}"))
}

/// Shows a file or folder in the system's file manager.
#[tauri::command]
fn reveal(app: tauri::AppHandle, root: String, path: String) -> Result<(), String> {
    let target = resolve(&root, &path)?;
    app.opener()
        .reveal_item_in_dir(target)
        .map_err(|error| error.to_string())
}

/// Opens a file in the app the system uses for it, such as the editor the
/// art was drawn in.
#[tauri::command]
fn open_file(app: tauri::AppHandle, root: String, path: String) -> Result<(), String> {
    let target = resolve(&root, &path)?;
    app.opener()
        .open_path(target.to_string_lossy(), None::<&str>)
        .map_err(|error| error.to_string())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            pick_folder,
            list_files,
            read_file,
            write_file,
            reveal,
            open_file
        ])
        .run(tauri::generate_context!())
        .expect("the window opens");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_stay_inside_the_folder() {
        assert!(resolve("/p", "cursors/a.png").is_ok());
        assert!(resolve("/p", "./a.png").is_ok());
        for path in ["../a.png", "a/../../b", "/etc/passwd"] {
            assert!(resolve("/p", path).is_err(), "{path}");
        }
    }

    #[test]
    fn decodes_uri_components() {
        assert_eq!(
            decode("output%2Fweb%2Fa%20b.png").unwrap(),
            "output/web/a b.png"
        );
        assert_eq!(decode("%E2%80%94").unwrap(), "—");
        assert!(decode("%zz").is_err());
    }
}
