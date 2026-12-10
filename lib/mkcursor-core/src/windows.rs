//! Windows cursor support.

use std::fmt::Display;

use crate::Frame;

pub mod decode;
pub mod encode;

/// An animated cursor as stored in an `.ani` file.
#[derive(Debug, Clone, PartialEq)]
pub struct Animation {
    /// The `INAM` entry of the `INFO` list.
    pub title: String,
    /// The `IART` entry of the `INFO` list.
    pub author: String,
    /// One set of sizes per step, each lasting its first frame's duration.
    pub steps: Vec<Vec<Frame>>,
}

/// Standard Windows cursors.
///
/// See also: <https://learn.microsoft.com/en-us/windows/win32/menurc/about-cursors>
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    Arrow,
    IBeam,
    Wait,
    Cross,
    UpArrow,
    SizeNwse,
    SizeNesw,
    SizeWe,
    SizeNs,
    SizeAll,
    No,
    Hand,
    AppStarting,
    Help,
    Pen,
    Pin,
    Person,
}

impl TryFrom<crate::Assignment> for Role {
    type Error = crate::Error;

    fn try_from(assignment: crate::Assignment) -> Result<Self, Self::Error> {
        crate::resolve(assignment)
    }
}

impl crate::Slot for Role {
    const ALL: &'static [Self] = Self::SCHEME_ORDER;

    fn name(self) -> &'static str {
        match self {
            Role::Arrow => "arrow",
            Role::IBeam => "ibeam",
            Role::Wait => "wait",
            Role::Cross => "cross",
            Role::UpArrow => "up-arrow",
            Role::SizeNwse => "size-nwse",
            Role::SizeNesw => "size-nesw",
            Role::SizeWe => "size-we",
            Role::SizeNs => "size-ns",
            Role::SizeAll => "size-all",
            Role::No => "no",
            Role::Hand => "hand",
            Role::AppStarting => "app-starting",
            Role::Help => "help",
            Role::Pen => "pen",
            Role::Pin => "pin",
            Role::Person => "person",
        }
    }

    fn sources(self) -> &'static [crate::Assignment] {
        use crate::Assignment as A;

        match self {
            Role::Arrow => &[A::Default],
            Role::IBeam => &[A::Text, A::VerticalText],
            Role::Wait => &[A::Wait, A::Progress],
            Role::Cross => &[A::Crosshair, A::Cell],
            Role::UpArrow => &[],
            Role::SizeNwse => &[A::NwseResize, A::NwResize, A::SeResize],
            Role::SizeNesw => &[A::NeswResize, A::NeResize, A::SwResize],
            Role::SizeWe => &[A::EwResize, A::ColResize, A::EResize, A::WResize],
            Role::SizeNs => &[A::NsResize, A::RowResize, A::NResize, A::SResize],
            Role::SizeAll => &[A::Move, A::AllScroll, A::Grab, A::Grabbing],
            Role::No => &[A::NotAllowed, A::NoDrop],
            Role::Hand => &[A::Pointer],
            Role::AppStarting => &[A::Progress, A::Wait],
            Role::Help => &[A::Help],
            Role::Pen => &[],
            Role::Pin => &[],
            Role::Person => &[],
        }
    }
}

impl Role {
    pub fn meaning(self) -> &'static str {
        match self {
            Role::Arrow => "Normal select",
            Role::IBeam => "Text select",
            Role::Wait => "Busy",
            Role::Cross => "Precision select",
            Role::UpArrow => "Alternate select",
            Role::SizeNwse => "Diagonal resize 1",
            Role::SizeNesw => "Diagonal resize 2",
            Role::SizeWe => "Horizontal resize",
            Role::SizeNs => "Vertical resize",
            Role::SizeAll => "Move",
            Role::No => "Unavailable",
            Role::Hand => "Link select",
            Role::AppStarting => "Working in background",
            Role::Help => "Help select",
            Role::Pen => "Handwriting",
            Role::Pin => "Location select",
            Role::Person => "Person select",
        }
    }

    pub fn resource(self) -> usize {
        match self {
            Role::Arrow => 32512,
            Role::IBeam => 32513,
            Role::Wait => 32514,
            Role::Cross => 32515,
            Role::UpArrow => 32516,
            Role::SizeNwse => 32642,
            Role::SizeNesw => 32643,
            Role::SizeWe => 32644,
            Role::SizeNs => 32645,
            Role::SizeAll => 32646,
            Role::No => 32648,
            Role::Hand => 32649,
            Role::AppStarting => 32650,
            Role::Help => 32651,
            Role::Pen => 32631,
            Role::Pin => 32671,
            Role::Person => 32672,
        }
    }
}

impl Role {
    /// The order of cursors in a `Control Panel\Cursors\Schemes` value.
    pub const SCHEME_ORDER: &[Role] = &[
        Self::Arrow,
        Self::Help,
        Self::AppStarting,
        Self::Wait,
        Self::Cross,
        Self::IBeam,
        Self::Pen,
        Self::No,
        Self::SizeNs,
        Self::SizeWe,
        Self::SizeNwse,
        Self::SizeNesw,
        Self::SizeAll,
        Self::UpArrow,
        Self::Hand,
        Self::Pin,
        Self::Person,
    ];

    /// The value name under `HKCU\Control Panel\Cursors`.
    pub fn registry_name(self) -> &'static str {
        match self {
            Role::Arrow => "Arrow",
            Role::IBeam => "IBeam",
            Role::Wait => "Wait",
            Role::Cross => "Crosshair",
            Role::UpArrow => "UpArrow",
            Role::SizeNwse => "SizeNWSE",
            Role::SizeNesw => "SizeNESW",
            Role::SizeWe => "SizeWE",
            Role::SizeNs => "SizeNS",
            Role::SizeAll => "SizeAll",
            Role::No => "No",
            Role::Hand => "Hand",
            Role::AppStarting => "AppStarting",
            Role::Help => "Help",
            Role::Pen => "NWPen",
            Role::Pin => "Pin",
            Role::Person => "Person",
        }
    }
}

impl Display for Role {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.meaning())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Assignment as A, Error};

    #[test]
    fn maps_web_assignments_to_windows_cursors() {
        let cases = [
            (A::Default, Ok(Role::Arrow)),
            (A::Pointer, Ok(Role::Hand)),
            (A::Progress, Ok(Role::AppStarting)),
            (A::Wait, Ok(Role::Wait)),
            (A::Text, Ok(Role::IBeam)),
            (A::NotAllowed, Ok(Role::No)),
            (A::NwseResize, Ok(Role::SizeNwse)),
            (
                A::Cell,
                Err(Error::UnknownTry {
                    alternative: A::Crosshair,
                }),
            ),
            (
                A::VerticalText,
                Err(Error::UnknownTry {
                    alternative: A::Text,
                }),
            ),
            (
                A::NoDrop,
                Err(Error::UnknownTry {
                    alternative: A::NotAllowed,
                }),
            ),
            (
                A::Grab,
                Err(Error::UnknownTry {
                    alternative: A::Move,
                }),
            ),
            (
                A::NResize,
                Err(Error::UnknownTry {
                    alternative: A::NsResize,
                }),
            ),
            (A::ContextMenu, Err(Error::Unknown)),
            (A::ZoomIn, Err(Error::Unknown)),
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
    fn scheme_order_lists_each_cursor_once() {
        let mut scheme = Role::SCHEME_ORDER.to_vec();
        scheme.sort();
        scheme.dedup();
        assert_eq!(scheme.len(), Role::SCHEME_ORDER.len());
        assert_eq!(scheme.len(), 17);
    }
}
