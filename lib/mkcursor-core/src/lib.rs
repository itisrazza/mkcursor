use std::{fmt::Display, str::FromStr};

use serde::{Deserialize, Serialize};

pub mod decode;
pub mod project;

// Targets
pub mod macursor;
pub mod windows;
pub mod xcursor;

/// A straight-alpha RGBA8 image.
#[derive(Debug, Clone, PartialEq)]
pub struct Bitmap {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Bitmap {
    pub fn pixels(&self) -> impl Iterator<Item = [u8; 4]> + '_ {
        self.rgba.as_chunks::<4>().0.iter().copied()
    }
}

/// A rendered cursor image at one size, with its hotspot in pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    pub bitmap: Bitmap,
    pub hotspot: (u32, u32),
    pub duration_ms: u32,
}

/// A platform cursor role, filled from the first project cursor that matches
/// one of its [`sources`](Slot::sources), in order of preference.
pub trait Slot: Copy + Eq + 'static {
    const ALL: &'static [Self];

    /// The name a project file uses to claim this role explicitly.
    fn name(self) -> &'static str;

    /// Assignments that can fill this role: a direct match first, then
    /// fallbacks. Platform-only roles have none.
    fn sources(self) -> &'static [Assignment];

    fn from_name(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|slot| slot.name() == name)
    }
}

/// Finds the slot an assignment maps to directly. When it only serves as a
/// fallback for another slot, the error names that slot's preferred
/// assignment.
pub fn resolve<S: Slot>(assignment: Assignment) -> Result<S, Error> {
    if let Some(slot) = S::ALL
        .iter()
        .find(|slot| slot.sources().first() == Some(&assignment))
    {
        return Ok(*slot);
    }

    S::ALL
        .iter()
        .find(|slot| slot.sources().contains(&assignment))
        .map(|slot| Error::UnknownTry {
            alternative: slot.sources()[0],
        })
        .map_or(Err(Error::Unknown), Err)
}

/// Cursor assignments.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Assignment {
    Default,
    ContextMenu,
    Help,
    Pointer,
    Progress,
    Wait,
    Cell,
    Crosshair,
    Text,
    VerticalText,
    Alias,
    Copy,
    Move,
    NoDrop,
    NotAllowed,
    Grab,
    Grabbing,
    AllScroll,
    ColResize,
    RowResize,
    NResize,
    EResize,
    SResize,
    WResize,
    NeResize,
    NwResize,
    SeResize,
    SwResize,
    EwResize,
    NsResize,
    NeswResize,
    NwseResize,
    ZoomIn,
    ZoomOut,
}

/// Writes the CSS name users put in project files, such as `ns-resize`.
impl Display for Assignment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

impl Assignment {
    pub const ALL: &[Assignment] = &[
        Self::Default,
        Self::ContextMenu,
        Self::Help,
        Self::Pointer,
        Self::Progress,
        Self::Wait,
        Self::Cell,
        Self::Crosshair,
        Self::Text,
        Self::VerticalText,
        Self::Alias,
        Self::Copy,
        Self::Move,
        Self::NoDrop,
        Self::NotAllowed,
        Self::Grab,
        Self::Grabbing,
        Self::AllScroll,
        Self::ColResize,
        Self::RowResize,
        Self::NResize,
        Self::EResize,
        Self::SResize,
        Self::WResize,
        Self::NeResize,
        Self::NwResize,
        Self::SeResize,
        Self::SwResize,
        Self::EwResize,
        Self::NsResize,
        Self::NeswResize,
        Self::NwseResize,
        Self::ZoomIn,
        Self::ZoomOut,
    ];

    /// The CSS / FreeDesktop name of this assignment.
    pub fn name(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::ContextMenu => "context-menu",
            Self::Help => "help",
            Self::Pointer => "pointer",
            Self::Progress => "progress",
            Self::Wait => "wait",
            Self::Cell => "cell",
            Self::Crosshair => "crosshair",
            Self::Text => "text",
            Self::VerticalText => "vertical-text",
            Self::Alias => "alias",
            Self::Copy => "copy",
            Self::Move => "move",
            Self::NoDrop => "no-drop",
            Self::NotAllowed => "not-allowed",
            Self::Grab => "grab",
            Self::Grabbing => "grabbing",
            Self::AllScroll => "all-scroll",
            Self::ColResize => "col-resize",
            Self::RowResize => "row-resize",
            Self::NResize => "n-resize",
            Self::EResize => "e-resize",
            Self::SResize => "s-resize",
            Self::WResize => "w-resize",
            Self::NeResize => "ne-resize",
            Self::NwResize => "nw-resize",
            Self::SeResize => "se-resize",
            Self::SwResize => "sw-resize",
            Self::EwResize => "ew-resize",
            Self::NsResize => "ns-resize",
            Self::NeswResize => "nesw-resize",
            Self::NwseResize => "nwse-resize",
            Self::ZoomIn => "zoom-in",
            Self::ZoomOut => "zoom-out",
        }
    }
}

impl FromStr for Assignment {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .iter()
            .copied()
            .find(|assignment| assignment.name() == s)
            .ok_or(Error::Unknown)
    }
}

#[derive(Debug, PartialEq, thiserror::Error)]
pub enum Error {
    #[error("doesn't have a matching role")]
    Unknown,

    #[error("doesn't have a matching role; try `{alternative}`")]
    UnknownTry { alternative: Assignment },
}

/// Checks a platform's role names are unique and round-trip.
#[cfg(test)]
pub(crate) fn assert_slot_names<S: Slot + std::fmt::Debug>() {
    let mut names: Vec<&str> = S::ALL.iter().map(|slot| slot.name()).collect();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), S::ALL.len(), "role names are unique");

    for &slot in S::ALL {
        assert_eq!(S::from_name(slot.name()), Some(slot), "{slot:?}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip_through_from_str_and_serde() {
        #[derive(Deserialize)]
        struct Wrapper {
            assign: Assignment,
        }

        for &assignment in Assignment::ALL {
            assert_eq!(assignment.name().parse(), Ok(assignment));

            let parsed: Wrapper = toml::from_str(&format!("assign = \"{}\"", assignment.name()))
                .expect("assignment name deserialises");
            assert_eq!(parsed.assign, assignment);
        }
    }

    #[test]
    fn displays_css_names() {
        let cases = [
            (Assignment::Default, "default"),
            (Assignment::Crosshair, "crosshair"),
            (Assignment::NsResize, "ns-resize"),
            (Assignment::NwseResize, "nwse-resize"),
            (Assignment::ZoomOut, "zoom-out"),
        ];
        for (assignment, expected) in cases {
            assert_eq!(assignment.to_string(), expected, "{assignment:?}");
        }
        for &assignment in Assignment::ALL {
            assert_eq!(assignment.to_string(), assignment.name(), "{assignment:?}");
        }
    }

    #[test]
    fn errors_name_assignments_as_written() {
        let cases = [
            (Error::Unknown, "doesn't have a matching role"),
            (
                Error::UnknownTry {
                    alternative: Assignment::Crosshair,
                },
                "doesn't have a matching role; try `crosshair`",
            ),
            (
                Error::UnknownTry {
                    alternative: Assignment::NotAllowed,
                },
                "doesn't have a matching role; try `not-allowed`",
            ),
        ];
        for (error, expected) in cases {
            assert_eq!(error.to_string(), expected, "{error:?}");
        }
    }

    #[test]
    fn unknown_names_are_rejected() {
        let cases = ["", "Default", "E-resize", "arrow"];
        for name in cases {
            assert_eq!(name.parse::<Assignment>(), Err(Error::Unknown), "{name:?}");
        }
    }
}
