use std::{
    path::{Path, PathBuf},
    str::FromStr,
};

use indexmap::IndexMap;
use mkcursor_core::{
    Assignment,
    project::{BuildDef, CursorDef, ProjectFile, ScaleDef},
};

use crate::{
    cursor::{AnimatedFrameRef, Cursor, Display, FrameRef, Hotspot, ScaledDisplay},
    io::{DirectoryStore, ProjectStore},
    target::{Target, UnknownTarget},
};

pub const PROJECT_FILE: &str = "mkcursor.toml";
/// Where packs are written, relative to the project, unless the project or
/// the frontend says otherwise.
pub const DEFAULT_OUTPUT: &str = "output";
pub const DEFAULT_FRAME_DURATION_MS: u32 = 100;
const DEFAULT_EXTENSIONS: &[&str] = &["svg", "png"];

#[derive(Debug)]
pub struct Project {
    pub store: Box<dyn ProjectStore>,
    pub metadata: Metadata,
    pub build: BuildSettings,
    pub cursors: IndexMap<String, Cursor>,
}

impl Project {
    pub fn open<'a>(directory: impl Into<&'a Path>) -> Result<Self, Error> {
        Self::open_with(DirectoryStore::new(directory.into()))
    }

    pub fn open_with(store: impl ProjectStore + 'static) -> Result<Self, Error> {
        let store: Box<dyn ProjectStore> = Box::new(store);

        let project_file = store
            .get(Path::new(PROJECT_FILE))
            .map_err(|error| match error.kind() {
                std::io::ErrorKind::NotFound => Error::ProjectFileNotFound,
                _ => Error::Io(error),
            })
            .and_then(|file| ProjectFile::try_from(file.as_slice()).map_err(Into::into))?;

        let metadata = Metadata::from(&project_file);
        let build = BuildSettings::try_from(project_file.build.unwrap_or_default())?;

        let cursors = project_file
            .cursors
            .into_iter()
            .map(|(name, definition)| {
                let cursor = cursor_from_definition(store.as_ref(), &name, definition)?;
                Ok((name, cursor))
            })
            .collect::<Result<_, Error>>()?;

        Ok(Project {
            store,
            metadata,
            build,
            cursors,
        })
    }
}

fn cursor_from_definition(
    store: &dyn ProjectStore,
    name: &str,
    definition: CursorDef,
) -> Result<Cursor, Error> {
    let CursorDef {
        assign,
        hotspot,
        file,
        frames,
        frame_duration,
        target,
        scales,
    } = definition;

    let invalid = |reason: &'static str| Error::InvalidCursor {
        cursor: name.to_string(),
        reason,
    };

    let display = match (file, frames) {
        (Some(_), Some(_)) => Err(invalid("set either `file` or `frames`, not both"))?,
        (_, Some(frames)) if frames.is_empty() => Err(invalid("`frames` is empty"))?,
        (_, Some(frames)) => Display::Animated(
            frames
                .into_iter()
                .map(|path| AnimatedFrameRef {
                    duration_ms: frame_duration.unwrap_or(DEFAULT_FRAME_DURATION_MS) as usize,
                    frame: FrameRef { path },
                })
                .collect(),
        ),
        (Some(path), None) => Display::Static(FrameRef { path }),
        (None, None) => Display::Static(FrameRef {
            path: default_image(store, name)?,
        }),
    };

    if frame_duration.is_some() && matches!(display, Display::Static(_)) {
        Err(invalid("`frame-duration` needs `frames`"))?;
    }

    let hotspot = hotspot.map(Into::into).unwrap_or_default();
    let scales = scaled_displays(store, name, &display, hotspot, scales)?;

    Ok(Cursor {
        display,
        hotspot,
        scales,
        assignment: assign.or_else(|| Assignment::from_str(name).ok()),
        claims: target
            .into_iter()
            .map(|(target, roles)| (target, roles.names().to_vec()))
            .collect(),
    })
}

fn default_image(store: &dyn ProjectStore, name: &str) -> Result<PathBuf, Error> {
    let candidates: Vec<PathBuf> = DEFAULT_EXTENSIONS
        .iter()
        .map(|extension| PathBuf::from(format!("{name}.{extension}")))
        .collect();

    candidates
        .iter()
        .find(|path| store.get(path).is_ok())
        .cloned()
        .ok_or_else(|| Error::ImageNotFound {
            cursor: name.to_string(),
            tried: candidates,
        })
}

/// Images for other scales: those named by convention, with the `scales`
/// table's entries taking their place.
fn scaled_displays(
    store: &dyn ProjectStore,
    name: &str,
    display: &Display,
    hotspot: Hotspot,
    table: IndexMap<String, ScaleDef>,
) -> Result<Vec<ScaledDisplay>, Error> {
    let found = conventional_scales(store, name, display)?;
    let listed = table
        .into_iter()
        .map(|(key, definition)| listed_scale(name, display, hotspot, &found, key, definition))
        .collect::<Result<Vec<_>, _>>()?;

    let unlisted: Vec<ScaledDisplay> = found
        .into_iter()
        .filter(|(scale, _)| !listed.iter().any(|entry| same_scale(entry.scale, *scale)))
        .map(|(scale, display)| ScaledDisplay {
            scale,
            display,
            hotspot: scaled(hotspot, scale),
        })
        .collect();
    let mut scales: Vec<ScaledDisplay> = unlisted.into_iter().chain(listed).collect();
    scales.sort_by(|a, b| a.scale.total_cmp(&b.scale));

    match scales
        .windows(2)
        .find(|pair| same_scale(pair[0].scale, pair[1].scale))
    {
        Some(pair) => Err(invalid_scale(name, pair[0].scale, "listed more than once")),
        None => Ok(scales),
    }
}

fn listed_scale(
    name: &str,
    base: &Display,
    hotspot: Hotspot,
    found: &[(f64, Display)],
    key: String,
    definition: ScaleDef,
) -> Result<ScaledDisplay, Error> {
    let invalid = |reason| Error::InvalidScale {
        cursor: name.to_string(),
        scale: key.clone(),
        reason,
    };
    let scale = key
        .parse()
        .map_err(|_| "not a number")
        .and_then(checked_scale)
        .map_err(invalid)?;

    let display = match (definition.file, definition.frames, base) {
        (Some(_), Some(_), _) => Err("set either `file` or `frames`, not both"),
        (Some(_), None, Display::Animated(_)) => Err("the cursor is animated; set `frames`"),
        (None, Some(_), Display::Static(_)) => Err("the cursor is static; set `file`"),
        (None, Some(paths), Display::Animated(frames)) if paths.len() != frames.len() => {
            Err("`frames` needs one image for each of the cursor's frames")
        }
        (Some(path), None, _) => Ok(base.with_paths(vec![path])),
        (None, Some(paths), _) => Ok(base.with_paths(paths)),
        (None, None, _) => found
            .iter()
            .find(|(candidate, _)| same_scale(*candidate, scale))
            .map(|(_, display)| display.clone())
            .ok_or("no image found; name it `<file>@<scale>x` or set `file` or `frames`"),
    }
    .map_err(invalid)?;

    Ok(ScaledDisplay {
        scale,
        display,
        hotspot: definition
            .hotspot
            .map(Into::into)
            .unwrap_or_else(|| scaled(hotspot, scale)),
    })
}

/// Scales every frame has an `<file>@<scale>x` image for.
fn conventional_scales(
    store: &dyn ProjectStore,
    name: &str,
    display: &Display,
) -> Result<Vec<(f64, Display)>, Error> {
    let per_frame = display
        .paths()
        .into_iter()
        .map(|path| siblings(store, name, path))
        .collect::<Result<Vec<_>, _>>()?;

    let mut scales: Vec<f64> = per_frame
        .iter()
        .flatten()
        .map(|(scale, _)| *scale)
        .collect();
    scales.sort_by(f64::total_cmp);
    scales.dedup_by(|a, b| same_scale(*a, *b));

    scales
        .into_iter()
        .map(|scale| {
            per_frame
                .iter()
                .map(|images| {
                    images
                        .iter()
                        .find(|(candidate, _)| same_scale(*candidate, scale))
                        .map(|(_, path)| path.clone())
                })
                .collect::<Option<Vec<_>>>()
                .map(|paths| (scale, display.with_paths(paths)))
                .ok_or_else(|| {
                    invalid_scale(name, scale, "only some frames have an image at this scale")
                })
        })
        .collect()
}

/// The `<stem>@<scale>x.<extension>` files next to `path`.
fn siblings(
    store: &dyn ProjectStore,
    name: &str,
    path: &Path,
) -> Result<Vec<(f64, PathBuf)>, Error> {
    let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else {
        return Ok(Vec::new());
    };
    let prefix = format!("{stem}@");
    let directory = path.parent().unwrap_or(Path::new(""));

    let mut found = store
        .list(directory)?
        .into_iter()
        .filter_map(|candidate| {
            let scale = candidate
                .file_stem()?
                .to_str()?
                .strip_prefix(&prefix)?
                .strip_suffix('x')?
                .parse()
                .ok()?;
            Some((scale, candidate))
        })
        .map(|(scale, candidate)| {
            checked_scale(scale)
                .map(|scale| (scale, candidate))
                .map_err(|reason| invalid_scale(name, scale, reason))
        })
        .collect::<Result<Vec<_>, _>>()?;
    found.sort_by(|a, b| a.0.total_cmp(&b.0));

    match found
        .windows(2)
        .find(|pair| same_scale(pair[0].0, pair[1].0))
    {
        Some(pair) => Err(invalid_scale(name, pair[0].0, "more than one image found")),
        None => Ok(found),
    }
}

fn checked_scale(scale: f64) -> Result<f64, &'static str> {
    match scale {
        scale if !scale.is_finite() || scale <= 0.0 => Err("scales must be above 0"),
        scale if same_scale(scale, 1.0) => {
            Err("1x is the cursor's own image; set `file`, `frames` and `hotspot` on the cursor")
        }
        scale => Ok(scale),
    }
}

/// Scales written in decimal match despite rounding.
fn same_scale(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

fn scaled(hotspot: Hotspot, scale: f64) -> Hotspot {
    Hotspot::new(hotspot.x * scale, hotspot.y * scale)
}

fn invalid_scale(name: &str, scale: f64, reason: &'static str) -> Error {
    Error::InvalidScale {
        cursor: name.to_string(),
        scale: scale.to_string(),
        reason,
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("project file ({PROJECT_FILE}) not found")]
    ProjectFileNotFound,

    #[error("invalid project file")]
    ProjectFileInvalid(#[from] crate::core::project::Error),

    #[error("cursor `{cursor}`: {reason}")]
    InvalidCursor {
        cursor: String,
        reason: &'static str,
    },

    #[error("cursor `{cursor}`, scale {scale}: {reason}")]
    InvalidScale {
        cursor: String,
        scale: String,
        reason: &'static str,
    },

    #[error("cursor `{cursor}`: no image found (tried {tried:?}); set `file` or `frames`")]
    ImageNotFound { cursor: String, tried: Vec<PathBuf> },

    #[error("`build.targets`: {0}")]
    UnknownBuildTarget(#[from] UnknownTarget),

    #[error("`build.targets` is empty; leave it out to build every target")]
    NoBuildTargets,

    #[error(transparent)]
    Io(#[from] std::io::Error),
}

/// The project's `[build]` table, with its defaults filled in.
#[derive(Debug, Clone, PartialEq)]
pub struct BuildSettings {
    /// The targets to build, in [`Target::ALL`] order, without repeats.
    pub targets: Vec<Target>,
    /// Where to write the packs, relative to the project unless absolute.
    pub output: PathBuf,
}

impl Default for BuildSettings {
    fn default() -> Self {
        Self {
            targets: Target::ALL.to_vec(),
            output: PathBuf::from(DEFAULT_OUTPUT),
        }
    }
}

impl TryFrom<BuildDef> for BuildSettings {
    type Error = Error;

    fn try_from(BuildDef { targets, output }: BuildDef) -> Result<Self, Self::Error> {
        let targets = match targets {
            None => Target::ALL.to_vec(),
            Some(keys) if keys.is_empty() => return Err(Error::NoBuildTargets),
            Some(keys) => {
                let mut targets = keys
                    .iter()
                    .map(|key| key.parse())
                    .collect::<Result<Vec<Target>, _>>()?;
                targets.sort();
                targets.dedup();
                targets
            }
        };

        Ok(Self {
            targets,
            output: output.unwrap_or_else(|| PathBuf::from(DEFAULT_OUTPUT)),
        })
    }
}

#[derive(Debug)]
pub struct Metadata {
    pub name: String,
    pub author: String,
    pub license: Option<String>,
}

impl From<&ProjectFile> for Metadata {
    fn from(
        ProjectFile {
            name,
            author,
            license,
            ..
        }: &ProjectFile,
    ) -> Self {
        Self {
            name: name.clone(),
            author: author.clone(),
            license: license.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{cursor::Hotspot, io::MemoryStore};

    fn store(files: &[(&str, &str)]) -> MemoryStore {
        files
            .iter()
            .fold(MemoryStore::new(), |mut store, (path, data)| {
                store.put(Path::new(path), data.as_bytes()).unwrap();
                store
            })
    }

    const HEADER: &str = "version = 0\nname = \"Test\"\nauthor = \"Me\"\n";

    #[test]
    fn resolves_cursor_images_and_assignments() {
        let manifest = format!(
            "{HEADER}
            [cursors.default]
            hotspot = [1, 2]

            [cursors.pointer]
            file = \"hand.svg\"

            [cursors.busy]
            assign = \"progress\"
            frames = [\"busy-1.svg\", \"busy-2.svg\"]
            frame-duration = 40

            [cursors.extra]
            "
        );
        let project = Project::open_with(store(&[
            (PROJECT_FILE, &manifest),
            ("default.svg", "<svg/>"),
            ("default.png", ""),
            ("extra.png", ""),
        ]))
        .expect("project opens");

        let default = &project.cursors["default"];
        assert_eq!(default.assignment, Some(Assignment::Default));
        assert_eq!(default.hotspot, Hotspot::new(1.0, 2.0));
        assert!(
            matches!(&default.display, Display::Static(frame) if frame.path == Path::new("default.svg"))
        );

        let pointer = &project.cursors["pointer"];
        assert!(
            matches!(&pointer.display, Display::Static(frame) if frame.path == Path::new("hand.svg"))
        );

        let busy = &project.cursors["busy"];
        assert_eq!(busy.assignment, Some(Assignment::Progress));
        let Display::Animated(frames) = &busy.display else {
            panic!("busy is animated");
        };
        let frames: Vec<_> = frames
            .iter()
            .map(|frame| (frame.frame.path.clone(), frame.duration_ms))
            .collect();
        assert_eq!(
            frames,
            [
                (PathBuf::from("busy-1.svg"), 40),
                (PathBuf::from("busy-2.svg"), 40)
            ]
        );

        let extra = &project.cursors["extra"];
        assert_eq!(extra.assignment, None);
        assert!(
            matches!(&extra.display, Display::Static(frame) if frame.path == Path::new("extra.png"))
        );
    }

    #[test]
    fn reads_build_settings() {
        let open = |build: &str| {
            let manifest = format!("{HEADER}{build}");
            Project::open_with(store(&[(PROJECT_FILE, &manifest)])).map(|project| project.build)
        };

        let settings = |targets: &[Target], output: &str| BuildSettings {
            targets: targets.to_vec(),
            output: PathBuf::from(output),
        };
        let cases = [
            ("", settings(Target::ALL, "output")),
            ("[build]\n", settings(Target::ALL, "output")),
            ("[build]\noutput = \"dist\"", settings(Target::ALL, "dist")),
            (
                "[build]\ntargets = [\"web\", \"windows\", \"win\"]",
                settings(&[Target::Windows, Target::Web], "output"),
            ),
        ];
        for (build, expected) in cases {
            assert_eq!(open(build).expect(build), expected, "{build:?}");
        }

        let errors = [
            ("[build]\ntargets = []", "empty"),
            ("[build]\ntargets = [\"amiga\"]", "amiga"),
        ];
        for (build, expected) in errors {
            let error = open(build).expect_err(build).to_string();
            assert!(error.contains(expected), "{build:?}: {error}");
        }
    }

    #[test]
    fn rejects_invalid_cursors() {
        let cases = [
            (
                "[cursors.a]\nfile = \"a.svg\"\nframes = [\"a.svg\"]",
                "both file and frames",
            ),
            ("[cursors.a]\nframes = []", "empty frames"),
            (
                "[cursors.a]\nfile = \"a.svg\"\nframe-duration = 10",
                "duration without frames",
            ),
            ("[cursors.missing]", "no default image"),
        ];
        for (cursors, description) in cases {
            let manifest = format!("{HEADER}{cursors}");
            let result = Project::open_with(store(&[(PROJECT_FILE, &manifest)]));
            assert!(result.is_err(), "{description}");
        }
    }

    fn scales_of(project: &Project, cursor: &str) -> Vec<(f64, Vec<PathBuf>, Hotspot)> {
        project.cursors[cursor]
            .scales
            .iter()
            .map(|scaled| {
                let paths = scaled.display.paths().into_iter().cloned().collect();
                (scaled.scale, paths, scaled.hotspot)
            })
            .collect()
    }

    #[test]
    fn finds_images_for_other_scales() {
        let manifest = format!(
            "{HEADER}
            [cursors.default]
            hotspot = [1, 2]

            [cursors.wait]
            frames = [\"wait/0.png\", \"wait/1.png\"]

            [cursors.text]
            hotspot = [1, 1]
            scales.\"1.5\" = {{ hotspot = [3, 3] }}
            scales.3 = {{ file = \"big-text.png\", hotspot = [9, 9] }}
            "
        );
        let project = Project::open_with(store(&[
            (PROJECT_FILE, &manifest),
            ("default.svg", ""),
            ("default@2x.png", ""),
            ("default@1.5x.svg", ""),
            ("default-other@2x.png", ""),
            ("wait/0.png", ""),
            ("wait/1.png", ""),
            ("wait/0@2x.png", ""),
            ("wait/1@2x.png", ""),
            ("text.png", ""),
            ("text@1.5x.png", ""),
            ("big-text.png", ""),
        ]))
        .expect("project opens");

        let path = |paths: &[&str]| paths.iter().map(PathBuf::from).collect::<Vec<_>>();
        let cases = [
            (
                "default",
                vec![
                    (1.5, path(&["default@1.5x.svg"]), Hotspot::new(1.5, 3.0)),
                    (2.0, path(&["default@2x.png"]), Hotspot::new(2.0, 4.0)),
                ],
            ),
            (
                "wait",
                vec![(
                    2.0,
                    path(&["wait/0@2x.png", "wait/1@2x.png"]),
                    Hotspot::default(),
                )],
            ),
            (
                "text",
                vec![
                    (1.5, path(&["text@1.5x.png"]), Hotspot::new(3.0, 3.0)),
                    (3.0, path(&["big-text.png"]), Hotspot::new(9.0, 9.0)),
                ],
            ),
        ];
        for (cursor, expected) in cases {
            assert_eq!(scales_of(&project, cursor), expected, "{cursor}");
        }
    }

    #[test]
    fn rejects_invalid_scales() {
        let cases: [(&str, &[&str], &str); 10] = [
            (
                "[cursors.a]",
                &["a@2x.png", "a@2x.svg"],
                "two images for one scale",
            ),
            ("[cursors.a]", &["a@1x.png"], "a 1x image by convention"),
            (
                "[cursors.a]\nscales.abc = {}",
                &[],
                "a scale that isn't a number",
            ),
            ("[cursors.a]\nscales.1 = {}", &[], "a listed 1x scale"),
            ("[cursors.a]\nscales.0 = {}", &[], "a zero scale"),
            (
                "[cursors.a]\nscales.2 = { file = \"b.png\" }\nscales.\"2.0\" = { file = \"c.png\" }",
                &[],
                "one scale listed twice",
            ),
            (
                "[cursors.a]\nscales.2 = {}",
                &[],
                "a listed scale without an image",
            ),
            (
                "[cursors.a]\nscales.2 = { frames = [\"b.png\"] }",
                &[],
                "frames for a static cursor",
            ),
            (
                "[cursors.a]\nframes = [\"a.png\", \"b.png\"]\nscales.2 = { frames = [\"c.png\"] }",
                &["b.png"],
                "too few frames",
            ),
            (
                "[cursors.a]\nframes = [\"a.png\", \"b.png\"]",
                &["b.png", "a@2x.png"],
                "only some frames have a scale",
            ),
        ];
        for (cursors, files, description) in cases {
            let manifest = format!("{HEADER}{cursors}");
            let files: Vec<(&str, &str)> = [(PROJECT_FILE, manifest.as_str()), ("a.png", "")]
                .into_iter()
                .chain(files.iter().map(|path| (*path, "")))
                .collect();
            let result = Project::open_with(store(&files));
            assert!(
                matches!(result, Err(Error::InvalidScale { .. })),
                "{description}: {result:?}"
            );
        }
    }

    #[test]
    fn reports_a_missing_project_file() {
        let result = Project::open_with(MemoryStore::new());
        assert!(matches!(result, Err(Error::ProjectFileNotFound)));
    }
}
