//! Building `example/`, importing what it built and building that again
//! gives the same cursors. `contrib.rs` does the same for mkcursor-contrib.

mod common;

use std::path::Path;

use mkcursor::{project::Project, target::Target};

#[test]
fn example_survives_import_and_rebuild() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example");
    let project = Project::open(directory.as_path()).expect("example project opens");
    for target in [Target::Windows, Target::Xcursor, Target::MaCursor] {
        common::assert_round_trips(&project, target, "example");
    }
}
