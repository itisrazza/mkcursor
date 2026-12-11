use std::path::{Path, PathBuf};

use mkcursor::{
    export::{Build, Warning},
    io::{MemoryStore, ProjectStore},
    project::{PROJECT_FILE, Project},
    target::Target,
};

const SQUARE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><rect width="8" height="8" fill="#000"/></svg>"##;

fn project(cursors: &str, images: &[&str]) -> Project {
    let manifest = format!("version = 0\nname = \"Test\"\nauthor = \"Me\"\n{cursors}");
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
fn target_only_cursors_stay_on_their_target() {
    let project = project(
        "[cursors.default]\n[cursors.pin]\ntarget.windows = \"pin\"\n",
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
        "[cursors.pointer]\n[cursors.hand]\ntarget.windows = \"hand\"\n",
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

    let (_, warnings) = export(&project, Target::MaCursor);
    assert_eq!(warnings, [], "on MaCursor `pointer` still fills its role");
}

#[test]
fn collisions_stop_the_build() {
    let project = project(
        "[cursors.a]\ntarget.macursor = \"poof\"\n[cursors.b]\ntarget.macursor = \"poof\"\n",
        &["a", "b"],
    );

    let error = Build::new(&project).err().expect("collision is an error");
    assert_eq!(
        error.to_string(),
        "cursors `a`, `b` all claim the macursor role `poof`; keep it on one of them"
    );
}

#[test]
fn skipped_cursors_are_named_as_written() {
    let project = project(
        "[cursors.crosshair]\n[cursors.cell]\n[cursors.context-menu]\n[cursors.n-resize]\n",
        &["crosshair", "cell", "context-menu", "n-resize"],
    );

    let (_, warnings) = export(&project, Target::Windows);
    let messages: Vec<String> = warnings.iter().map(ToString::to_string).collect();
    // (cursor, message) in project order
    let expected = [
        "`cell` is skipped: doesn't have a matching role; try `crosshair`",
        "`context-menu` is skipped: doesn't have a matching role",
    ];
    assert_eq!(messages, expected);
}
