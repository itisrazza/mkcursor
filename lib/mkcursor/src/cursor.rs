use std::path::PathBuf;

use indexmap::IndexMap;
use mkcursor_core::Assignment;

#[derive(Debug, Clone)]
pub struct Cursor {
    pub display: Display,
    pub hotspot: Hotspot,
    pub assignment: Option<Assignment>,
    /// Platform roles claimed explicitly, keyed by platform.
    pub platform: IndexMap<String, Vec<String>>,
    /// Images drawn for scales other than 1x, smallest first.
    pub scales: Vec<ScaledDisplay>,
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
