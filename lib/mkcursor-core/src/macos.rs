//! macOS cursor support via [MaCursor](https://writronic.com/macursor/).
//!
//! MaCursor themes (`.cursor`) are XML property lists keyed by the cursor
//! identifiers macOS uses internally. Each cursor holds PNG representations
//! at 1x and 2x, with animation frames stacked vertically.
//!
//! * [Mousecape cursor identifiers](https://github.com/alexzielenski/Mousecape/blob/master/Mousecape/mousecloak/MCDefs.m)

/// Standard macOS cursors (as assigned by MaCursor).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Assignment {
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

impl TryFrom<crate::Assignment> for Assignment {
    type Error = crate::Error;

    fn try_from(assignment: crate::Assignment) -> Result<Self, Self::Error> {
        crate::resolve(assignment)
    }
}

impl crate::Slot for Assignment {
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
            Assignment::Arrow => "arrow",
            Assignment::ArrowCtx => "arrow-ctx",
            Assignment::ArrowS => "arrow-s",
            Assignment::IBeam => "ibeam",
            Assignment::IBeamS => "ibeam-s",
            Assignment::Alias => "alias",
            Assignment::Copy => "copy",
            Assignment::Move => "move",
            Assignment::Wait => "wait",
            Assignment::Link => "link",
            Assignment::Forbidden => "forbidden",
            Assignment::Busy => "busy",
            Assignment::CopyDrag => "copy-drag",
            Assignment::Crosshair => "crosshair",
            Assignment::Crosshair2 => "crosshair-2",
            Assignment::Closed => "closed-hand",
            Assignment::Open => "open-hand",
            Assignment::Pointing => "pointing-hand",
            Assignment::ResizeW => "resize-w",
            Assignment::ResizeE => "resize-e",
            Assignment::ResizeWE => "resize-we",
            Assignment::ResizeN => "resize-n",
            Assignment::ResizeS => "resize-s",
            Assignment::ResizeNS => "resize-ns",
            Assignment::CtxMenu => "context-menu",
            Assignment::IBeamH => "ibeam-vertical",
            Assignment::WindowE => "window-e",
            Assignment::WindowEW => "window-ew",
            Assignment::WindowNE => "window-ne",
            Assignment::WindowNESW => "window-nesw",
            Assignment::WindowN => "window-n",
            Assignment::WindowNS => "window-ns",
            Assignment::WindowNW => "window-nw",
            Assignment::WindowNWSE => "window-nwse",
            Assignment::WindowSE => "window-se",
            Assignment::WindowS => "window-s",
            Assignment::WindowSW => "window-sw",
            Assignment::WindowW => "window-w",
            Assignment::Help => "help",
            Assignment::Cell => "cell",
            Assignment::ZoomIn => "zoom-in",
            Assignment::ZoomOut => "zoom-out",
            Assignment::Camera2 => "camera-2",
            Assignment::Camera => "camera",
            Assignment::CountingUp => "counting-up",
            Assignment::CountingDown => "counting-down",
            Assignment::CountingUpDown => "counting-up-down",
            Assignment::Poof => "poof",
            Assignment::ResizeSquare => "resize-square",
        }
    }

    fn sources(self) -> &'static [crate::Assignment] {
        use crate::Assignment as A;

        match self {
            Assignment::Arrow | Assignment::ArrowS => &[A::Default],
            Assignment::ArrowCtx | Assignment::CtxMenu => &[A::ContextMenu],
            Assignment::IBeam | Assignment::IBeamS => &[A::Text],
            Assignment::IBeamH => &[A::VerticalText],
            Assignment::Alias | Assignment::Link => &[A::Alias],
            Assignment::Copy | Assignment::CopyDrag => &[A::Copy],
            Assignment::Move => &[A::Move, A::AllScroll],
            Assignment::Wait => &[A::Wait, A::Progress],
            Assignment::Busy => &[A::Progress, A::Wait],
            Assignment::Forbidden => &[A::NotAllowed, A::NoDrop],
            Assignment::Crosshair | Assignment::Crosshair2 => &[A::Crosshair, A::Cell],
            Assignment::Cell => &[A::Cell, A::Crosshair],
            Assignment::Closed => &[A::Grabbing],
            Assignment::Open => &[A::Grab],
            Assignment::Pointing => &[A::Pointer],
            Assignment::Help => &[A::Help],
            Assignment::ZoomIn => &[A::ZoomIn],
            Assignment::ZoomOut => &[A::ZoomOut],
            Assignment::ResizeW => &[A::WResize, A::ColResize, A::EwResize],
            Assignment::ResizeE => &[A::EResize, A::ColResize, A::EwResize],
            Assignment::ResizeWE => &[A::ColResize, A::EwResize],
            Assignment::ResizeN => &[A::NResize, A::RowResize, A::NsResize],
            Assignment::ResizeS => &[A::SResize, A::RowResize, A::NsResize],
            Assignment::ResizeNS => &[A::RowResize, A::NsResize],
            Assignment::WindowE => &[A::EResize, A::EwResize],
            Assignment::WindowEW => &[A::EwResize, A::ColResize],
            Assignment::WindowNE => &[A::NeResize, A::NeswResize],
            Assignment::WindowNESW => &[A::NeswResize],
            Assignment::WindowN => &[A::NResize, A::NsResize],
            Assignment::WindowNS => &[A::NsResize, A::RowResize],
            Assignment::WindowNW => &[A::NwResize, A::NwseResize],
            Assignment::WindowNWSE => &[A::NwseResize],
            Assignment::WindowSE => &[A::SeResize, A::NwseResize],
            Assignment::WindowS => &[A::SResize, A::NsResize],
            Assignment::WindowSW => &[A::SwResize, A::NeswResize],
            Assignment::WindowW => &[A::WResize, A::EwResize],
            Assignment::Camera2
            | Assignment::Camera
            | Assignment::CountingUp
            | Assignment::CountingDown
            | Assignment::CountingUpDown
            | Assignment::Poof
            | Assignment::ResizeSquare => &[],
        }
    }
}

impl Assignment {
    pub fn identifier(self) -> &'static str {
        match self {
            Assignment::Arrow => "com.apple.coregraphics.Arrow",
            Assignment::ArrowCtx => "com.apple.coregraphics.ArrowCtx",
            Assignment::ArrowS => "com.apple.coregraphics.ArrowS",
            Assignment::IBeam => "com.apple.coregraphics.IBeam",
            Assignment::IBeamS => "com.apple.coregraphics.IBeamS",
            Assignment::Alias => "com.apple.coregraphics.Alias",
            Assignment::Copy => "com.apple.coregraphics.Copy",
            Assignment::Move => "com.apple.coregraphics.Move",
            Assignment::Wait => "com.apple.coregraphics.Wait",
            Assignment::Link => "com.apple.cursor.2",
            Assignment::Forbidden => "com.apple.cursor.3",
            Assignment::Busy => "com.apple.cursor.4",
            Assignment::CopyDrag => "com.apple.cursor.5",
            Assignment::Crosshair => "com.apple.cursor.7",
            Assignment::Crosshair2 => "com.apple.cursor.8",
            Assignment::Closed => "com.apple.cursor.11",
            Assignment::Open => "com.apple.cursor.12",
            Assignment::Pointing => "com.apple.cursor.13",
            Assignment::ResizeW => "com.apple.cursor.17",
            Assignment::ResizeE => "com.apple.cursor.18",
            Assignment::ResizeWE => "com.apple.cursor.19",
            Assignment::ResizeN => "com.apple.cursor.21",
            Assignment::ResizeS => "com.apple.cursor.22",
            Assignment::ResizeNS => "com.apple.cursor.23",
            Assignment::CtxMenu => "com.apple.cursor.24",
            Assignment::IBeamH => "com.apple.cursor.26",
            Assignment::WindowE => "com.apple.cursor.27",
            Assignment::WindowEW => "com.apple.cursor.28",
            Assignment::WindowNE => "com.apple.cursor.29",
            Assignment::WindowNESW => "com.apple.cursor.30",
            Assignment::WindowN => "com.apple.cursor.31",
            Assignment::WindowNS => "com.apple.cursor.32",
            Assignment::WindowNW => "com.apple.cursor.33",
            Assignment::WindowNWSE => "com.apple.cursor.34",
            Assignment::WindowSE => "com.apple.cursor.35",
            Assignment::WindowS => "com.apple.cursor.36",
            Assignment::WindowSW => "com.apple.cursor.37",
            Assignment::WindowW => "com.apple.cursor.38",
            Assignment::Help => "com.apple.cursor.40",
            Assignment::Cell => "com.apple.cursor.41",
            Assignment::ZoomIn => "com.apple.cursor.42",
            Assignment::ZoomOut => "com.apple.cursor.43",
            Assignment::Camera2 => "com.apple.cursor.9",
            Assignment::Camera => "com.apple.cursor.10",
            Assignment::CountingUp => "com.apple.cursor.14",
            Assignment::CountingDown => "com.apple.cursor.15",
            Assignment::CountingUpDown => "com.apple.cursor.16",
            Assignment::Poof => "com.apple.cursor.25",
            Assignment::ResizeSquare => "com.apple.cursor.39",
        }
    }
}

/// A MaCursor theme, ready to be written as a `.cursor` property list.
pub struct Theme {
    pub name: String,
    pub creator: String,
    pub identifier: String,
    pub cursors: Vec<(Assignment, Cursor)>,
}

/// One cursor of a [`Theme`]. Sizes and hotspots are in points.
#[derive(Debug, Clone)]
pub struct Cursor {
    pub points: (f64, f64),
    pub hotspot: (f64, f64),
    pub frame_count: usize,
    pub frame_duration_s: f64,
    /// PNG images at increasing scales, each with the frames stacked
    /// vertically.
    pub representations: Vec<Vec<u8>>,
}

impl Theme {
    pub fn to_plist(&self) -> String {
        let mut cursors: Vec<_> = self
            .cursors
            .iter()
            .map(|(slot, cursor)| (slot.identifier(), cursor_dict(cursor)))
            .collect();
        cursors.sort_by_key(|(identifier, _)| *identifier);

        let cursors = cursors
            .into_iter()
            .map(|(identifier, dict)| format!("<key>{identifier}</key>\n{dict}"))
            .collect::<String>();

        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
             <plist version=\"1.0\">\n\
             <dict>\n\
             <key>Creator</key>\n<string>{creator}</string>\n\
             <key>Cursors</key>\n<dict>\n{cursors}</dict>\n\
             <key>HiDPI</key>\n<true/>\n\
             <key>Identifier</key>\n<string>{identifier}</string>\n\
             <key>ThemeName</key>\n<string>{name}</string>\n\
             <key>ThemeVersion</key>\n<real>1</real>\n\
             <key>UUID</key>\n<string>{uuid}</string>\n\
             </dict>\n\
             </plist>\n",
            creator = escape_xml(&self.creator),
            identifier = escape_xml(&self.identifier),
            name = escape_xml(&self.name),
            uuid = stable_uuid(&self.identifier),
        )
    }
}

fn cursor_dict(cursor: &Cursor) -> String {
    let representations = cursor
        .representations
        .iter()
        .map(|png| format!("<data>{}</data>\n", base64(png)))
        .collect::<String>();

    format!(
        "<dict>\n\
         <key>FrameCount</key>\n<integer>{}</integer>\n\
         <key>FrameDuration</key>\n<real>{}</real>\n\
         <key>HotSpotX</key>\n<real>{}</real>\n\
         <key>HotSpotY</key>\n<real>{}</real>\n\
         <key>PointsHigh</key>\n<real>{}</real>\n\
         <key>PointsWide</key>\n<real>{}</real>\n\
         <key>Representations</key>\n<array>\n{representations}</array>\n\
         </dict>\n",
        cursor.frame_count,
        cursor.frame_duration_s,
        cursor.hotspot.0,
        cursor.hotspot.1,
        cursor.points.1,
        cursor.points.0,
    )
}

fn escape_xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn base64(data: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

    data.chunks(3)
        .flat_map(|chunk| {
            let bytes = [
                chunk[0],
                *chunk.get(1).unwrap_or(&0),
                *chunk.get(2).unwrap_or(&0),
            ];
            let bits = u32::from_be_bytes([0, bytes[0], bytes[1], bytes[2]]);
            (0..4).map(move |index| {
                if index > chunk.len() {
                    '='
                } else {
                    ALPHABET[(bits >> (18 - 6 * index) & 0x3f) as usize] as char
                }
            })
        })
        .collect()
}

/// A UUID derived from the theme identifier, so rebuilding a theme replaces
/// the installed one instead of adding a duplicate.
fn stable_uuid(seed: &str) -> String {
    let fnv1a = |basis: u64| {
        seed.bytes().fold(basis, |hash, byte| {
            (hash ^ byte as u64).wrapping_mul(0x100_0000_01b3)
        })
    };
    let high = fnv1a(0xcbf2_9ce4_8422_2325);
    let low = fnv1a(0x8422_2325_cbf2_9ce4);

    // Mark it as a version 4, RFC 4122 variant UUID.
    let high = (high & !0xf000) | 0x4000;
    let low = (low & !(0xc << 60)) | (0x8 << 60);

    format!(
        "{:08X}-{:04X}-{:04X}-{:04X}-{:012X}",
        high >> 32,
        (high >> 16) & 0xffff,
        high & 0xffff,
        low >> 48,
        low & 0xffff_ffff_ffff
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Assignment as A, Error, Slot};

    #[test]
    fn maps_web_assignments_to_macos_cursors() {
        let cases = [
            (A::Default, Ok(Assignment::Arrow)),
            (A::Pointer, Ok(Assignment::Pointing)),
            (A::Progress, Ok(Assignment::Busy)),
            (A::Wait, Ok(Assignment::Wait)),
            (A::NotAllowed, Ok(Assignment::Forbidden)),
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
            assert_eq!(Assignment::try_from(assignment), expected, "{assignment:?}");
        }
    }

    #[test]
    fn role_names_are_unique() {
        crate::assert_slot_names::<Assignment>();
    }

    #[test]
    fn identifiers_are_unique() {
        let mut identifiers: Vec<&str> = Assignment::ALL
            .iter()
            .map(|slot| slot.identifier())
            .collect();
        identifiers.sort();
        identifiers.dedup();
        assert_eq!(identifiers.len(), Assignment::ALL.len());
    }

    #[test]
    fn base64_matches_rfc_4648_vectors() {
        let cases = [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ];
        for (input, expected) in cases {
            assert_eq!(base64(input.as_bytes()), expected, "{input:?}");
        }
    }

    #[test]
    fn uuid_is_stable_and_well_formed() {
        let uuid = stable_uuid("Razza Cursors");
        assert_eq!(uuid, stable_uuid("Razza Cursors"));
        assert_ne!(uuid, stable_uuid("Other"));

        let groups: Vec<usize> = uuid.split('-').map(str::len).collect();
        assert_eq!(groups, [8, 4, 4, 4, 12]);
        assert_eq!(&uuid[14..15], "4");
        assert!(matches!(&uuid[19..20], "8" | "9" | "A" | "B"));
    }

    #[test]
    fn plist_escapes_metadata() {
        let theme = Theme {
            name: "A & B <C>".into(),
            creator: "Me".into(),
            identifier: "ab".into(),
            cursors: vec![],
        };
        assert!(
            theme
                .to_plist()
                .contains("<string>A &amp; B &lt;C&gt;</string>")
        );
    }
}
