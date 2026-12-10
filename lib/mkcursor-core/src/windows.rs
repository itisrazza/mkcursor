//! Windows cursor support.

use std::fmt::Display;

pub mod export;

/// Standard Windows cursors.
///
/// See also: https://learn.microsoft.com/en-us/windows/win32/menurc/about-cursors
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Assignment {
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

impl TryFrom<crate::Assignment> for Assignment {
    type Error = crate::Error;

    fn try_from(assignment: crate::Assignment) -> Result<Self, Self::Error> {
        crate::resolve(assignment)
    }
}

impl crate::Slot for Assignment {
    const ALL: &'static [Self] = Self::SCHEME_ORDER;

    fn name(self) -> &'static str {
        match self {
            Assignment::Arrow => "arrow",
            Assignment::IBeam => "ibeam",
            Assignment::Wait => "wait",
            Assignment::Cross => "cross",
            Assignment::UpArrow => "up-arrow",
            Assignment::SizeNwse => "size-nwse",
            Assignment::SizeNesw => "size-nesw",
            Assignment::SizeWe => "size-we",
            Assignment::SizeNs => "size-ns",
            Assignment::SizeAll => "size-all",
            Assignment::No => "no",
            Assignment::Hand => "hand",
            Assignment::AppStarting => "app-starting",
            Assignment::Help => "help",
            Assignment::Pen => "pen",
            Assignment::Pin => "pin",
            Assignment::Person => "person",
        }
    }

    fn sources(self) -> &'static [crate::Assignment] {
        use crate::Assignment as A;

        match self {
            Assignment::Arrow => &[A::Default],
            Assignment::IBeam => &[A::Text, A::VerticalText],
            Assignment::Wait => &[A::Wait, A::Progress],
            Assignment::Cross => &[A::Crosshair, A::Cell],
            Assignment::UpArrow => &[],
            Assignment::SizeNwse => &[A::NwseResize, A::NwResize, A::SeResize],
            Assignment::SizeNesw => &[A::NeswResize, A::NeResize, A::SwResize],
            Assignment::SizeWe => &[A::EwResize, A::ColResize, A::EResize, A::WResize],
            Assignment::SizeNs => &[A::NsResize, A::RowResize, A::NResize, A::SResize],
            Assignment::SizeAll => &[A::Move, A::AllScroll, A::Grab, A::Grabbing],
            Assignment::No => &[A::NotAllowed, A::NoDrop],
            Assignment::Hand => &[A::Pointer],
            Assignment::AppStarting => &[A::Progress, A::Wait],
            Assignment::Help => &[A::Help],
            Assignment::Pen => &[],
            Assignment::Pin => &[],
            Assignment::Person => &[],
        }
    }
}

impl Assignment {
    pub fn meaning(self) -> &'static str {
        match self {
            Assignment::Arrow => "Normal select",
            Assignment::IBeam => "Text select",
            Assignment::Wait => "Busy",
            Assignment::Cross => "Precision select",
            Assignment::UpArrow => "Alternate select",
            Assignment::SizeNwse => "Diagonal resize 1",
            Assignment::SizeNesw => "Diagonal resize 2",
            Assignment::SizeWe => "Horizontal resize",
            Assignment::SizeNs => "Vertical resize",
            Assignment::SizeAll => "Move",
            Assignment::No => "Unavailable",
            Assignment::Hand => "Link select",
            Assignment::AppStarting => "Working in background",
            Assignment::Help => "Help select",
            Assignment::Pen => "Handwriting",
            Assignment::Pin => "Location select",
            Assignment::Person => "Person select",
        }
    }

    pub fn resource(self) -> usize {
        match self {
            Assignment::Arrow => 32512,
            Assignment::IBeam => 32513,
            Assignment::Wait => 32514,
            Assignment::Cross => 32515,
            Assignment::UpArrow => 32516,
            Assignment::SizeNwse => 32642,
            Assignment::SizeNesw => 32643,
            Assignment::SizeWe => 32644,
            Assignment::SizeNs => 32645,
            Assignment::SizeAll => 32646,
            Assignment::No => 32648,
            Assignment::Hand => 32649,
            Assignment::AppStarting => 32650,
            Assignment::Help => 32651,
            Assignment::Pen => 32631,
            Assignment::Pin => 32671,
            Assignment::Person => 32672,
        }
    }
}

impl Assignment {
    /// The order of cursors in a `Control Panel\Cursors\Schemes` value.
    pub const SCHEME_ORDER: &[Assignment] = &[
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
            Assignment::Arrow => "Arrow",
            Assignment::IBeam => "IBeam",
            Assignment::Wait => "Wait",
            Assignment::Cross => "Crosshair",
            Assignment::UpArrow => "UpArrow",
            Assignment::SizeNwse => "SizeNWSE",
            Assignment::SizeNesw => "SizeNESW",
            Assignment::SizeWe => "SizeWE",
            Assignment::SizeNs => "SizeNS",
            Assignment::SizeAll => "SizeAll",
            Assignment::No => "No",
            Assignment::Hand => "Hand",
            Assignment::AppStarting => "AppStarting",
            Assignment::Help => "Help",
            Assignment::Pen => "NWPen",
            Assignment::Pin => "Pin",
            Assignment::Person => "Person",
        }
    }
}

impl Display for Assignment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.meaning())
    }
}

/// See [MSDN article](https://learn.microsoft.com/en-us/windows/win32/menurc/about-cursors#cursor-sizes).
#[derive(Debug, Clone, Copy)]
pub enum ImageSize {
    Size32,
    Size48,
    Size64,
    Size96,
    Size128,
}

impl ImageSize {
    pub fn size(self) -> usize {
        match self {
            ImageSize::Size32 => 32,
            ImageSize::Size48 => 48,
            ImageSize::Size64 => 64,
            ImageSize::Size96 => 96,
            ImageSize::Size128 => 128,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Assignment as A, Error};

    #[test]
    fn maps_web_assignments_to_windows_cursors() {
        let cases = [
            (A::Default, Ok(Assignment::Arrow)),
            (A::Pointer, Ok(Assignment::Hand)),
            (A::Progress, Ok(Assignment::AppStarting)),
            (A::Wait, Ok(Assignment::Wait)),
            (A::Text, Ok(Assignment::IBeam)),
            (A::NotAllowed, Ok(Assignment::No)),
            (A::NwseResize, Ok(Assignment::SizeNwse)),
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
            assert_eq!(Assignment::try_from(assignment), expected, "{assignment:?}");
        }
    }

    #[test]
    fn role_names_are_unique() {
        crate::assert_slot_names::<Assignment>();
    }

    #[test]
    fn scheme_order_lists_each_cursor_once() {
        let mut scheme = Assignment::SCHEME_ORDER.to_vec();
        scheme.sort();
        scheme.dedup();
        assert_eq!(scheme.len(), Assignment::SCHEME_ORDER.len());
        assert_eq!(scheme.len(), 17);
    }
}
