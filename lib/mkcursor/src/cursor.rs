use std::path::PathBuf;

use indexmap::IndexMap;
use mkcursor_core::{Assignment, project::CursorDef};

/// A cursor of an open project: its settings as written, and what they
/// resolve to. Change it through [`Project`](crate::project::Project), which
/// keeps the two in step.
#[derive(Debug, Clone)]
pub struct Cursor {
    pub display: Display,
    pub hotspot: Hotspot,
    pub assignment: Option<Assignment>,
    /// Target roles claimed explicitly, keyed by target.
    pub claims: IndexMap<String, Vec<String>>,
    /// Images drawn for scales other than 1x, smallest first.
    pub scales: Vec<ScaledDisplay>,
    /// The settings as the project file would hold them.
    pub(crate) definition: CursorDef,
    /// Its name in the project file as last read or committed; `None` for
    /// a cursor added since.
    pub(crate) committed_as: Option<String>,
}

impl Cursor {
    /// The cursor's settings as written: what's left out takes its default.
    pub fn definition(&self) -> &CursorDef {
        &self.definition
    }
}

/// A cursor's image drawn for one scale.
#[derive(Debug, Clone)]
pub struct ScaledDisplay {
    pub scale: f64,
    pub display: Display,
    /// In this image's pixels.
    pub hotspot: Hotspot,
}

#[derive(Debug, Clone)]
pub enum Display {
    Static(FrameRef),
    Animated(Vec<AnimatedFrameRef>),
}

#[derive(Debug, Clone)]
pub struct FrameRef {
    pub path: PathBuf,
}

#[derive(Debug, Clone)]
pub struct AnimatedFrameRef {
    pub duration_ms: usize,
    pub frame: FrameRef,
}

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Hotspot {
    pub x: f64,
    pub y: f64,
}

impl From<crate::core::project::Hotspot> for Hotspot {
    fn from(mkcursor_core::project::Hotspot { x, y }: crate::core::project::Hotspot) -> Self {
        Self { x, y }
    }
}

impl From<(f64, f64)> for Hotspot {
    fn from((x, y): (f64, f64)) -> Self {
        Self { x, y }
    }
}

impl Hotspot {
    pub fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

impl Display {
    pub fn paths(&self) -> Vec<&PathBuf> {
        match self {
            Display::Static(frame) => vec![&frame.path],
            Display::Animated(frames) => frames.iter().map(|frame| &frame.frame.path).collect(),
        }
    }
}

impl Display {
    /// The same display with each frame's image replaced, in order.
    pub fn with_paths(&self, paths: Vec<PathBuf>) -> Display {
        match self {
            Display::Static(_) => Display::Static(FrameRef {
                path: paths
                    .into_iter()
                    .next()
                    .expect("a static display has one path"),
            }),
            Display::Animated(frames) => Display::Animated(
                frames
                    .iter()
                    .zip(paths)
                    .map(|(frame, path)| AnimatedFrameRef {
                        duration_ms: frame.duration_ms,
                        frame: FrameRef { path },
                    })
                    .collect(),
            ),
        }
    }
}
