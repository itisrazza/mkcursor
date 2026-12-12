use std::{fmt, path::PathBuf};

use indexmap::IndexMap;
use mkcursor_core::{Frame, Slot};

use crate::{
    io::ProjectStore,
    project::Project,
    render::{Artwork, Images},
    roles::{self, Fill},
    target::Target,
};

mod macursor;
mod web;
pub(crate) mod windows;
pub(crate) mod xcursor;

/// One image size a target writes for a cursor, and the display scaling it
/// serves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rendition {
    /// The image's width and height in pixels.
    pub size: u32,
    /// The display scaling it's drawn for: 1.0 at 100%.
    pub scaling: f64,
    /// Pixels per source unit.
    scale: f64,
}

impl Rendition {
    /// For targets with fixed sizes, where `nominal` is the size at 100%.
    /// Art too big for `nominal` is shrunk to fit, as
    /// [`Artwork::render_nominal`] does.
    fn nominal(artwork: &Artwork, size: u32, nominal: u32) -> Self {
        Self {
            size,
            scaling: size as f64 / nominal as f64,
            scale: size as f64 / nominal.max(artwork.base_size()) as f64,
        }
    }

    /// For targets that scale the 1x image size by a whole factor.
    fn scaled(artwork: &Artwork, scale: u32) -> Self {
        Self {
            size: artwork.base_size() * scale,
            scaling: scale as f64,
            scale: scale as f64,
        }
    }

    /// Every frame, as the target writes it.
    pub fn render(&self, artwork: &Artwork) -> Vec<Frame> {
        artwork.render(self.scale, self.size)
    }
}

/// Renders each of `renditions`, grouped by frame: the first frame at every
/// size, then the second, and so on.
fn render_by_frame(artwork: &Artwork, renditions: &[Rendition]) -> Vec<Vec<Frame>> {
    let by_size: Vec<Vec<Frame>> = renditions.iter().map(|r| r.render(artwork)).collect();
    (0..by_size.first().map_or(0, Vec::len))
        .map(|step| by_size.iter().map(|frames| frames[step].clone()).collect())
        .collect()
}

/// The images `target` writes for `artwork`, smallest first.
pub fn renditions(target: Target, artwork: &Artwork) -> Vec<Rendition> {
    match target {
        Target::Windows => windows::renditions(artwork),
        Target::MaCursor => macursor::renditions(artwork),
        Target::Xcursor => xcursor::renditions(artwork),
        Target::Web => web::renditions(artwork),
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cursor `{cursor}`")]
    Render {
        cursor: String,
        source: crate::render::Error,
    },

    #[error("writing {path}")]
    Write {
        path: PathBuf,
        source: std::io::Error,
    },

    #[error(transparent)]
    Roles(#[from] roles::Error),
}

/// Something a target could not represent faithfully; the build still
/// succeeds.
#[derive(Debug, Clone, PartialEq)]
pub enum Warning {
    /// The cursor has no assignment, so the target has nowhere to put it.
    Unassigned { cursor: String },
    /// The target has no slot for the cursor's assignment.
    Unsupported { cursor: String, reason: String },
    /// Cursors claiming this cursor's roles explicitly take precedence.
    Shadowed { cursor: String, by: Vec<String> },
    /// The target only shows the first frame of animated cursors.
    StaticOnly { cursor: String },
    /// The target needs one frame duration; the first frame's is used.
    UniformDuration { cursor: String, duration_ms: u32 },
}

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Warning::Unassigned { cursor } => {
                write!(
                    f,
                    "`{cursor}` is skipped: it has no assignment (set `assign`)"
                )
            }
            Warning::Unsupported { cursor, reason } => write!(f, "`{cursor}` is skipped: {reason}"),
            Warning::Shadowed { cursor, by } => write!(
                f,
                "`{cursor}` is skipped: {} claim its roles with `target` (see `mkcursor map`)",
                by.iter()
                    .map(|name| format!("`{name}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Warning::StaticOnly { cursor } => {
                write!(
                    f,
                    "`{cursor}` is animated, but only its first frame is used"
                )
            }
            Warning::UniformDuration {
                cursor,
                duration_ms,
            } => write!(
                f,
                "`{cursor}` has uneven frame durations; every frame lasts {duration_ms} ms"
            ),
        }
    }
}

/// A project with its artwork decoded, ready to export to any target.
pub struct Build<'a> {
    pub project: &'a Project,
    pub artwork: IndexMap<String, Artwork>,
}

impl<'a> Build<'a> {
    pub fn new(project: &'a Project) -> Result<Self, Error> {
        Self::with_images(project, &mut Images::new())
    }

    /// [`new`](Build::new), decoding only images `images` doesn't already
    /// hold, and keeping the ones it decodes there for next time.
    pub fn with_images(project: &'a Project, images: &mut Images) -> Result<Self, Error> {
        roles::validate(project)?;
        let artwork = project
            .cursors
            .iter()
            .map(|(name, cursor)| {
                Artwork::load_with(project.store.as_ref(), cursor, images)
                    .map(|artwork| (name.clone(), artwork))
                    .map_err(|source| Error::Render {
                        cursor: name.clone(),
                        source,
                    })
            })
            .collect::<Result<_, _>>()?;
        Self::from_artwork(project, artwork)
    }

    /// A build from artwork already loaded, one for each of the project's
    /// cursors, as an app keeps it while a project changes.
    pub fn from_artwork(
        project: &'a Project,
        artwork: IndexMap<String, Artwork>,
    ) -> Result<Self, Error> {
        roles::validate(project)?;

        // The largest cursor fills the output; the rest keep their size
        // relative to it.
        let extent = artwork
            .values()
            .map(Artwork::own_extent)
            .fold(0.0, f64::max);
        let artwork = artwork
            .into_iter()
            .map(|(name, artwork)| (name, artwork.with_extent(extent)))
            .collect();

        Ok(Self { project, artwork })
    }

    /// What [`export`](Build::export) would warn about for `target`, without
    /// rendering or writing anything.
    pub fn warnings(&self, target: Target) -> Vec<Warning> {
        match target {
            Target::Windows => windows::warnings(self),
            Target::MaCursor => macursor::warnings(self),
            Target::Xcursor => xcursor::warnings(self),
            Target::Web => web::warnings(self),
        }
    }

    /// Writes the target's files into `output` and returns any warnings.
    pub fn export(
        &self,
        target: Target,
        output: &mut dyn ProjectStore,
    ) -> Result<Vec<Warning>, Error> {
        match target {
            Target::Windows => windows::export(self, output),
            Target::MaCursor => macursor::export(self, output),
            Target::Xcursor => xcursor::export(self, output),
            Target::Web => web::export(self, output),
        }
    }

    /// Warnings for cursors that fill none of a target's roles. Cursors
    /// meant only for other targets are skipped silently.
    fn unused<S: Slot>(&self, fills: &[Fill<S>]) -> Vec<Warning> {
        self.project
            .cursors
            .iter()
            .filter(|(name, _)| !fills.iter().any(|fill| &fill.cursor == *name))
            .filter(|(name, _)| !roles::is_target_only(self.project, name))
            .map(|(name, definition)| {
                let cursor = name.clone();
                let Some(assignment) = definition.assignment else {
                    return Warning::Unassigned { cursor };
                };

                match mkcursor_core::resolve::<S>(assignment) {
                    Err(reason) => Warning::Unsupported {
                        cursor,
                        reason: reason.to_string(),
                    },
                    Ok(_) => {
                        let mut by: Vec<String> = fills
                            .iter()
                            .filter(|fill| fill.slot.sources().first() == Some(&assignment))
                            .map(|fill| fill.cursor.clone())
                            .collect();
                        by.dedup();
                        Warning::Shadowed { cursor, by }
                    }
                }
            })
            .collect()
    }

    /// Warns when an animation has more than one frame duration.
    fn uniform_duration(&self, cursor: &str) -> (u32, Option<Warning>) {
        let durations = &self.artwork[cursor].durations;
        let duration_ms = durations[0];
        let warning = durations
            .iter()
            .any(|duration| *duration != duration_ms)
            .then(|| Warning::UniformDuration {
                cursor: cursor.to_string(),
                duration_ms,
            });
        (duration_ms, warning)
    }
}

fn write(
    output: &mut dyn ProjectStore,
    path: impl Into<PathBuf>,
    data: &[u8],
) -> Result<(), Error> {
    let path = path.into();
    output
        .put(&path, data)
        .map_err(|source| Error::Write { path, source })
}

/// Makes a name safe to use as a single path component on every operating system.
fn file_name(name: &str) -> String {
    name.chars()
        .map(|character| match character {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            character if character.is_control() => '_',
            character => character,
        })
        .collect::<String>()
        .trim_matches(['.', ' '])
        .to_string()
}

fn render_error(cursor: &str) -> impl FnOnce(crate::render::Error) -> Error + '_ {
    move |source| Error::Render {
        cursor: cursor.to_string(),
        source,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warnings_read_as_sentences() {
        let cursor = || "cell".to_string();
        let cases = [
            (
                Warning::Unassigned { cursor: cursor() },
                "`cell` is skipped: it has no assignment (set `assign`)",
            ),
            (
                Warning::Unsupported {
                    cursor: cursor(),
                    reason: mkcursor_core::Error::UnknownTry {
                        alternative: mkcursor_core::Assignment::Crosshair,
                    }
                    .to_string(),
                },
                "`cell` is skipped: doesn't have a matching role; try `crosshair`",
            ),
            (
                Warning::Shadowed {
                    cursor: cursor(),
                    by: vec!["a".into(), "b".into()],
                },
                "`cell` is skipped: `a`, `b` claim its roles with `target` (see `mkcursor map`)",
            ),
            (
                Warning::StaticOnly { cursor: cursor() },
                "`cell` is animated, but only its first frame is used",
            ),
            (
                Warning::UniformDuration {
                    cursor: cursor(),
                    duration_ms: 40,
                },
                "`cell` has uneven frame durations; every frame lasts 40 ms",
            ),
        ];
        for (warning, expected) in cases {
            assert_eq!(warning.to_string(), expected, "{warning:?}");
        }
    }

    #[test]
    fn file_names_are_single_safe_components() {
        let cases = [
            ("Razza Cursors", "Razza Cursors"),
            ("a/b\\c", "a_b_c"),
            ("../x", "_x"),
            ("what?", "what_"),
            (" spaced. ", "spaced"),
        ];
        for (input, expected) in cases {
            assert_eq!(file_name(input), expected, "{input:?}");
        }
    }
}
