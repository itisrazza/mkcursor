//! Rust's side of `host.js`: files from the browser or the desktop shell.

use std::collections::BTreeMap;

use js_sys::{Array, Uint8Array};
use wasm_bindgen::prelude::*;

/// A project's files by path, with `/` between folders.
pub type Files = BTreeMap<String, Vec<u8>>;

#[wasm_bindgen(module = "/src/host.js")]
extern "C" {
    #[wasm_bindgen(js_name = isDesktop)]
    pub fn is_desktop() -> bool;

    #[wasm_bindgen(js_name = canWriteFolders)]
    pub fn can_write_folders() -> bool;

    #[wasm_bindgen(js_name = pickFolder, catch)]
    async fn pick_folder_js() -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_name = folderName)]
    fn folder_name_js(folder: &JsValue) -> String;

    #[wasm_bindgen(js_name = folderPath)]
    fn folder_path_js(folder: &JsValue) -> String;

    #[wasm_bindgen(js_name = allowFolder, catch)]
    async fn allow_folder_js(folder: &JsValue) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_name = readFolder, catch)]
    async fn read_folder_js(folder: &JsValue, skip: Vec<String>) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_name = readFile, catch)]
    async fn read_file_js(folder: &JsValue, path: &str) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_name = writeFile, catch)]
    async fn write_file_js(folder: &JsValue, path: &str, bytes: &[u8]) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_name = folderIsEmpty, catch)]
    async fn folder_is_empty_js(folder: &JsValue) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_name = reveal, catch)]
    async fn reveal_js(folder: &JsValue, path: &str) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_name = openFile, catch)]
    async fn open_file_js(folder: &JsValue, path: &str) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_name = uploadFolder, catch)]
    async fn upload_folder_js() -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_name = uploadFile, catch)]
    async fn upload_file_js(accept: &str) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_name = download)]
    fn download_js(name: &str, bytes: &[u8], kind: &str);

    #[wasm_bindgen(js_name = recentProjects, catch)]
    async fn recent_projects_js() -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_name = rememberProject, catch)]
    async fn remember_project_js(
        folder: &JsValue,
        name: &str,
        author: &str,
        cursors: u32,
    ) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_name = forgetProject, catch)]
    async fn forget_project_js(key: &str) -> Result<JsValue, JsValue>;
}

/// A folder the user gave access to: a browser folder handle, or a path in
/// the desktop shell.
#[derive(Clone, Debug)]
pub struct Folder(JsValue);

impl Folder {
    pub fn name(&self) -> String {
        folder_name_js(&self.0)
    }

    pub fn path(&self) -> String {
        folder_path_js(&self.0)
    }
}

/// The message of a JavaScript error, for people.
fn message(error: JsValue) -> String {
    error
        .dyn_ref::<js_sys::Error>()
        .map(|error| String::from(error.message()))
        .or_else(|| error.as_string())
        .unwrap_or_else(|| format!("{error:?}"))
}

fn bytes(value: JsValue) -> Vec<u8> {
    Uint8Array::new(&value).to_vec()
}

/// `[[path, bytes], …]` from JavaScript.
fn files(value: JsValue) -> Files {
    Array::from(&value)
        .iter()
        .map(|pair| {
            let pair = Array::from(&pair);
            (
                pair.get(0).as_string().unwrap_or_default(),
                bytes(pair.get(1)),
            )
        })
        .collect()
}

pub async fn pick_folder() -> Result<Option<Folder>, String> {
    let folder = pick_folder_js().await.map_err(message)?;
    Ok((!folder.is_null()).then_some(Folder(folder)))
}

pub async fn allow_folder(folder: &Folder) -> Result<bool, String> {
    let allowed = allow_folder_js(&folder.0).await.map_err(message)?;
    Ok(allowed.as_bool().unwrap_or(false))
}

pub async fn read_folder(folder: &Folder, skip: Vec<String>) -> Result<Files, String> {
    read_folder_js(&folder.0, skip)
        .await
        .map(files)
        .map_err(message)
}

pub async fn read_file(folder: &Folder, path: &str) -> Result<Option<Vec<u8>>, String> {
    let data = read_file_js(&folder.0, path).await.map_err(message)?;
    Ok((!data.is_null()).then(|| bytes(data)))
}

pub async fn write_file(folder: &Folder, path: &str, data: &[u8]) -> Result<(), String> {
    write_file_js(&folder.0, path, data)
        .await
        .map(drop)
        .map_err(|error| format!("writing {path}: {}", message(error)))
}

pub async fn folder_is_empty(folder: &Folder) -> Result<bool, String> {
    let empty = folder_is_empty_js(&folder.0).await.map_err(message)?;
    Ok(empty.as_bool().unwrap_or(false))
}

pub async fn reveal(folder: &Folder, path: &str) -> Result<(), String> {
    reveal_js(&folder.0, path).await.map(drop).map_err(message)
}

pub async fn open_file(folder: &Folder, path: &str) -> Result<(), String> {
    open_file_js(&folder.0, path)
        .await
        .map(drop)
        .map_err(message)
}

/// A folder read once, for browsers that can't open folders in place.
pub async fn upload_folder() -> Result<Option<(String, Files)>, String> {
    let result = upload_folder_js().await.map_err(message)?;
    if result.is_null() {
        return Ok(None);
    }
    let result = Array::from(&result);
    Ok(Some((
        result.get(0).as_string().unwrap_or_default(),
        files(result.get(1)),
    )))
}

pub async fn upload_file(accept: &str) -> Result<Option<(String, Vec<u8>)>, String> {
    let result = upload_file_js(accept).await.map_err(message)?;
    if result.is_null() {
        return Ok(None);
    }
    let result = Array::from(&result);
    Ok(Some((
        result.get(0).as_string().unwrap_or_default(),
        bytes(result.get(1)),
    )))
}

pub fn download(name: &str, data: &[u8], kind: &str) {
    download_js(name, data, kind);
}

/// A project opened before.
#[derive(Clone, Debug)]
pub struct Recent {
    pub key: String,
    pub name: String,
    pub author: String,
    pub cursors: u32,
    pub folder: Folder,
    /// Milliseconds since 1970.
    pub opened: f64,
}

pub async fn recent_projects() -> Result<Vec<Recent>, String> {
    let list = recent_projects_js().await.map_err(message)?;
    let field = |entry: &JsValue, name: &str| js_sys::Reflect::get(entry, &name.into()).ok();
    Ok(Array::from(&list)
        .iter()
        .filter_map(|entry| {
            Some(Recent {
                key: field(&entry, "key")?.as_string()?,
                name: field(&entry, "name")?.as_string()?,
                author: field(&entry, "author")?.as_string().unwrap_or_default(),
                cursors: field(&entry, "cursors")?.as_f64().unwrap_or(0.0) as u32,
                folder: Folder(field(&entry, "folder")?),
                opened: field(&entry, "opened")?.as_f64().unwrap_or(0.0),
            })
        })
        .collect())
}

pub async fn remember_project(folder: &Folder, name: &str, author: &str, cursors: u32) {
    // Recent projects are a convenience; failing to keep one is no error.
    let _ = remember_project_js(&folder.0, name, author, cursors).await;
}

pub async fn forget_project(key: &str) {
    let _ = forget_project_js(key).await;
}
