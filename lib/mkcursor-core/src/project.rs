use std::path::PathBuf;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::Assignment;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    TomlSer(#[from] toml::ser::Error),
    #[error(transparent)]
    TomlDe(#[from] toml::de::Error),
    #[error(
        "project file version {found} isn't supported; this version of mkcursor reads version {}",
        ProjectFile::VERSION
    )]
    UnsupportedVersion { found: u32 },
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectFile {
    /// The project file format's version. Stays 0 until mkcursor 1.0.
    pub version: u32,
    pub name: String,
    pub author: String,
    pub license: Option<String>,
    /// How `mkcursor build` and the apps build the project, unless told
    /// otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build: Option<BuildDef>,
    #[serde(default)]
    pub cursors: IndexMap<String, CursorDef>,
}

/// The `[build]` table: build settings kept with the project. Command-line
/// options override each one.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuildDef {
    /// Keys of the targets to build. Defaults to every target.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub targets: Option<Vec<String>>,
    /// Where to write the packs, relative to the project folder. Defaults to
    /// `output`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output: Option<PathBuf>,
}

impl TryFrom<&[u8]> for ProjectFile {
    type Error = Error;

    fn try_from(data: &[u8]) -> Result<Self, Self::Error> {
        let project: ProjectFile = toml::from_slice(data)?;
        match project.version {
            Self::VERSION => Ok(project),
            found => Err(Error::UnsupportedVersion { found }),
        }
    }
}

impl ProjectFile {
    /// The only project file version this build reads and writes.
    pub const VERSION: u32 = 0;

    pub fn to_toml(&self) -> Result<String, Error> {
        toml::to_string(self).map_err(Into::into)
    }
}

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct CursorDef {
    /// Defaults to the assignment matching the cursor's name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub assign: Option<Assignment>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hotspot: Option<Hotspot>,
    /// Image for a static cursor. Defaults to `<name>.svg` or `<name>.png`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<PathBuf>,
    /// Images for an animated cursor, in order.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frames: Option<Vec<PathBuf>>,
    /// Duration of each animation frame, in milliseconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frame_duration: Option<u32>,
    /// Target roles this cursor claims explicitly, by target key; these take
    /// precedence over roles derived from `assign`.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub target: IndexMap<String, Roles>,
    /// Images drawn for other scales, keyed by scale factor (`"2"`, `"1.5"`).
    /// Images named `<file>@<scale>x` are found without being listed.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub scales: IndexMap<String, ScaleDef>,
}

/// One scale's image, overriding what naming convention would find.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct ScaleDef {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frames: Option<Vec<PathBuf>>,
    /// In this image's pixels. Defaults to the cursor's hotspot times the
    /// scale.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hotspot: Option<Hotspot>,
}

/// One role name or several.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Roles {
    One(String),
    Many(Vec<String>),
}

impl Roles {
    pub fn names(&self) -> &[String] {
        match self {
            Roles::One(name) => std::slice::from_ref(name),
            Roles::Many(names) => names,
        }
    }
}

/// A point in the source image's coordinates, written as `[x, y]`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(from = "[f64; 2]", into = "[f64; 2]")]
pub struct Hotspot {
    pub x: f64,
    pub y: f64,
}

impl From<[f64; 2]> for Hotspot {
    fn from([x, y]: [f64; 2]) -> Self {
        Self { x, y }
    }
}

impl From<Hotspot> for [f64; 2] {
    fn from(Hotspot { x, y }: Hotspot) -> Self {
        [x, y]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Result<ProjectFile, Error> {
        ProjectFile::try_from(text.as_bytes())
    }

    #[test]
    fn parses_cursor_definitions() {
        let project = parse(
            r#"
            version = 0
            name = "Test"
            author = "Me"

            [cursors.default]
            hotspot = [23, 23.5]

            [cursors.busy]
            assign = "progress"
            frames = ["busy-1.svg", "busy-2.png"]
            frame-duration = 50

            [cursors.location]
            target.windows = "pin"
            target.macursor = ["arrow", "arrow-s"]

            [cursors.text]
            scales.2 = { file = "text-big.png" }
            scales."1.5" = { hotspot = [3, 4] }

            [build]
            targets = ["windows", "web"]
            output = "dist"
            "#,
        )
        .expect("project parses");

        assert_eq!(
            project.build,
            Some(BuildDef {
                targets: Some(vec!["windows".into(), "web".into()]),
                output: Some(PathBuf::from("dist")),
            })
        );

        let default = &project.cursors["default"];
        assert_eq!(default.hotspot, Some(Hotspot { x: 23.0, y: 23.5 }));
        assert_eq!(default.assign, None);

        let busy = &project.cursors["busy"];
        assert_eq!(busy.assign, Some(Assignment::Progress));
        assert_eq!(
            busy.frames,
            Some(vec![
                PathBuf::from("busy-1.svg"),
                PathBuf::from("busy-2.png")
            ])
        );
        assert_eq!(busy.frame_duration, Some(50));
        assert!(busy.target.is_empty());

        let location = &project.cursors["location"];
        let roles = |target: &str| location.target[target].names().to_vec();
        assert_eq!(roles("windows"), ["pin"]);
        assert_eq!(roles("macursor"), ["arrow", "arrow-s"]);
        assert_eq!(location.target.len(), 2);

        let scales = &project.cursors["text"].scales;
        assert_eq!(scales.keys().collect::<Vec<_>>(), ["2", "1.5"]);
        assert_eq!(scales["2"].file, Some(PathBuf::from("text-big.png")));
        assert_eq!(scales["1.5"].hotspot, Some(Hotspot { x: 3.0, y: 4.0 }));
    }

    #[test]
    fn rejects_invalid_projects() {
        const HEADER: &str = "version = 0\nname = \"a\"\nauthor = \"b\"\n";
        let cases = [
            ("unknown cursor key", "[cursors.x]\nhotpoint = [1, 2]"),
            ("unknown top-level key", "edition = 1"),
            ("unknown assignment", "[cursors.x]\nassign = \"arrow\""),
            ("short hotspot", "[cursors.x]\nhotspot = [1]"),
            (
                "unknown scale key",
                "[cursors.x]\nscales.2 = { image = \"a.png\" }",
            ),
            ("role is not a string", "[cursors.x]\ntarget.windows = 1"),
            ("unknown build key", "[build]\nformats = [\"web\"]"),
            ("targets is not a list", "[build]\ntargets = \"web\""),
        ];
        for (description, body) in cases {
            assert!(parse(&format!("{HEADER}{body}")).is_err(), "{description}");
        }

        let headers = [
            ("missing author", "version = 0\nname = \"a\""),
            ("missing version", "name = \"a\"\nauthor = \"b\""),
        ];
        for (description, text) in headers {
            assert!(parse(text).is_err(), "{description}");
        }
    }

    #[test]
    fn rejects_other_versions() {
        let result = parse("version = 1\nname = \"a\"\nauthor = \"b\"");
        assert!(
            matches!(result, Err(Error::UnsupportedVersion { found: 1 })),
            "{result:?}"
        );
    }

    #[test]
    fn round_trips_through_toml() {
        let text = "version = 0\nname = \"a\"\nauthor = \"b\"\n\n[cursors.x]\nassign = \"wait\"\nhotspot = [1.0, 2.0]\n";
        let project = parse(text).expect("project parses");
        let written = project.to_toml().expect("project serialises");
        let reparsed = parse(&written).expect("written project parses");
        assert_eq!(
            reparsed.cursors["x"].hotspot,
            Some(Hotspot { x: 1.0, y: 2.0 })
        );
        assert_eq!(reparsed.cursors["x"].assign, Some(Assignment::Wait));
    }
}
