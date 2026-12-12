use std::path::{Path, PathBuf};

use mkcursor::{
    export::{Build, Warning, renditions},
    io::MemoryStore,
    project::Project,
    target::Target,
};

fn example_project() -> Project {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example");
    Project::open(directory.as_path()).expect("example project opens")
}

fn export(target: Target) -> (MemoryStore, Vec<Warning>) {
    let project = example_project();
    let build = Build::new(&project).expect("example artwork loads");
    let mut output = MemoryStore::new();
    let warnings = build.export(target, &mut output).expect("export succeeds");
    (output, warnings)
}

fn file<'a>(output: &'a MemoryStore, path: &str) -> &'a [u8] {
    output
        .files()
        .get(&PathBuf::from(path))
        .unwrap_or_else(|| panic!("{path} was written; got {:?}", output.files().keys()))
}

#[test]
fn every_target_exports_the_example() {
    for &target in Target::ALL {
        let (output, warnings) = export(target);
        assert!(!output.files().is_empty(), "{target} wrote files");

        let unsupported: Vec<&str> = warnings
            .iter()
            .map(|warning| match warning {
                Warning::Unsupported { cursor, .. } => cursor.as_str(),
                other => panic!("{target}: unexpected {other:?}"),
            })
            .collect();
        let expected: &[&str] = match target {
            Target::Windows => &["vertical-text", "context-menu", "alias", "copy"],
            _ => &[],
        };
        assert_eq!(unsupported, expected, "{target}");
    }
}

#[test]
fn windows_scheme_references_every_cursor_file() {
    let (output, _) = export(Target::Windows);
    let inf = String::from_utf8(file(&output, "install.inf").to_vec()).unwrap();

    for cursor in ["default.cur", "pointer.cur", "wait.cur", "progress.cur"] {
        assert_eq!(
            &file(&output, cursor)[0..4],
            &[0, 0, 2, 0],
            "{cursor} is a cursor file"
        );
        assert!(inf.contains(cursor), "install.inf lists {cursor}");
    }
    assert!(inf.contains("SCHEME_NAME = \"Razza Cursors\""));
}

#[test]
fn xcursor_theme_has_standard_and_legacy_names() {
    let (output, _) = export(Target::Xcursor);
    let index = String::from_utf8(file(&output, "Razza Cursors/index.theme").to_vec()).unwrap();
    assert!(index.starts_with("[Icon Theme]\nName=Razza Cursors\n"));

    let names = [
        "default",
        "left_ptr",
        "pointer",
        "hand2",
        "wait",
        "watch",
        "progress",
        "left_ptr_watch",
    ];
    for name in names {
        let cursor = file(&output, &format!("Razza Cursors/cursors/{name}"));
        assert_eq!(&cursor[0..4], b"Xcur", "{name}");
    }
}

#[test]
fn macursor_theme_maps_cursors_to_system_identifiers() {
    let (output, _) = export(Target::MaCursor);
    let plist = String::from_utf8(file(&output, "Razza Cursors.cursor").to_vec()).unwrap();

    let identifiers = [
        "com.apple.coregraphics.Arrow",
        "com.apple.cursor.13",
        "com.apple.coregraphics.Wait",
        "com.apple.cursor.4",
    ];
    for identifier in identifiers {
        assert!(
            plist.contains(&format!("<key>{identifier}</key>")),
            "{identifier}"
        );
    }
    assert!(plist.contains("<string>Rareș Nistor</string>"));

    let cursors = plist.matches("<key>FrameCount</key>").count();
    assert_eq!(
        plist.matches("<data>").count(),
        cursors * 4,
        "1x, 2x, 5x and 10x per cursor"
    );
}

#[test]
fn web_stylesheet_has_a_class_per_cursor() {
    let (output, _) = export(Target::Web);
    let css = String::from_utf8(file(&output, "cursors.css").to_vec()).unwrap();

    for cursor in ["default", "pointer", "wait", "progress"] {
        assert!(css.contains(&format!(".cursor-{cursor} {{")), "{cursor}");
        assert_eq!(&file(&output, &format!("{cursor}.png"))[1..4], b"PNG");
        assert_eq!(&file(&output, &format!("{cursor}@2x.png"))[1..4], b"PNG");
    }
    assert!(css.contains("url(\"progress.png\") 0 9, progress;"));
}

#[test]
fn renditions_list_each_size_and_the_scaling_it_serves() {
    let project = example_project();
    let build = Build::new(&project).expect("example artwork loads");
    // The example's set extent is 32 units.
    let artwork = &build.artwork["default"];
    let cases: [(Target, &[(u32, f64)]); 4] = [
        (
            Target::Windows,
            &[(32, 1.0), (48, 1.5), (64, 2.0), (96, 3.0), (128, 4.0)],
        ),
        (
            Target::MaCursor,
            &[(32, 1.0), (64, 2.0), (160, 5.0), (320, 10.0)],
        ),
        (
            Target::Xcursor,
            &[
                (24, 1.0),
                (32, 4.0 / 3.0),
                (48, 2.0),
                (64, 8.0 / 3.0),
                (96, 4.0),
            ],
        ),
        (Target::Web, &[(32, 1.0), (64, 2.0)]),
    ];
    for (target, expected) in cases {
        let got: Vec<(u32, f64)> = renditions(target, artwork)
            .iter()
            .map(|rendition| (rendition.size, rendition.scaling))
            .collect();
        assert_eq!(got, expected, "{target:?}");
        for rendition in renditions(target, artwork) {
            let frame = &rendition.render(artwork)[0];
            assert_eq!(frame.bitmap.width, rendition.size, "{target:?}");
        }
    }
}
