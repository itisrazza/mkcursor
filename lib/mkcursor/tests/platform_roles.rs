use std::path::{Path, PathBuf};

use mkcursor::{
    export::{Build, Target, Warning},
    io::{MemoryStore, ProjectStore},
    project::{PROJECT_FILE, Project},
};

const SQUARE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><rect width="8" height="8" fill="#000"/></svg>"##;

fn project(cursors: &str, images: &[&str]) -> Project {
    let manifest = format!("name = \"Test\"\nauthor = \"Me\"\n{cursors}");
    let mut store = MemoryStore::new();
    store
        .put(Path::new(PROJECT_FILE), manifest.as_bytes())
        .unwrap();
    for image in images {
        store
            .put(Path::new(&format!("{image}.svg")), SQUARE.as_bytes())
            .unwrap();
    }
    Project::open_with(store).expect("project opens")
}

fn export(project: &Project, target: Target) -> (MemoryStore, Vec<Warning>) {
    let build = Build::new(project).expect("project builds");
    let mut output = MemoryStore::new();
    let warnings = build.export(target, &mut output).expect("export succeeds");
    (output, warnings)
}

#[test]
fn platform_only_cursors_stay_on_their_platform() {
    let project = project(
        "[cursors.default]\n[cursors.pin]\nplatform.windows = \"pin\"\n",
        &["default", "pin"],
    );

    let (windows, warnings) = export(&project, Target::Windows);
    assert_eq!(warnings, []);
    let inf = String::from_utf8(windows.files()[&PathBuf::from("install.inf")].clone()).unwrap();
    assert!(inf.contains("pin.cur"));

    let (web, warnings) = export(&project, Target::Web);
    assert_eq!(warnings, [], "no warning for a cursor meant for Windows");
    assert!(!web.files().contains_key(&PathBuf::from("pin.png")));
    assert!(web.files().contains_key(&PathBuf::from("default.png")));
}

#[test]
fn explicit_claims_shadow_assigned_cursors_with_a_warning() {
    let project = project(
        "[cursors.pointer]\n[cursors.hand]\nplatform.windows = \"hand\"\n",
        &["pointer", "hand"],
    );

    let (_, warnings) = export(&project, Target::Windows);
    assert_eq!(
        warnings,
        [Warning::Shadowed {
            cursor: "pointer".into(),
            by: vec!["hand".into()],
        }]
    );

    let (_, warnings) = export(&project, Target::MacOS);
    assert_eq!(warnings, [], "on macOS `pointer` still fills its role");
}

#[test]
fn collisions_stop_the_build() {
    let project = project(
        "[cursors.a]\nplatform.macos = \"poof\"\n[cursors.b]\nplatform.macos = \"poof\"\n",
        &["a", "b"],
    );

    let error = Build::new(&project).err().expect("collision is an error");
    assert_eq!(
        error.to_string(),
        "cursors `a`, `b` all claim the macos role `poof`; keep it on one of them"
    );
}
