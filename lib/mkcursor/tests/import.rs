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

fn cursor_file(shade: u8) -> Vec<u8> {
    use mkcursor::core::{Bitmap, Frame, windows::encode};
    let frame = |size: u32| Frame {
        bitmap: Bitmap {
            width: size,
            height: size,
            rgba: [shade, 0, 0, 255].repeat((size * size) as usize),
        },
        hotspot: (1, 1),
        duration_ms: 0,
    };
    encode::cur(&[frame(32).into(), frame(48).into()])
}

#[test]
fn imports_a_windows_scheme_mkcursor_built() {
    let original = example_project();
    let build = Build::new(&original).unwrap();
    let mut scheme = MemoryStore::new();
    build.export(Target::Windows, &mut scheme).unwrap();

    let mut into = MemoryStore::new();
    let imported = import::import(&scheme, "fallback", &mut into).expect("scheme imports");
    assert_eq!(imported.target, Target::Windows);
    assert_eq!(imported.name, "Razza Cursors");
    assert_eq!(imported.warnings, []);

    let project = Project::open_with(into).expect("imported project opens");
    roles::validate(&project).expect("imported project is valid");
    // Only `.ani` files name an author, and the example has none.
    assert_eq!(project.metadata.author, "");

    let before = roles::plan(&original, Target::Windows);
    let after = roles::plan(&project, Target::Windows);
    for (old, new) in before.iter().zip(&after) {
        assert_eq!(old.fill.is_some(), new.fill.is_some(), "{}", old.role);
    }
}

#[test]
fn imports_an_older_hand_written_scheme() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
    let mut scheme = MemoryStore::new();
    scheme
        .put(
            Path::new("Old Scheme.inf"),
            &std::fs::read(data.join("older-scheme.inf")).unwrap(),
        )
        .unwrap();
    let cursors = [
        ("old arrow.CUR", 1),
        ("Old Help.cur", 2),
        ("Old Beam.cur", 3),
        ("Old Link.cur", 4),
        ("Old Move.cur", 5),
        ("Not In The Scheme.cur", 6),
    ];
    for (file, shade) in cursors {
        scheme.put(Path::new(file), &cursor_file(shade)).unwrap();
    }
    let busy = mkcursor::core::windows::encode::ani(&mkcursor::core::windows::Animation {
        title: "Working".into(),
        author: "Old Author".into(),
        steps: (0..2)
            .map(|step| {
                mkcursor::core::windows::decode::cur(&cursor_file(10 + step))
                    .unwrap()
                    .into_iter()
                    .map(|mut frame| {
                        frame.duration_ms = 100;
                        frame
                    })
                    .collect()
            })
            .collect(),
    });
    scheme.put(Path::new("Old Working.ani"), &busy).unwrap();

    let mut into = MemoryStore::new();
    let imported = import::import(&scheme, "fallback", &mut into).expect("scheme imports");
    assert_eq!(imported.name, "Old Scheme");
    assert_eq!(
        imported.warnings,
        [Warning::Skipped {
            file: "Old Missing.cur".into(),
            reason: "the scheme names it, but it isn't in the folder".into(),
        }]
    );

    let project = Project::open_with(into).expect("imported project opens");
    roles::validate(&project).expect("imported project is valid");
    assert_eq!(project.metadata.author, "Old Author");

    let plan = roles::plan(&project, Target::Windows);
    let filled: Vec<(&str, &str)> = plan
        .iter()
        .filter_map(|row| {
            row.fill
                .as_ref()
                .map(|(cursor, _)| (row.role, cursor.as_str()))
        })
        .collect();
    assert_eq!(
        filled,
        [
            ("arrow", "default"),
            ("help", "help"),
            ("app-starting", "progress"),
            ("wait", "progress"),
            ("ibeam", "text"),
            ("size-all", "move"),
            ("hand", "pointer"),
        ]
    );
}

#[test]
fn needs_one_scheme_to_import_windows_cursors() {
    let mut no_inf = MemoryStore::new();
    no_inf.put(Path::new("arrow.cur"), &cursor_file(1)).unwrap();
    let error = import::import(&no_inf, "x", &mut MemoryStore::new()).unwrap_err();
    assert!(matches!(error, import::Error::NoScheme), "{error}");
    assert!(
        error
            .to_string()
            .contains("doesn't guess roles from file names")
    );

    let mut several = MemoryStore::new();
    several.put(Path::new("a.inf"), b"").unwrap();
    several.put(Path::new("b.inf"), b"").unwrap();
    let error = import::import(&several, "x", &mut MemoryStore::new()).unwrap_err();
    assert_eq!(
        error.to_string(),
        "found several `.inf` files (a.inf, b.inf); import a folder with only one, or name it `install.inf`"
    );

    let mut no_scheme = MemoryStore::new();
    no_scheme
        .put(Path::new("setup.inf"), b"[Version]\r\n")
        .unwrap();
    let error = import::import(&no_scheme, "x", &mut MemoryStore::new()).unwrap_err();
    assert!(matches!(error, import::Error::Decode { .. }), "{error}");
}
