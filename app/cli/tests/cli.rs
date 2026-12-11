//! Runs the real `mkcursor` binary, as users do.

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

const SQUARE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><rect width="8" height="8" fill="#000"/></svg>"##;

/// An empty folder under `target/` for one test.
fn scratch(name: &str) -> PathBuf {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("cli")
        .join(name);
    if path.exists() {
        fs::remove_dir_all(&path).expect("old scratch folder is removed");
    }
    fs::create_dir_all(&path).expect("scratch folder is created");
    path
}

fn example() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example")
}

/// Runs `mkcursor` with `args`, without backtraces cluttering errors.
fn mkcursor(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mkcursor"))
        .args(args)
        .env_remove("RUST_BACKTRACE")
        .env_remove("RUST_LIB_BACKTRACE")
        .output()
        .expect("mkcursor runs")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn path(path: &Path) -> &str {
    path.to_str().expect("test paths are UTF-8")
}

/// A one-cursor project that builds quickly.
fn small_project(name: &str) -> PathBuf {
    let directory = scratch(name);
    fs::write(
        directory.join("mkcursor.toml"),
        "version = 0\nname = \"Small\"\nauthor = \"Me\"\n\n[cursors.default]\nhotspot = [1, 1]\n",
    )
    .unwrap();
    fs::write(directory.join("default.svg"), SQUARE).unwrap();
    directory
}

#[test]
fn init_writes_a_project_that_opens() {
    let directory = scratch("init");
    let output = mkcursor(&[
        "--project",
        path(&directory),
        "init",
        "--author",
        "Me",
        "--name",
        "My Cursors",
        "--license",
        "MIT",
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).starts_with("Created "));

    let manifest = fs::read_to_string(directory.join("mkcursor.toml")).unwrap();
    assert_eq!(
        manifest,
        "version = 0\nname = \"My Cursors\"\nauthor = \"Me\"\nlicense = \"MIT\"\n\n\
         [cursors.default]\nhotspot = [0.0, 0.0]\n"
    );

    // The new project only needs its image.
    fs::write(directory.join("default.svg"), SQUARE).unwrap();
    let output = mkcursor(&["--project", path(&directory), "map"]);
    assert!(output.status.success(), "{}", stderr(&output));
}

#[test]
fn init_names_the_project_after_its_folder() {
    let directory = scratch("Folder Name");
    let output = mkcursor(&["--project", path(&directory), "init", "--author", "Me"]);
    assert!(output.status.success(), "{}", stderr(&output));

    let manifest = fs::read_to_string(directory.join("mkcursor.toml")).unwrap();
    assert!(manifest.contains("name = \"Folder Name\""), "{manifest}");
}

#[test]
fn init_refuses_to_overwrite_a_project() {
    let directory = scratch("init-existing");
    fs::write(directory.join("mkcursor.toml"), "kept").unwrap();

    let output = mkcursor(&["--project", path(&directory), "init", "--author", "Me"]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("mkcursor.toml already exists"),
        "{}",
        stderr(&output)
    );
    assert_eq!(
        fs::read_to_string(directory.join("mkcursor.toml")).unwrap(),
        "kept"
    );
}

#[test]
fn map_lists_filled_roles_or_all_of_them() {
    // (arguments, lines expected, lines not expected)
    let cases: [(&[&str], &[&str], &[&str]); 4] = [
        (
            &["map", "--target", "windows"],
            &["Windows", "  arrow         default   assign"],
            &["  pin", "MaCursor"],
        ),
        (
            &["map", "--target", "windows", "--all"],
            &["  arrow         default   assign", "  pin           -"],
            &["MaCursor"],
        ),
        (
            &["map", "--target", "xdg", "--target", "mac"],
            &["Xcursor", "MaCursor", "  default "],
            &["Windows", "Web"],
        ),
        (
            &["map"],
            &["Windows", "MaCursor", "Xcursor", "Web"],
            &["  pin"],
        ),
    ];

    let example = example();
    for (args, expected, unexpected) in cases {
        let args: Vec<&str> = ["--project", path(&example)]
            .into_iter()
            .chain(args.iter().copied())
            .collect();
        let output = mkcursor(&args);
        assert!(output.status.success(), "{args:?}: {}", stderr(&output));

        let text = stdout(&output);
        let lines: Vec<&str> = text.lines().collect();
        for line in expected {
            assert!(
                lines.iter().any(|candidate| candidate.starts_with(line)),
                "{args:?} prints {line:?}:\n{text}"
            );
        }
        for line in unexpected {
            assert!(
                !lines.iter().any(|candidate| candidate.starts_with(line)),
                "{args:?} doesn't print {line:?}:\n{text}"
            );
        }
    }
}

#[test]
fn build_writes_a_folder_per_target_key() {
    let project = small_project("build");
    let output_directory = scratch("build-output");

    let output = mkcursor(&[
        "--project",
        path(&project),
        "build",
        "--output",
        path(&output_directory),
        "--target",
        "win",
        "--target",
        "css",
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("Building for Windows -> "));

    let mut folders: Vec<String> = fs::read_dir(&output_directory)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    folders.sort();
    assert_eq!(folders, ["web", "windows"]);

    for file in [
        "windows/install.inf",
        "windows/default.cur",
        "web/cursors.css",
    ] {
        assert!(output_directory.join(file).is_file(), "{file}");
    }
    assert!(!project.join("output").exists(), "--output is respected");
}

#[test]
fn build_defaults_to_every_target_in_the_project() {
    let project = small_project("build-default");
    let output = mkcursor(&["--project", path(&project), "build"]);
    assert!(output.status.success(), "{}", stderr(&output));

    let mut folders: Vec<String> = fs::read_dir(project.join("output"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    folders.sort();
    assert_eq!(folders, ["macursor", "web", "windows", "xcursor"]);
}

/// The folders a build wrote into `output`.
fn built_targets(output: &Path) -> Vec<String> {
    let mut folders: Vec<String> = fs::read_dir(output)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    folders.sort();
    folders
}

#[test]
fn build_follows_the_build_table_unless_overridden() {
    let project = small_project("build-table");
    let manifest = project.join("mkcursor.toml");
    let text = fs::read_to_string(&manifest).unwrap();
    fs::write(
        &manifest,
        format!("{text}\n[build]\ntargets = [\"xcursor\", \"web\"]\noutput = \"dist\"\n"),
    )
    .unwrap();

    let output = mkcursor(&["--project", path(&project), "build"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(built_targets(&project.join("dist")), ["web", "xcursor"]);
    assert!(
        !project.join("output").exists(),
        "build.output is respected"
    );

    let elsewhere = scratch("build-table-override");
    let output = mkcursor(&[
        "--project",
        path(&project),
        "build",
        "--target",
        "windows",
        "--output",
        path(&elsewhere),
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(built_targets(&elsewhere), ["windows"]);
}

#[test]
fn import_turns_a_built_theme_back_into_a_project() {
    let project = small_project("import-source");
    let built = scratch("import-built");
    let output = mkcursor(&[
        "--project",
        path(&project),
        "build",
        "--target",
        "xcursor",
        "--output",
        path(&built),
    ]);
    assert!(output.status.success(), "{}", stderr(&output));

    let theme = built.join("xcursor/Small");
    let into = scratch("import-into");
    let output = mkcursor(&["import", path(&theme), "--into", path(&into)]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        stdout(&output).starts_with("Imported the Xcursor pack \"Small\" into "),
        "{}",
        stdout(&output)
    );
    assert_eq!(stderr(&output), "");

    let manifest = fs::read_to_string(into.join("mkcursor.toml")).unwrap();
    assert!(manifest.contains("[cursors.default]"), "{manifest}");
    assert!(into.join("default.png").is_file());

    // A second import into the same folder is refused.
    let output = mkcursor(&["import", path(&theme), "--into", path(&into)]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("already holds a project"),
        "{}",
        stderr(&output)
    );

    // Something that isn't a pack.
    let output = mkcursor(&[
        "import",
        path(&project),
        "--into",
        path(&scratch("import-none")),
    ]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("found no pack to import"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn import_reads_a_windows_scheme() {
    let project = small_project("import-windows-source");
    let built = scratch("import-windows-built");
    let output = mkcursor(&[
        "--project",
        path(&project),
        "build",
        "--target",
        "windows",
        "--output",
        path(&built),
    ]);
    assert!(output.status.success(), "{}", stderr(&output));

    let into = scratch("import-windows-into");
    let output = mkcursor(&[
        "import",
        path(&built.join("windows")),
        "--into",
        path(&into),
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        stdout(&output).starts_with("Imported the Windows pack \"Small\" into "),
        "{}",
        stdout(&output)
    );
    assert!(into.join("default.png").is_file());
    assert!(
        into.join("default@1.5x.png").is_file(),
        "48 px is 1.5x of 32"
    );
}

#[test]
fn import_reads_a_macursor_theme_file() {
    let project = small_project("import-macursor-source");
    let built = scratch("import-macursor-built");
    let output = mkcursor(&[
        "--project",
        path(&project),
        "build",
        "--target",
        "macursor",
        "--output",
        path(&built),
    ]);
    assert!(output.status.success(), "{}", stderr(&output));

    let into = scratch("import-macursor-into");
    let theme = built.join("macursor/Small.cursor");
    let output = mkcursor(&["import", path(&theme), "--into", path(&into)]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        stdout(&output).starts_with("Imported the MaCursor pack \"Small\" into "),
        "{}",
        stdout(&output)
    );
    assert!(into.join("default.png").is_file());
    assert!(into.join("default@10x.png").is_file());
}

#[test]
fn reports_bad_input() {
    let missing_version = scratch("missing-version");
    fs::write(
        missing_version.join("mkcursor.toml"),
        "name = \"a\"\nauthor = \"b\"\n",
    )
    .unwrap();
    let new_version = scratch("new-version");
    fs::write(
        new_version.join("mkcursor.toml"),
        "version = 7\nname = \"a\"\nauthor = \"b\"\n",
    )
    .unwrap();
    let no_project = scratch("no-project");

    struct Case<'a> {
        description: &'a str,
        project: &'a Path,
        args: &'a [&'a str],
        code: i32,
        expected: &'a [&'a str],
    }
    fn case<'a>(
        description: &'a str,
        project: &'a Path,
        args: &'a [&'a str],
        code: i32,
        expected: &'a [&'a str],
    ) -> Case<'a> {
        Case {
            description,
            project,
            args,
            code,
            expected,
        }
    }

    // (description, project, arguments, exit code, expected in stderr)
    let cases = [
        case(
            "bad target",
            &missing_version,
            &["build", "--target", "amiga"],
            2,
            &[
                "invalid value 'amiga' for '--target <TARGET>'",
                "[possible values: windows, macursor, xcursor, web]",
            ],
        ),
        case(
            "missing version",
            &missing_version,
            &["map"],
            1,
            &["invalid project file", "missing field `version`"],
        ),
        case(
            "unsupported version",
            &new_version,
            &["build"],
            1,
            &[
                "invalid project file",
                "project file version 7 isn't supported; this version of mkcursor reads version 0",
            ],
        ),
        case(
            "no project",
            &no_project,
            &["map"],
            1,
            &["project file (mkcursor.toml) not found"],
        ),
        case("no command", &no_project, &[], 2, &["Usage: mkcursor"]),
    ];

    for Case {
        description,
        project,
        args,
        code,
        expected,
    } in cases
    {
        let args: Vec<&str> = ["--project", path(project)]
            .into_iter()
            .chain(args.iter().copied())
            .collect();
        let output = mkcursor(&args);
        let text = stderr(&output);
        assert_eq!(output.status.code(), Some(code), "{description}: {text}");
        for message in expected {
            assert!(
                text.contains(message),
                "{description}: {message:?} in\n{text}"
            );
        }
        assert!(
            !text.contains("Stack backtrace"),
            "{description}: no backtrace"
        );
    }
    assert!(!no_project.join("output").exists());
}
