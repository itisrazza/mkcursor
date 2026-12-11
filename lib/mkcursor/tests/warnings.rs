//! `Build::warnings` predicts what `Build::export` warns about, so frontends
//! can show problems without building.

use std::path::Path;

use mkcursor::{
    export::Build,
    io::{MemoryStore, ProjectStore},
    project::{PROJECT_FILE, Project},
    target::Target,
};

const SQUARE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><rect width="8" height="8" fill="#000"/></svg>"##;

fn example() -> Project {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example");
    Project::open(directory.as_path()).expect("example project opens")
}

/// Cursors that are animated, unassigned, target-only, shadowed and
/// unsupported, so each kind of warning comes up somewhere.
fn awkward() -> Project {
    let manifest = r#"
        version = 0
        name = "Awkward"
        author = "Me"

        [cursors.default]

        [cursors.busy]
        assign = "progress"
        frames = ["a.svg", "b.svg"]

        [cursors.loose]
        file = "a.svg"

        [cursors.pin]
        file = "a.svg"
        target.windows = "pin"

        [cursors.mac-arrow]
        file = "a.svg"
        target.macursor = "arrow"

        [cursors.zoom-in]
        file = "a.svg"
    "#;
    let mut store = MemoryStore::new();
    for (path, data) in [
        (PROJECT_FILE, manifest),
        ("default.svg", SQUARE),
        ("a.svg", SQUARE),
        ("b.svg", SQUARE),
    ] {
        store.put(Path::new(path), data.as_bytes()).unwrap();
    }
    Project::open_with(store).expect("project opens")
}

#[test]
fn warnings_match_what_export_reports() {
    for (label, project) in [("example", example()), ("awkward", awkward())] {
        let build = Build::new(&project).expect("artwork loads");
        for &target in Target::ALL {
            let exported = build
                .export(target, &mut MemoryStore::new())
                .expect("export succeeds");
            assert_eq!(build.warnings(target), exported, "{label}, {target}");
        }
    }
}

#[test]
fn awkward_project_warns_on_every_target() {
    let project = awkward();
    let build = Build::new(&project).expect("artwork loads");
    for &target in Target::ALL {
        assert!(
            !build.warnings(target).is_empty(),
            "{target} has something to warn about"
        );
    }
}
