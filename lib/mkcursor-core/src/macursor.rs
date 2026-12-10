//! macOS cursor support via [MaCursor](https://writronic.com/macursor/).
//!
//! MaCursor themes (`.cursor`) are XML property lists keyed by the cursor
//! identifiers macOS uses internally. Each cursor holds PNG representations
//! at 1x and 2x, with animation frames stacked vertically.
//!
//! * [Mousecape cursor identifiers](https://github.com/alexzielenski/Mousecape/blob/master/Mousecape/mousecloak/MCDefs.m)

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

/// A MaCursor theme, ready to be written as a `.cursor` property list.
pub struct Theme {
    pub name: String,
    pub creator: String,
    pub identifier: String,
    pub cursors: Vec<(Role, Cursor)>,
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
