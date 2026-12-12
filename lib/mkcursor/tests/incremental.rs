//! Apps keep a project open and change it a cursor at a time, reusing
//! decoded images. That must build exactly what opening it afresh does.

use std::path::Path;

use indexmap::IndexMap;
use mkcursor::{
    core::project::Hotspot,
    export::Build,
    io::MemoryStore,
    project::Project,
    render::{Artwork, Images},
    target::Target,
};

/// Each exported file's path and bytes, by target.
type Exported = Vec<(Target, Vec<(String, Vec<u8>)>)>;

fn export_all(build: &Build) -> Exported {
    Target::ALL
        .iter()
        .map(|&target| {
            let mut output = MemoryStore::new();
            build.export(target, &mut output).expect("exports");
            let mut files: Vec<_> = output
                .files()
                .iter()
                .map(|(path, data)| (path.to_string_lossy().into_owned(), data.clone()))
                .collect();
            files.sort();
            (target, files)
        })
        .collect()
}

#[test]
fn changing_one_cursor_builds_what_opening_afresh_does() {
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example");
    let mut project = Project::open(example.as_path()).expect("example opens");

    // Load everything once, as an app does on opening.
    let mut images = Images::new();
    let mut artwork: IndexMap<String, Artwork> = Build::with_images(&project, &mut images)
        .expect("builds")
        .artwork;
    let decoded = images.len();

    // Move a hotspot far enough to change the crop, and the shared extent.
    project
        .edit_cursor("wait", |cursor| {
            cursor.hotspot = Some(Hotspot { x: 0.0, y: 0.0 })
        })
        .expect("still valid");
    let wait = Artwork::load_with(
        project.store.as_ref(),
        &project.cursors["wait"],
        &mut images,
    )
    .expect("loads");
    artwork.insert("wait".into(), wait);
    assert_eq!(images.len(), decoded, "no image was decoded again");

    let kept = Build::from_artwork(&project, artwork).expect("builds");
    let fresh = Build::new(&project).expect("builds");
    assert_eq!(export_all(&kept), export_all(&fresh));
}
