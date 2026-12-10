//! Windows cursor support.

use std::fmt::Display;

use crate::{Bitmap, Frame};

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
    pub steps: Vec<Vec<CursorFrame>>,
}

/// One size of a cursor in a `.cur` file.
#[derive(Debug, Clone, PartialEq)]
pub struct CursorFrame {
    pub image: Image,
    pub hotspot: (u32, u32),
    pub duration_ms: u32,
}

/// An image in a `.cur` file. Windows Vista and later also read PNGs, which
/// are kept encoded so this crate needs no image library.
#[derive(Debug, Clone, PartialEq)]
pub enum Image {
    Bitmap(Bitmap),
    Png(Vec<u8>),
}

impl Image {
    /// The image's width and height; for a PNG, as its header gives them.
    pub fn size(&self) -> Option<(u32, u32)> {
        match self {
            Image::Bitmap(bitmap) => Some((bitmap.width, bitmap.height)),
            Image::Png(png) => png_size(png),
        }
    }
}

impl From<Frame> for CursorFrame {
    fn from(frame: Frame) -> Self {
        Self {
            image: Image::Bitmap(frame.bitmap),
            hotspot: frame.hotspot,
            duration_ms: frame.duration_ms,
        }
    }
}

pub(crate) const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// The size in a PNG's `IHDR` chunk, which always comes first.
fn png_size(png: &[u8]) -> Option<(u32, u32)> {
    let header = png.get(..24)?;
    let field = |offset: usize| {
        u32::from_be_bytes(header[offset..offset + 4].try_into().expect("four bytes"))
    };
    (header.starts_with(PNG_SIGNATURE) && &header[12..16] == b"IHDR")
        .then(|| (field(16), field(20)))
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
    fn reads_sizes_from_png_headers() {
        let header = |width: u32, height: u32| {
            [PNG_SIGNATURE, &[0, 0, 0, 13], b"IHDR"]
                .concat()
                .into_iter()
                .chain(width.to_be_bytes())
                .chain(height.to_be_bytes())
                .collect::<Vec<u8>>()
        };
        let mut not_ihdr = header(1, 1);
        not_ihdr[12] = b'X';

        let cases = [
            ("PNG", Image::Png(header(256, 128)), Some((256, 128))),
            (
                "bitmap",
                Image::Bitmap(Bitmap {
                    width: 3,
                    height: 2,
                    rgba: vec![0; 24],
                }),
                Some((3, 2)),
            ),
            ("truncated", Image::Png(header(1, 1)[..20].to_vec()), None),
            ("not a PNG", Image::Png(vec![0; 24]), None),
            ("first chunk isn't IHDR", Image::Png(not_ihdr), None),
        ];
        for (description, image, expected) in cases {
            assert_eq!(image.size(), expected, "{description}");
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
