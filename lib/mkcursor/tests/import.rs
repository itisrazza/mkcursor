//! Importing packs mkcursor built, and hand-made quirks of real ones.

use std::path::Path;

use mkcursor::{
    export::Build,
    import::{self, Warning},
    io::{MemoryStore, ProjectStore},
    project::{PROJECT_FILE, Project},
    roles,
    target::Target,
};

fn example_project() -> Project {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example");
    Project::open(directory.as_path()).expect("example project opens")
}

/// The files under `prefix` in `store`, as a store of their own.
fn subfolder(store: &MemoryStore, prefix: &str) -> MemoryStore {
    let mut folder = MemoryStore::new();
    for (path, data) in store.files() {
        if let Ok(relative) = path.strip_prefix(prefix) {
            folder.put(relative, data).unwrap();
        }
    }
    folder
}

fn example_theme() -> MemoryStore {
    let project = example_project();
    let build = Build::new(&project).expect("example builds");
    let mut output = MemoryStore::new();
    build.export(Target::Xcursor, &mut output).unwrap();
    subfolder(&output, "Razza Cursors")
}

#[test]
fn imports_an_xcursor_theme_mkcursor_built() {
    let original = example_project();
    let mut theme = example_theme();
    theme
        .put(Path::new("cursors/README"), b"not a cursor")
        .unwrap();
    theme
        .put(Path::new("cursors/pencil"), b"Xcur but broken")
        .unwrap();

    let mut into = MemoryStore::new();
    let imported = import::import(&theme, "fallback", &mut into).expect("theme imports");
    assert_eq!(imported.target, Target::Xcursor);
    assert_eq!(imported.name, "Razza Cursors");

    let skipped: Vec<&str> = imported
        .warnings
        .iter()
        .map(|warning| match warning {
            Warning::Skipped { file, .. } => file.as_str(),
            other => panic!("unexpected {other}"),
        })
        .collect();
    assert_eq!(skipped, ["README", "pencil"]);

    let project = Project::open_with(into).expect("imported project opens");
    roles::validate(&project).expect("imported project is valid");
    assert_eq!(project.metadata.author, original.metadata.author);

    // Every role the original filled is filled again, by one of the same
    // name where the original assigned it directly.
    let before = roles::plan(&original, Target::Xcursor);
    let after = roles::plan(&project, Target::Xcursor);
    for (old, new) in before.iter().zip(&after) {
        assert_eq!(old.role, new.role);
        assert_eq!(old.fill.is_some(), new.fill.is_some(), "{}", old.role);
    }
    let cursor = |role: &str| {
        after
            .iter()
            .find(|row| row.role == role)
            .and_then(|row| row.fill.clone())
            .map(|(cursor, _)| cursor)
    };
    for role in ["default", "pointer", "text", "help", "copy"] {
        assert_eq!(cursor(role).as_deref(), Some(role));
    }
}

#[test]
fn refuses_to_import_over_a_project() {
    let theme = example_theme();
    let mut into = MemoryStore::new();
    into.put(Path::new(PROJECT_FILE), b"kept").unwrap();

    let error = import::import(&theme, "x", &mut into).unwrap_err();
    assert!(matches!(error, import::Error::ProjectExists), "{error}");
    assert_eq!(into.get(Path::new(PROJECT_FILE)).unwrap(), b"kept");
}

#[test]
fn reports_folders_that_hold_no_pack() {
    let mut source = MemoryStore::new();
    source.put(Path::new("notes.txt"), b"hello").unwrap();
    let error = import::import(&source, "x", &mut MemoryStore::new()).unwrap_err();
    assert!(matches!(error, import::Error::Unrecognized), "{error}");
}

#[test]
fn names_a_theme_without_an_index_after_its_folder() {
    let mut theme = example_theme();
    let mut without_index = MemoryStore::new();
    for (path, data) in theme.files() {
        if path != Path::new("index.theme") {
            without_index.put(path, data).unwrap();
        }
    }
    theme = without_index;

    let mut into = MemoryStore::new();
    let imported = import::import(&theme, "My Theme", &mut into).unwrap();
    assert_eq!(imported.name, "My Theme");
    assert_eq!(Project::open_with(into).unwrap().metadata.author, "");
}

#[test]
fn prefers_the_standard_name_when_aliases_differ() {
    let mut theme = example_theme();
    let pointer = theme.get(Path::new("cursors/pointer")).unwrap();
    theme.put(Path::new("cursors/left_ptr"), &pointer).unwrap();

    let mut into = MemoryStore::new();
    let imported = import::import(&theme, "x", &mut into).unwrap();
    assert_eq!(
        imported.warnings,
        [Warning::Differs {
            file: "left_ptr".into(),
            kept: "default".into(),
        }]
    );
}

/// Symbolic links, which only Unix makes without special rights.
#[cfg(unix)]
mod symlinks {
    use std::path::PathBuf;

    use mkcursor::io::DirectoryStore;

    use super::*;

    /// An empty folder under `target/` for one test.
    fn scratch(name: &str) -> PathBuf {
        let path = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join("import")
            .join(name);
        if path.exists() {
            std::fs::remove_dir_all(&path).unwrap();
        }
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn follows_symbolic_links_between_aliases() {
        let root = scratch("links");
        let mut store = DirectoryStore::new(&root);
        let theme = example_theme();
        for name in ["index.theme", "cursors/default"] {
            store
                .put(Path::new(name), &theme.get(Path::new(name)).unwrap())
                .unwrap();
        }
        std::fs::create_dir(root.join("cursors/folder")).unwrap();
        std::os::unix::fs::symlink("default", root.join("cursors/left_ptr")).unwrap();
        std::os::unix::fs::symlink("missing", root.join("cursors/arrow")).unwrap();

        let mut listed = store.list(Path::new("cursors")).unwrap();
        listed.sort();
        assert_eq!(
            listed,
            [
                PathBuf::from("cursors/default"),
                PathBuf::from("cursors/left_ptr")
            ]
        );

        let into = scratch("links-project");
        let imported = import::import(&store, "x", &mut DirectoryStore::new(&into)).unwrap();
        assert_eq!(imported.warnings, []);
        let project = Project::open(into.as_path()).unwrap();
        assert_eq!(project.cursors.keys().collect::<Vec<_>>(), ["default"]);
    }
}

#[test]
fn decodes_png_images_in_cur_files() {
    use mkcursor::core::{Bitmap, windows::decode};

    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/png-and-bitmap.cur");
    let sizes = decode::cur(&std::fs::read(path).unwrap()).expect("cursor decodes");
    let frames: Vec<_> = sizes
        .into_iter()
        .map(|size| import::windows::frame("png-and-bitmap.cur", size).expect("image decodes"))
        .collect();

    const RED: [u8; 4] = [255, 0, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 255, 255];
    let png = Bitmap {
        width: 4,
        height: 4,
        rgba: [
            [RED, RED, BLUE, BLUE],
            [RED, RED, BLUE, BLUE],
            [RED, RED, BLUE, BLUE],
            [[0, 255, 0, 128], RED, BLUE, [0; 4]],
        ]
        .concat()
        .concat(),
    };
    let bitmap = Bitmap {
        width: 2,
        height: 2,
        rgba: [
            [255, 255, 255, 255],
            [0, 0, 0, 255],
            [128, 128, 128, 64],
            [0; 4],
        ]
        .concat(),
    };

    let decoded: Vec<_> = frames
        .iter()
        .map(|frame| (&frame.bitmap, frame.hotspot))
        .collect();
    assert_eq!(decoded, [(&png, (1, 2)), (&bitmap, (0, 1))]);
}

#[test]
fn reports_pngs_that_dont_decode() {
    use mkcursor::core::windows::{CursorFrame, Image};

    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    png.extend([0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0]);
    let broken = CursorFrame {
        image: Image::Png(png),
        hotspot: (0, 0),
        duration_ms: 0,
    };
    let error = import::windows::frame("broken.cur", broken).unwrap_err();
    assert_eq!(error.to_string(), "decoding an image in `broken.cur`");
}
