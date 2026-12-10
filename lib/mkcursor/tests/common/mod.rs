//! Building a project, importing what it built, and building that again.

use std::path::{Path, PathBuf};

use mkcursor::{
    core::{Frame, windows::decode as windows, xcursor::decode as xcursor},
    export::Build,
    import,
    io::{MemoryStore, ProjectStore},
    project::Project,
    target::Target,
};

/// Each cursor file a build wrote, decoded, keyed by role or file name.
type Decoded = Vec<(String, Vec<Vec<Frame>>)>;

/// Builds `project` for `target`, imports the output and builds the import,
/// then checks both builds decode to the same frames and hotspots.
pub fn assert_round_trips(project: &Project, target: Target, label: &str) {
    let first = export(project, target);
    let mut imported = MemoryStore::new();
    let result = import::import(&pack_folder(&first, target), "fallback", &mut imported)
        .unwrap_or_else(|error| panic!("{label}: importing for {target}: {error:?}"));
    assert_eq!(result.target, target, "{label}");
    assert_eq!(result.name, project.metadata.name, "{label}");

    let reopened = Project::open_with(imported)
        .unwrap_or_else(|error| panic!("{label}: opening the import: {error:?}"));
    let second = export(&reopened, target);

    let (before, after) = (decode(&first, target), decode(&second, target));
    let names = |decoded: &Decoded| {
        decoded
            .iter()
            .map(|(name, _)| name.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(names(&before), names(&after), "{label}: {target} cursors");
    for ((name, old), (_, new)) in before.iter().zip(&after) {
        assert_eq!(old.len(), new.len(), "{label}: {target} `{name}` steps");
        for (step, (old, new)) in old.iter().zip(new).enumerate() {
            let sizes = |frames: &[Frame]| {
                frames
                    .iter()
                    .map(|frame| frame.bitmap.width)
                    .collect::<Vec<_>>()
            };
            assert_eq!(
                sizes(old),
                sizes(new),
                "{label}: {target} `{name}` step {step} sizes"
            );
            for (old, new) in old.iter().zip(new) {
                let at = format!(
                    "{label}: {target} `{name}` step {step} at {} px",
                    old.bitmap.width
                );
                assert_eq!(old.hotspot, new.hotspot, "{at}: hotspot");
                assert_eq!(old.duration_ms, new.duration_ms, "{at}: duration");
                assert!(old.bitmap == new.bitmap, "{at}: pixels differ");
            }
        }
    }
}

fn export(project: &Project, target: Target) -> MemoryStore {
    let build = Build::new(project).unwrap_or_else(|error| panic!("{target}: {error:?}"));
    let mut output = MemoryStore::new();
    build
        .export(target, &mut output)
        .unwrap_or_else(|error| panic!("{target}: {error:?}"));
    output
}

/// The folder holding the pack: an Xcursor build's one theme folder, or a
/// Windows build's root.
fn pack_folder(output: &MemoryStore, target: Target) -> MemoryStore {
    let root = match target {
        Target::Xcursor => output
            .files()
            .keys()
            .find_map(|path| path.components().next())
            .map(|component| PathBuf::from(component.as_os_str()))
            .expect("the build wrote a theme"),
        _ => PathBuf::new(),
    };
    let mut folder = MemoryStore::new();
    for (path, data) in output.files() {
        if let Ok(relative) = path.strip_prefix(&root) {
            folder.put(relative, data).unwrap();
        }
    }
    folder
}

/// Xcursor files by name; Windows cursor files, and MaCursor cursors, by the
/// role they fill.
fn decode(output: &MemoryStore, target: Target) -> Decoded {
    let file = |path: &Path| output.get(path).unwrap();
    let mut decoded: Decoded = match target {
        Target::Xcursor => output
            .files()
            .keys()
            .filter(|path| path.parent().and_then(Path::file_name) == Some("cursors".as_ref()))
            .map(|path| {
                let name = path.file_name().unwrap().to_string_lossy().into_owned();
                (name, xcursor::cursor(&file(path)).expect("Xcursor decodes"))
            })
            .collect(),
        Target::Windows => {
            let inf = String::from_utf8_lossy(&file(Path::new("install.inf"))).into_owned();
            let (_, roles) = windows::install_inf(&inf).expect("scheme reads");
            roles
                .into_iter()
                .map(|(role, name)| (role_name(role), windows_steps(&file(Path::new(&name)))))
                .collect()
        }
        Target::MaCursor => {
            let (pack, warnings) = import::macursor::read(output, "x").expect("theme reads");
            assert_eq!(warnings, []);
            pack.cursors
                .into_iter()
                .map(|(role, steps)| (role_name(role), steps))
                .collect()
        }
        other => unimplemented!("{other} isn't imported"),
    };
    decoded.sort_by(|a, b| a.0.cmp(&b.0));
    decoded
}

fn role_name(role: impl mkcursor::core::Slot) -> String {
    role.name().to_string()
}

fn windows_steps(data: &[u8]) -> Vec<Vec<Frame>> {
    let steps = match data.starts_with(b"RIFF") {
        true => windows::ani(data).expect(".ani decodes").steps,
        false => vec![windows::cur(data).expect(".cur decodes")],
    };
    steps
        .into_iter()
        .map(|sizes| {
            sizes
                .into_iter()
                .map(|size| import::windows::frame("cursor", size).unwrap())
                .collect()
        })
        .collect()
}
