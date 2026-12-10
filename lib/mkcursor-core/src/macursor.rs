//! macOS cursor support via [MaCursor](https://writronic.com/macursor/).
//!
//! MaCursor themes (`.cursor`) are XML property lists keyed by the cursor
//! identifiers macOS uses internally. Each cursor holds PNG representations
//! at 1x and 2x, with animation frames stacked vertically.
//!
//! * [Mousecape cursor identifiers](https://github.com/alexzielenski/Mousecape/blob/master/Mousecape/mousecloak/MCDefs.m)

pub mod decode;
pub mod encode;

/// Standard macOS cursors (as assigned by MaCursor).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Arrow,
    ArrowCtx,
    ArrowS,
    IBeam,
    IBeamS,
    Alias,
    Copy,
    Move,
    Wait,
    Link,
    Forbidden,
    Busy,
    CopyDrag,
    Crosshair,
    Crosshair2,
    Closed,
    Open,
    Pointing,
    ResizeW,
    ResizeE,
    ResizeWE,
    ResizeN,
    ResizeS,
    ResizeNS,
    CtxMenu,
    IBeamH,
    WindowE,
    WindowEW,
    WindowNE,
    WindowNESW,
    WindowN,
    WindowNS,
    WindowNW,
    WindowNWSE,
    WindowSE,
    WindowS,
    WindowSW,
    WindowW,
    Help,
    Cell,
    ZoomIn,
    ZoomOut,
    Camera2,
    Camera,
    CountingUp,
    CountingDown,
    CountingUpDown,
    Poof,
    ResizeSquare,
}

impl TryFrom<crate::Assignment> for Role {
    type Error = crate::Error;

    fn try_from(assignment: crate::Assignment) -> Result<Self, Self::Error> {
        crate::resolve(assignment)
    }
}

impl crate::Slot for Role {
    const ALL: &'static [Self] = &[
        Self::Arrow,
        Self::ArrowCtx,
        Self::ArrowS,
        Self::IBeam,
        Self::IBeamS,
        Self::Alias,
        Self::Copy,
        Self::Move,
        Self::Wait,
        Self::Link,
        Self::Forbidden,
        Self::Busy,
        Self::CopyDrag,
        Self::Crosshair,
        Self::Crosshair2,
        Self::Closed,
        Self::Open,
        Self::Pointing,
        Self::ResizeW,
        Self::ResizeE,
        Self::ResizeWE,
        Self::ResizeN,
        Self::ResizeS,
        Self::ResizeNS,
        Self::CtxMenu,
        Self::IBeamH,
        Self::WindowE,
        Self::WindowEW,
        Self::WindowNE,
        Self::WindowNESW,
        Self::WindowN,
        Self::WindowNS,
        Self::WindowNW,
        Self::WindowNWSE,
        Self::WindowSE,
        Self::WindowS,
        Self::WindowSW,
        Self::WindowW,
        Self::Help,
        Self::Cell,
        Self::ZoomIn,
        Self::ZoomOut,
        Self::Camera2,
        Self::Camera,
        Self::CountingUp,
        Self::CountingDown,
        Self::CountingUpDown,
        Self::Poof,
        Self::ResizeSquare,
    ];

    fn name(self) -> &'static str {
        match self {
            Role::Arrow => "arrow",
            Role::ArrowCtx => "arrow-ctx",
            Role::ArrowS => "arrow-s",
            Role::IBeam => "ibeam",
            Role::IBeamS => "ibeam-s",
            Role::Alias => "alias",
            Role::Copy => "copy",
            Role::Move => "move",
            Role::Wait => "wait",
            Role::Link => "link",
            Role::Forbidden => "forbidden",
            Role::Busy => "busy",
            Role::CopyDrag => "copy-drag",
            Role::Crosshair => "crosshair",
            Role::Crosshair2 => "crosshair-2",
            Role::Closed => "closed-hand",
            Role::Open => "open-hand",
            Role::Pointing => "pointing-hand",
            Role::ResizeW => "resize-w",
            Role::ResizeE => "resize-e",
            Role::ResizeWE => "resize-we",
            Role::ResizeN => "resize-n",
            Role::ResizeS => "resize-s",
            Role::ResizeNS => "resize-ns",
            Role::CtxMenu => "context-menu",
            Role::IBeamH => "ibeam-vertical",
            Role::WindowE => "window-e",
            Role::WindowEW => "window-ew",
            Role::WindowNE => "window-ne",
            Role::WindowNESW => "window-nesw",
            Role::WindowN => "window-n",
            Role::WindowNS => "window-ns",
            Role::WindowNW => "window-nw",
            Role::WindowNWSE => "window-nwse",
            Role::WindowSE => "window-se",
            Role::WindowS => "window-s",
            Role::WindowSW => "window-sw",
            Role::WindowW => "window-w",
            Role::Help => "help",
            Role::Cell => "cell",
            Role::ZoomIn => "zoom-in",
            Role::ZoomOut => "zoom-out",
            Role::Camera2 => "camera-2",
            Role::Camera => "camera",
            Role::CountingUp => "counting-up",
            Role::CountingDown => "counting-down",
            Role::CountingUpDown => "counting-up-down",
            Role::Poof => "poof",
            Role::ResizeSquare => "resize-square",
        }
    }

    fn sources(self) -> &'static [crate::Assignment] {
        use crate::Assignment as A;

        match self {
            Role::Arrow | Role::ArrowS => &[A::Default],
            Role::ArrowCtx | Role::CtxMenu => &[A::ContextMenu],
            Role::IBeam | Role::IBeamS => &[A::Text],
            Role::IBeamH => &[A::VerticalText],
            Role::Alias | Role::Link => &[A::Alias],
            Role::Copy | Role::CopyDrag => &[A::Copy],
            Role::Move => &[A::Move, A::AllScroll],
            Role::Wait => &[A::Wait, A::Progress],
            Role::Busy => &[A::Progress, A::Wait],
            Role::Forbidden => &[A::NotAllowed, A::NoDrop],
            Role::Crosshair | Role::Crosshair2 => &[A::Crosshair, A::Cell],
            Role::Cell => &[A::Cell, A::Crosshair],
            Role::Closed => &[A::Grabbing],
            Role::Open => &[A::Grab],
            Role::Pointing => &[A::Pointer],
            Role::Help => &[A::Help],
            Role::ZoomIn => &[A::ZoomIn],
            Role::ZoomOut => &[A::ZoomOut],
            Role::ResizeW => &[A::WResize, A::ColResize, A::EwResize],
            Role::ResizeE => &[A::EResize, A::ColResize, A::EwResize],
            Role::ResizeWE => &[A::ColResize, A::EwResize],
            Role::ResizeN => &[A::NResize, A::RowResize, A::NsResize],
            Role::ResizeS => &[A::SResize, A::RowResize, A::NsResize],
            Role::ResizeNS => &[A::RowResize, A::NsResize],
            Role::WindowE => &[A::EResize, A::EwResize],
            Role::WindowEW => &[A::EwResize, A::ColResize],
            Role::WindowNE => &[A::NeResize, A::NeswResize],
            Role::WindowNESW => &[A::NeswResize],
            Role::WindowN => &[A::NResize, A::NsResize],
            Role::WindowNS => &[A::NsResize, A::RowResize],
            Role::WindowNW => &[A::NwResize, A::NwseResize],
            Role::WindowNWSE => &[A::NwseResize],
            Role::WindowSE => &[A::SeResize, A::NwseResize],
            Role::WindowS => &[A::SResize, A::NsResize],
            Role::WindowSW => &[A::SwResize, A::NeswResize],
            Role::WindowW => &[A::WResize, A::EwResize],
            Role::Camera2
            | Role::Camera
            | Role::CountingUp
            | Role::CountingDown
            | Role::CountingUpDown
            | Role::Poof
            | Role::ResizeSquare => &[],
        }
    }
}

impl Role {
    pub fn identifier(self) -> &'static str {
        match self {
            Role::Arrow => "com.apple.coregraphics.Arrow",
            Role::ArrowCtx => "com.apple.coregraphics.ArrowCtx",
            Role::ArrowS => "com.apple.coregraphics.ArrowS",
            Role::IBeam => "com.apple.coregraphics.IBeam",
            Role::IBeamS => "com.apple.coregraphics.IBeamS",
            Role::Alias => "com.apple.coregraphics.Alias",
            Role::Copy => "com.apple.coregraphics.Copy",
            Role::Move => "com.apple.coregraphics.Move",
            Role::Wait => "com.apple.coregraphics.Wait",
            Role::Link => "com.apple.cursor.2",
            Role::Forbidden => "com.apple.cursor.3",
            Role::Busy => "com.apple.cursor.4",
            Role::CopyDrag => "com.apple.cursor.5",
            Role::Crosshair => "com.apple.cursor.7",
            Role::Crosshair2 => "com.apple.cursor.8",
            Role::Closed => "com.apple.cursor.11",
            Role::Open => "com.apple.cursor.12",
            Role::Pointing => "com.apple.cursor.13",
            Role::ResizeW => "com.apple.cursor.17",
            Role::ResizeE => "com.apple.cursor.18",
            Role::ResizeWE => "com.apple.cursor.19",
            Role::ResizeN => "com.apple.cursor.21",
            Role::ResizeS => "com.apple.cursor.22",
            Role::ResizeNS => "com.apple.cursor.23",
            Role::CtxMenu => "com.apple.cursor.24",
            Role::IBeamH => "com.apple.cursor.26",
            Role::WindowE => "com.apple.cursor.27",
            Role::WindowEW => "com.apple.cursor.28",
            Role::WindowNE => "com.apple.cursor.29",
            Role::WindowNESW => "com.apple.cursor.30",
            Role::WindowN => "com.apple.cursor.31",
            Role::WindowNS => "com.apple.cursor.32",
            Role::WindowNW => "com.apple.cursor.33",
            Role::WindowNWSE => "com.apple.cursor.34",
            Role::WindowSE => "com.apple.cursor.35",
            Role::WindowS => "com.apple.cursor.36",
            Role::WindowSW => "com.apple.cursor.37",
            Role::WindowW => "com.apple.cursor.38",
            Role::Help => "com.apple.cursor.40",
            Role::Cell => "com.apple.cursor.41",
            Role::ZoomIn => "com.apple.cursor.42",
            Role::ZoomOut => "com.apple.cursor.43",
            Role::Camera2 => "com.apple.cursor.9",
            Role::Camera => "com.apple.cursor.10",
            Role::CountingUp => "com.apple.cursor.14",
            Role::CountingDown => "com.apple.cursor.15",
            Role::CountingUpDown => "com.apple.cursor.16",
            Role::Poof => "com.apple.cursor.25",
            Role::ResizeSquare => "com.apple.cursor.39",
        }
    }
}

/// A MaCursor theme, as stored in a `.cursor` property list.
#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    pub name: String,
    pub creator: String,
    pub identifier: String,
    pub cursors: Vec<(Role, Cursor)>,
}

/// One cursor of a [`Theme`]. Sizes and hotspots are in points.
#[derive(Debug, Clone, PartialEq)]
pub struct Cursor {
    pub points: (f64, f64),
    pub hotspot: (f64, f64),
    pub frame_count: usize,
    pub frame_duration_s: f64,
    /// PNG images at increasing scales, each with the frames stacked
    /// vertically.
    pub representations: Vec<Vec<u8>>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Assignment as A, Error, Slot};

    #[test]
    fn maps_web_assignments_to_macos_cursors() {
        let cases = [
            (A::Default, Ok(Role::Arrow)),
            (A::Pointer, Ok(Role::Pointing)),
            (A::Progress, Ok(Role::Busy)),
            (A::Wait, Ok(Role::Wait)),
            (A::NotAllowed, Ok(Role::Forbidden)),
            (
                A::NoDrop,
                Err(Error::UnknownTry {
                    alternative: A::NotAllowed,
                }),
            ),
            (
                A::AllScroll,
                Err(Error::UnknownTry {
                    alternative: A::Move,
                }),
            ),
        ];

        for (assignment, expected) in cases {
            assert_eq!(Role::try_from(assignment), expected, "{assignment:?}");
        }
    }

    #[test]
    fn role_names_are_unique() {
        crate::assert_slot_names::<Role>();
    }

    #[test]
    fn identifiers_are_unique() {
        let mut identifiers: Vec<&str> = Role::ALL.iter().map(|slot| slot.identifier()).collect();
        identifiers.sort();
        identifiers.dedup();
        assert_eq!(identifiers.len(), Role::ALL.len());
    }
}
