// Where the app's files come from and go to. The browser gives folders
// through the File System Access API where it has one, and plain file inputs
// elsewhere; the desktop shell gives them through Tauri commands. Everything
// here moves bytes only: mkcursor itself runs in Rust.

const tauri = () => window.__TAURI__?.core;

export function isDesktop() {
  return tauri() !== undefined;
}

/// Whether folders can be opened and written in place.
export function canWriteFolders() {
  return isDesktop() || typeof window.showDirectoryPicker === "function";
}

/// A folder the user picks, as an opaque handle, or null if they cancel.
export async function pickFolder() {
  if (isDesktop()) {
    const path = await tauri().invoke("pick_folder");
    return path === null ? null : { desktop: path };
  }
  try {
    return await window.showDirectoryPicker({ id: "mkcursor", mode: "readwrite" });
  } catch (error) {
    if (error.name === "AbortError") return null;
    throw error;
  }
}

export function folderName(folder) {
  if (folder.desktop !== undefined) {
    const parts = folder.desktop.split(/[\\/]/).filter((part) => part !== "");
    return parts[parts.length - 1] ?? folder.desktop;
  }
  return folder.name;
}

/// The folder's path where the system has one, for showing people.
export function folderPath(folder) {
  return folder.desktop ?? folder.name;
}

/// Asks again for access to a folder from an earlier visit. Browsers only
/// ask after a click.
export async function allowFolder(folder) {
  if (folder.desktop !== undefined) return true;
  const options = { mode: "readwrite" };
  if ((await folder.queryPermission(options)) === "granted") return true;
  return (await folder.requestPermission(options)) === "granted";
}

/// Every file under the folder as [path, bytes] pairs, paths with `/`.
/// Folders named in `skip` (paths from the root) and hidden ones are left
/// out.
export async function readFolder(folder, skip) {
  if (folder.desktop !== undefined) {
    const paths = await tauri().invoke("list_files", { root: folder.desktop, skip });
    const files = [];
    for (const path of paths) {
      files.push([path, await readFile(folder, path)]);
    }
    return files;
  }

  const files = [];
  async function walk(directory, prefix) {
    for await (const [name, entry] of directory.entries()) {
      const path = prefix + name;
      if (name.startsWith(".")) continue;
      if (entry.kind === "directory") {
        if (!skip.includes(path)) await walk(entry, path + "/");
      } else {
        const file = await entry.getFile();
        files.push([path, new Uint8Array(await file.arrayBuffer())]);
      }
    }
  }
  await walk(folder, "");
  return files;
}

/// One file's bytes, or null if it isn't there.
export async function readFile(folder, path) {
  if (folder.desktop !== undefined) {
    try {
      return new Uint8Array(await tauri().invoke("read_file", { root: folder.desktop, path }));
    } catch (error) {
      if (String(error).includes("NotFound")) return null;
      throw error;
    }
  }
  try {
    const parts = path.split("/");
    let directory = folder;
    for (const part of parts.slice(0, -1)) {
      directory = await directory.getDirectoryHandle(part);
    }
    const file = await (await directory.getFileHandle(parts[parts.length - 1])).getFile();
    return new Uint8Array(await file.arrayBuffer());
  } catch (error) {
    if (error.name === "NotFoundError") return null;
    throw error;
  }
}

/// Writes a file, making the folders it needs.
export async function writeFile(folder, path, bytes) {
  if (folder.desktop !== undefined) {
    await tauri().invoke("write_file", bytes, {
      headers: { root: encodeURIComponent(folder.desktop), path: encodeURIComponent(path) },
    });
    return;
  }
  const parts = path.split("/");
  let directory = folder;
  for (const part of parts.slice(0, -1)) {
    directory = await directory.getDirectoryHandle(part, { create: true });
  }
  const file = await directory.getFileHandle(parts[parts.length - 1], { create: true });
  const writable = await file.createWritable();
  await writable.write(bytes);
  await writable.close();
}

/// Whether the folder holds anything, so new projects don't land on old
/// work.
export async function folderIsEmpty(folder) {
  if (folder.desktop !== undefined) {
    return (await tauri().invoke("list_files", { root: folder.desktop, skip: [] })).length === 0;
  }
  for await (const _ of folder.keys()) return false;
  return true;
}

/// Opens the folder in the system's file manager. Desktop only.
export async function reveal(folder, path) {
  if (folder.desktop !== undefined) {
    await tauri().invoke("reveal", { root: folder.desktop, path });
  }
}

/// Opens a file in the app the system uses for it, such as the editor the
/// art was drawn in. Desktop only.
export async function openFile(folder, path) {
  if (folder.desktop !== undefined) {
    await tauri().invoke("open_file", { root: folder.desktop, path });
  }
}

function input(configure) {
  return new Promise((resolve) => {
    const element = document.createElement("input");
    element.type = "file";
    configure(element);
    element.addEventListener("change", () => resolve(element.files));
    element.addEventListener("cancel", () => resolve(null));
    element.click();
  });
}

async function pairs(files, path) {
  const result = [];
  for (const file of files) {
    result.push([path(file), new Uint8Array(await file.arrayBuffer())]);
  }
  return result;
}

/// A folder's files read once, for browsers without folder access. Returns
/// [folder name, [[path, bytes]]], or null.
export async function uploadFolder() {
  const files = await input((element) => (element.webkitdirectory = true));
  if (files === null || files.length === 0) return null;
  const strip = (file) => file.webkitRelativePath.split("/").slice(1).join("/");
  const name = files[0].webkitRelativePath.split("/")[0];
  const kept = [...files].filter((file) =>
    strip(file).split("/").every((part) => !part.startsWith(".")),
  );
  return [name, await pairs(kept, strip)];
}

/// One file the user picks, as [name, bytes], or null.
export async function uploadFile(accept) {
  const files = await input((element) => (element.accept = accept));
  if (files === null || files.length === 0) return null;
  return [files[0].name, new Uint8Array(await files[0].arrayBuffer())];
}

export function download(name, bytes, type) {
  const url = URL.createObjectURL(new Blob([bytes], { type }));
  const link = document.createElement("a");
  link.href = url;
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), 10000);
}

// Recent projects. Browsers keep folder handles in IndexedDB, which can
// hold them; the desktop keeps paths.

function database() {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open("mkcursor", 1);
    request.onupgradeneeded = () => request.result.createObjectStore("recent", { keyPath: "key" });
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });
}

function transact(mode, work) {
  return database().then(
    (db) =>
      new Promise((resolve, reject) => {
        const transaction = db.transaction("recent", mode);
        const result = work(transaction.objectStore("recent"));
        transaction.oncomplete = () => resolve(result.result);
        transaction.onerror = () => reject(transaction.error);
      }),
  );
}

/// Recent projects, newest first: { key, name, author, cursors, folder,
/// opened }.
export async function recentProjects() {
  const all = await transact("readonly", (store) => store.getAll());
  return all.sort((a, b) => b.opened - a.opened).slice(0, 20);
}

export async function rememberProject(folder, name, author, cursors) {
  const key = folderPath(folder);
  const entry = { key, name, author, cursors, folder, opened: Date.now() };
  // Two folders can share a name in the browser; the newest wins.
  await transact("readwrite", (store) => store.put(entry));
}

export async function forgetProject(key) {
  await transact("readwrite", (store) => store.delete(key));
}
