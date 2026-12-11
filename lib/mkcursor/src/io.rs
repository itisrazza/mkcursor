use std::{
    collections::HashMap,
    fmt::Debug,
    fs::File,
    io::{Read, Write},
    path::{Path, PathBuf},
};

pub trait ProjectStore: Debug {
    fn get(&self, path: &Path) -> std::io::Result<Vec<u8>>;
    fn put(&mut self, path: &Path, data: &[u8]) -> std::io::Result<()>;
    /// The files directly inside `directory`, as paths from the store's root.
    fn list(&self, directory: &Path) -> std::io::Result<Vec<PathBuf>>;
}

#[derive(Debug)]
pub struct DirectoryStore {
    path: PathBuf,
}

impl DirectoryStore {
    pub fn new<P: Into<PathBuf>>(path: P) -> Self {
        Self { path: path.into() }
    }
}

impl ProjectStore for DirectoryStore {
    fn get(&self, path: &Path) -> std::io::Result<Vec<u8>> {
        File::open(self.path.join(path)).and_then(|mut file| {
            let mut buf = Vec::new();
            file.read_to_end(&mut buf)?;

            Ok(buf)
        })
    }

    fn put(&mut self, path: &Path, data: &[u8]) -> std::io::Result<()> {
        let path = self.path.join(path);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        File::create(path).and_then(|mut file| file.write_all(data))
    }

    fn list(&self, directory: &Path) -> std::io::Result<Vec<PathBuf>> {
        std::fs::read_dir(self.path.join(directory))?
            // Symbolic links are followed, as Xcursor themes link aliases;
            // broken ones are left out.
            .filter_map(|entry| match entry {
                Ok(entry) => match std::fs::metadata(entry.path()) {
                    Ok(metadata) if metadata.is_file() => {
                        Some(Ok(directory.join(entry.file_name())))
                    }
                    Ok(_) => None,
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
                    Err(error) => Some(Err(error)),
                },
                Err(error) => Some(Err(error)),
            })
            .collect()
    }
}

#[derive(Debug, Default)]
pub struct MemoryStore {
    files: HashMap<PathBuf, Vec<u8>>,
}

impl MemoryStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn files(&self) -> &HashMap<PathBuf, Vec<u8>> {
        &self.files
    }
}

impl ProjectStore for MemoryStore {
    fn get(&self, path: &Path) -> std::io::Result<Vec<u8>> {
        self.files
            .get(path)
            .cloned()
            .ok_or(std::io::Error::from(std::io::ErrorKind::NotFound))
    }

    fn put(&mut self, path: &Path, data: &[u8]) -> std::io::Result<()> {
        self.files.insert(path.into(), data.to_vec());
        Ok(())
    }

    fn list(&self, directory: &Path) -> std::io::Result<Vec<PathBuf>> {
        Ok(self
            .files
            .keys()
            .filter(|path| path.parent() == Some(directory))
            .cloned()
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_store_lists_only_direct_children() {
        let mut store = MemoryStore::new();
        for path in ["a.png", "b/c.png", "b/d/e.png"] {
            store.put(Path::new(path), b"").unwrap();
        }

        let cases = [("", vec!["a.png"]), ("b", vec!["b/c.png"]), ("x", vec![])];
        for (directory, expected) in cases {
            let mut listed = store.list(Path::new(directory)).unwrap();
            listed.sort();
            let expected: Vec<PathBuf> = expected.into_iter().map(PathBuf::from).collect();
            assert_eq!(listed, expected, "{directory:?}");
        }
    }
}
