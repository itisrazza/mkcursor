//! Builds every project in a checkout of
//! [mkcursor-contrib](https://github.com/itisrazza/mkcursor-contrib), named
//! by `MKCURSOR_CONTRIB`. Its sets aren't ours to bundle, so the test is
//! ignored by default: run it with `just contrib`.

mod common;

use std::path::{Path, PathBuf};

use mkcursor::{
    export::Build,
    io::MemoryStore,
    project::{PROJECT_FILE, Project},
    target::Target,
};

/// Directories under `root` holding a project file, sorted.
fn projects(root: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(root)
        .unwrap_or_else(|error| panic!("reading {}: {error}", root.display()));
    let mut found: Vec<PathBuf> = entries
        .map(|entry| entry.expect("directory entry reads").path())
        .filter(|path| path.is_dir())
        .filter(|path| path.file_name().is_some_and(|name| name != ".git"))
        .flat_map(|path| match path.join(PROJECT_FILE).is_file() {
            true => vec![path],
            false => projects(&path),
        })
        .collect();
    found.sort();
    found
}

#[test]
#[ignore = "needs a mkcursor-contrib checkout in MKCURSOR_CONTRIB"]
fn every_contrib_project_builds_for_every_target_and_round_trips() {
    let root = std::env::var_os("MKCURSOR_CONTRIB")
        .map(PathBuf::from)
        .expect("MKCURSOR_CONTRIB names a mkcursor-contrib checkout");

    let projects = projects(&root);
    assert!(!projects.is_empty(), "{} has projects", root.display());

    for directory in projects {
        let project = Project::open(directory.as_path())
            .unwrap_or_else(|error| panic!("{}: {error:?}", directory.display()));
        let build = Build::new(&project)
            .unwrap_or_else(|error| panic!("{}: {error:?}", directory.display()));

        for &target in Target::ALL {
            let mut output = MemoryStore::new();
            build
                .export(target, &mut output)
                .unwrap_or_else(|error| panic!("{} for {target}: {error:?}", directory.display()));
            assert!(
                !output.files().is_empty(),
                "{} for {target} wrote files",
                directory.display()
            );
        }

        for target in [Target::Windows, Target::Xcursor] {
            common::assert_round_trips(&project, target, &directory.display().to_string());
        }
    }
}
