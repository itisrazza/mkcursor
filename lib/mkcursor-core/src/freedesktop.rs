//! FreeDesktop standard cursor support.
//!
//! FreeDesktop (formerly known as XDG) manages standards for desktop
//! environments commonly used on *nix systems.
//!
//! This provides cursors for operating systems based on Linux, *BSD and
//! friends; typically running on either X11 or Wayland; including desktop
//! environments such as GNOME, KDE or XFCE.
//!
//! The standard cursor names match [`crate::Assignment::name`]. Toolkits still
//! ask for legacy X11 names too, so each cursor is also written under its
//! [`aliases`].
//!
//! * [FreeDesktop: Cursor conventions specification](https://www.freedesktop.org/specifications/cursor-spec/)
//! * [Xcursor(3)](https://www.x.org/releases/current/doc/man/man3/Xcursor.3.xhtml)
//! * [Bibata cursor theme X11 names and aliases](https://github.com/ful1e5/Bibata_Cursor/blob/main/configs/normal/x.build.toml)

use crate::{Assignment, Frame};

/// A FreeDesktop cursor role: a standard (CSS) name, or an X11 cursor with
/// no standard equivalent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cursor {
    Standard(Assignment),
    XCursor,
    CenterPtr,
    RightPtr,
    Pencil,
    ColorPicker,
    DotBox,
    DndAsk,
    PointerMove,
    UpArrow,
    DownArrow,
    LeftArrow,
    RightArrow,
    TopTee,
    BottomTee,
    LeftTee,
    RightTee,
    UlAngle,
    UrAngle,
    LlAngle,
    LrAngle,
}

impl TryFrom<Assignment> for Cursor {
    type Error = crate::Error;

    fn try_from(assignment: Assignment) -> Result<Self, Self::Error> {
        crate::resolve(assignment)
    }
}

impl crate::Slot for Cursor {
    const ALL: &'static [Self] = &[
        Self::Standard(Assignment::Default),
        Self::Standard(Assignment::ContextMenu),
        Self::Standard(Assignment::Help),
        Self::Standard(Assignment::Pointer),
        Self::Standard(Assignment::Progress),
        Self::Standard(Assignment::Wait),
        Self::Standard(Assignment::Cell),
        Self::Standard(Assignment::Crosshair),
        Self::Standard(Assignment::Text),
        Self::Standard(Assignment::VerticalText),
        Self::Standard(Assignment::Alias),
        Self::Standard(Assignment::Copy),
        Self::Standard(Assignment::Move),
        Self::Standard(Assignment::NoDrop),
        Self::Standard(Assignment::NotAllowed),
        Self::Standard(Assignment::Grab),
        Self::Standard(Assignment::Grabbing),
        Self::Standard(Assignment::AllScroll),
        Self::Standard(Assignment::ColResize),
        Self::Standard(Assignment::RowResize),
        Self::Standard(Assignment::NResize),
        Self::Standard(Assignment::EResize),
        Self::Standard(Assignment::SResize),
        Self::Standard(Assignment::WResize),
        Self::Standard(Assignment::NeResize),
        Self::Standard(Assignment::NwResize),
        Self::Standard(Assignment::SeResize),
        Self::Standard(Assignment::SwResize),
        Self::Standard(Assignment::EwResize),
        Self::Standard(Assignment::NsResize),
        Self::Standard(Assignment::NeswResize),
        Self::Standard(Assignment::NwseResize),
        Self::Standard(Assignment::ZoomIn),
        Self::Standard(Assignment::ZoomOut),
        Self::XCursor,
        Self::CenterPtr,
        Self::RightPtr,
        Self::Pencil,
        Self::ColorPicker,
        Self::DotBox,
        Self::DndAsk,
        Self::PointerMove,
        Self::UpArrow,
        Self::DownArrow,
        Self::LeftArrow,
        Self::RightArrow,
        Self::TopTee,
        Self::BottomTee,
        Self::LeftTee,
        Self::RightTee,
        Self::UlAngle,
        Self::UrAngle,
        Self::LlAngle,
        Self::LrAngle,
    ];

    fn name(self) -> &'static str {
        match self {
            Cursor::Standard(assignment) => assignment.name(),
            Cursor::XCursor => "x-cursor",
            Cursor::CenterPtr => "center-ptr",
            Cursor::RightPtr => "right-ptr",
            Cursor::Pencil => "pencil",
            Cursor::ColorPicker => "color-picker",
            Cursor::DotBox => "dotbox",
            Cursor::DndAsk => "dnd-ask",
            Cursor::PointerMove => "pointer-move",
            Cursor::UpArrow => "up-arrow",
            Cursor::DownArrow => "down-arrow",
            Cursor::LeftArrow => "left-arrow",
            Cursor::RightArrow => "right-arrow",
            Cursor::TopTee => "top-tee",
            Cursor::BottomTee => "bottom-tee",
            Cursor::LeftTee => "left-tee",
            Cursor::RightTee => "right-tee",
            Cursor::UlAngle => "ul-angle",
            Cursor::UrAngle => "ur-angle",
            Cursor::LlAngle => "ll-angle",
            Cursor::LrAngle => "lr-angle",
        }
    }

    /// Standard cursors fall back on related ones, so applications asking
    /// for them still get something from this theme.
    fn sources(self) -> &'static [Assignment] {
        use Assignment as A;

        match self {
            Cursor::Standard(A::Default) => &[A::Default],
            Cursor::Standard(A::ContextMenu) => &[A::ContextMenu],
            Cursor::Standard(A::Help) => &[A::Help],
            Cursor::Standard(A::Pointer) => &[A::Pointer],
            Cursor::Standard(A::Progress) => &[A::Progress, A::Wait],
            Cursor::Standard(A::Wait) => &[A::Wait, A::Progress],
            Cursor::Standard(A::Cell) => &[A::Cell, A::Crosshair],
            Cursor::Standard(A::Crosshair) => &[A::Crosshair],
            Cursor::Standard(A::Text) => &[A::Text],
            Cursor::Standard(A::VerticalText) => &[A::VerticalText, A::Text],
            Cursor::Standard(A::Alias) => &[A::Alias],
            Cursor::Standard(A::Copy) => &[A::Copy],
            Cursor::Standard(A::Move) => &[A::Move, A::AllScroll],
            Cursor::Standard(A::NoDrop) => &[A::NoDrop, A::NotAllowed],
            Cursor::Standard(A::NotAllowed) => &[A::NotAllowed, A::NoDrop],
            Cursor::Standard(A::Grab) => &[A::Grab],
            Cursor::Standard(A::Grabbing) => &[A::Grabbing],
            Cursor::Standard(A::AllScroll) => &[A::AllScroll, A::Move],
            Cursor::Standard(A::ColResize) => &[A::ColResize, A::EwResize],
            Cursor::Standard(A::RowResize) => &[A::RowResize, A::NsResize],
            Cursor::Standard(A::NResize) => &[A::NResize, A::NsResize, A::RowResize],
            Cursor::Standard(A::EResize) => &[A::EResize, A::EwResize, A::ColResize],
            Cursor::Standard(A::SResize) => &[A::SResize, A::NsResize, A::RowResize],
            Cursor::Standard(A::WResize) => &[A::WResize, A::EwResize, A::ColResize],
            Cursor::Standard(A::NeResize) => &[A::NeResize, A::NeswResize],
            Cursor::Standard(A::NwResize) => &[A::NwResize, A::NwseResize],
            Cursor::Standard(A::SeResize) => &[A::SeResize, A::NwseResize],
            Cursor::Standard(A::SwResize) => &[A::SwResize, A::NeswResize],
            Cursor::Standard(A::EwResize) => &[A::EwResize, A::ColResize],
            Cursor::Standard(A::NsResize) => &[A::NsResize, A::RowResize],
            Cursor::Standard(A::NeswResize) => &[A::NeswResize],
            Cursor::Standard(A::NwseResize) => &[A::NwseResize],
            Cursor::Standard(A::ZoomIn) => &[A::ZoomIn],
            Cursor::Standard(A::ZoomOut) => &[A::ZoomOut],
            _ => &[],
        }
    }
}

impl Cursor {
    /// The file names this cursor is written as: its main name, then
    /// aliases.
    pub fn file_names(self) -> Vec<&'static str> {
        match self {
            Cursor::Standard(assignment) => std::iter::once(assignment.name())
                .chain(aliases(assignment).iter().copied())
                .collect(),
            _ => self.x11_names().to_vec(),
        }
    }

    fn x11_names(self) -> &'static [&'static str] {
        match self {
            Cursor::Standard(_) => &[],
            Cursor::XCursor => &["X_cursor", "x-cursor", "pirate"],
            Cursor::CenterPtr => &["center_ptr"],
            Cursor::RightPtr => &["right_ptr", "draft_large", "draft_small"],
            Cursor::Pencil => &["pencil", "draft"],
            Cursor::ColorPicker => &["tcross", "color-picker"],
            Cursor::DotBox => &["dotbox", "dot_box_mask", "draped_box", "icon", "target"],
            Cursor::DndAsk => &["dnd-ask"],
            Cursor::PointerMove => &["pointer-move"],
            Cursor::UpArrow => &["sb_up_arrow", "up-arrow"],
            Cursor::DownArrow => &["sb_down_arrow", "down-arrow"],
            Cursor::LeftArrow => &["sb_left_arrow", "left-arrow"],
            Cursor::RightArrow => &["sb_right_arrow", "right-arrow"],
            Cursor::TopTee => &["top_tee"],
            Cursor::BottomTee => &["bottom_tee"],
            Cursor::LeftTee => &["left_tee"],
            Cursor::RightTee => &["right_tee"],
            Cursor::UlAngle => &["ul_angle"],
            Cursor::UrAngle => &["ur_angle"],
            Cursor::LlAngle => &["ll_angle"],
            Cursor::LrAngle => &["lr_angle"],
        }
    }
}

/// Legacy X11 cursor names, including the hashes Qt and GTK look up, that
/// should resolve to the same cursor as the standard name.
pub fn aliases(assignment: Assignment) -> &'static [&'static str] {
    match assignment {
        Assignment::Default => &["left_ptr", "arrow", "top_left_arrow"],
        Assignment::ContextMenu => &[],
        Assignment::Help => &[
            "question_arrow",
            "left_ptr_help",
            "whats_this",
            "5c6cd98b3f3ebcb1f9c7f1c204630408",
            "d9ce0ab605698f320427677b458ad60b",
        ],
        Assignment::Pointer => &[
            "hand2",
            "pointing_hand",
            "9d800788f1b08800ae810202380a0822",
            "e29285e634086352946a0e7090d73106",
        ],
        Assignment::Progress => &[
            "left_ptr_watch",
            "00000000000000020006000e7e9ffc3f",
            "08e8e1c95fe2fc01f976f1e063a24ccd",
            "3ecb610c1bf2410f44200f48c40d3599",
        ],
        Assignment::Wait => &["watch"],
        Assignment::Cell => &["plus"],
        Assignment::Crosshair => &["cross", "cross_reverse", "diamond_cross"],
        Assignment::Text => &["xterm", "ibeam"],
        Assignment::VerticalText => &[],
        Assignment::Alias => &[
            "dnd-link",
            "link",
            "3085a0e285430894940527032f8b26df",
            "640fb0e74195791501fd1ed57b41487f",
            "a2a266d0498c3104214a47bd64ab0fc8",
        ],
        Assignment::Copy => &[
            "dnd-copy",
            "1081e37283d90000800003c07f3ef6bf",
            "6407b0e94181790501fd1e167b474872",
            "b66166c04f8c3109214a4fbd64a50fc8",
        ],
        Assignment::Move => &[
            "4498f0e0c1937ffe01fd06f973665830",
            "9081237383d90e509aa00f00170e968f",
        ],
        Assignment::NoDrop => &["dnd_no_drop"],
        Assignment::NotAllowed => &[
            "crossed_circle",
            "circle",
            "forbidden",
            "03b6e0fcb3499374a867c041f52298f0",
        ],
        Assignment::Grab => &["hand1", "openhand"],
        Assignment::Grabbing => &[
            "closedhand",
            "dnd-move",
            "dnd-none",
            "fcf21c00b30f7e3f83fe0dfd12e71cff",
        ],
        Assignment::AllScroll => &["fleur", "size_all"],
        Assignment::ColResize => &["split_h"],
        Assignment::RowResize => &["split_v", "2870a09082c103050810ffdffffe0204"],
        Assignment::NResize => &["top_side"],
        Assignment::EResize => &["right_side"],
        Assignment::SResize => &["bottom_side"],
        Assignment::WResize => &["left_side"],
        Assignment::NeResize => &["top_right_corner"],
        Assignment::NwResize => &["top_left_corner"],
        Assignment::SeResize => &["bottom_right_corner"],
        Assignment::SwResize => &["bottom_left_corner"],
        Assignment::EwResize => &[
            "sb_h_double_arrow",
            "h_double_arrow",
            "size_hor",
            "size-hor",
            "028006030e0e7ebffc7f7070c0600140",
        ],
        Assignment::NsResize => &[
            "sb_v_double_arrow",
            "v_double_arrow",
            "double_arrow",
            "size_ver",
            "size-ver",
            "00008160000006810000408080010102",
        ],
        Assignment::NeswResize => &[
            "fd_double_arrow",
            "size_bdiag",
            "fcf1c3c7cd4491d801f1e1c78f100000",
        ],
        Assignment::NwseResize => &[
            "bd_double_arrow",
            "size_fdiag",
            "c7088f0f3e6c8088236ef8e1e3e70000",
        ],
        Assignment::ZoomIn => &["zoom_in"],
        Assignment::ZoomOut => &["zoom_out"],
    }
}

const XCURSOR_MAGIC: &[u8; 4] = b"Xcur";
const XCURSOR_FILE_HEADER_SIZE: u32 = 16;
const XCURSOR_FILE_VERSION: u32 = 0x1_0000;
const XCURSOR_IMAGE_TYPE: u32 = 0xfffd_0002;
const XCURSOR_IMAGE_HEADER_SIZE: u32 = 36;
const XCURSOR_IMAGE_VERSION: u32 = 1;
const XCURSOR_TOC_ENTRY_SIZE: u32 = 12;

/// Encodes an Xcursor file. Each step of the animation holds one frame per
/// size; static cursors have a single step.
pub fn encode_xcursor(steps: &[Vec<Frame>]) -> Vec<u8> {
    let mut images: Vec<&Frame> = steps.iter().flatten().collect();
    // Readers pick the images for a size in file order, so keep each size's
    // frames together and in sequence.
    images.sort_by_key(|frame| frame.bitmap.width);

    let toc_size = XCURSOR_TOC_ENTRY_SIZE * images.len() as u32;
    let chunks: Vec<Vec<u8>> = images.iter().map(|frame| image_chunk(frame)).collect();

    let positions = chunks
        .iter()
        .scan(XCURSOR_FILE_HEADER_SIZE + toc_size, |position, chunk| {
            let current = *position;
            *position += chunk.len() as u32;
            Some(current)
        });

    let toc = images
        .iter()
        .zip(positions)
        .flat_map(|(frame, position)| [XCURSOR_IMAGE_TYPE, frame.bitmap.width, position]);

    let header = [
        XCURSOR_FILE_HEADER_SIZE,
        XCURSOR_FILE_VERSION,
        images.len() as u32,
    ];

    XCURSOR_MAGIC
        .iter()
        .copied()
        .chain(header.into_iter().chain(toc).flat_map(u32::to_le_bytes))
        .chain(chunks.iter().flatten().copied())
        .collect()
}

fn image_chunk(frame: &Frame) -> Vec<u8> {
    let bitmap = &frame.bitmap;
    let header = [
        XCURSOR_IMAGE_HEADER_SIZE,
        XCURSOR_IMAGE_TYPE,
        bitmap.width,
        XCURSOR_IMAGE_VERSION,
        bitmap.width,
        bitmap.height,
        frame.hotspot.0,
        frame.hotspot.1,
        frame.duration_ms,
    ];

    // Xcursor pixels are premultiplied ARGB, as XRender expects.
    let pixels = bitmap.pixels().map(|[r, g, b, a]| {
        let premultiply = |channel: u8| (channel as u32 * a as u32 + 127) / 255;
        (a as u32) << 24 | premultiply(r) << 16 | premultiply(g) << 8 | premultiply(b)
    });

    header
        .into_iter()
        .chain(pixels)
        .flat_map(u32::to_le_bytes)
        .collect()
}

/// The `index.theme` placed at the root of a cursor theme directory.
pub fn index_theme(name: &str, comment: &str) -> String {
    let single_line = |text: &str| text.replace(['\r', '\n'], " ");
    format!(
        "[Icon Theme]\nName={}\nComment={}\n",
        single_line(name),
        single_line(comment)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Bitmap;

    fn frame(size: u32, rgba: [u8; 4], duration_ms: u32) -> Frame {
        Frame {
            bitmap: Bitmap {
                width: size,
                height: size,
                rgba: rgba.repeat((size * size) as usize),
            },
            hotspot: (1, 2),
            duration_ms,
        }
    }

    fn u32_at(data: &[u8], offset: usize) -> u32 {
        u32::from_le_bytes(data[offset..offset + 4].try_into().unwrap())
    }

    #[test]
    fn file_names_never_repeat_across_cursors() {
        use crate::Slot;

        let mut names: Vec<&str> = Cursor::ALL
            .iter()
            .flat_map(|cursor| cursor.file_names())
            .collect();
        let total = names.len();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), total);
    }

    #[test]
    fn role_names_are_unique() {
        crate::assert_slot_names::<Cursor>();
    }

    #[test]
    fn standard_cursors_fall_back_on_related_ones() {
        let cases = [
            (
                Assignment::Default,
                Ok(Cursor::Standard(Assignment::Default)),
            ),
            (Assignment::Wait, Ok(Cursor::Standard(Assignment::Wait))),
            (Assignment::ZoomIn, Ok(Cursor::Standard(Assignment::ZoomIn))),
        ];
        for (assignment, expected) in cases {
            assert_eq!(Cursor::try_from(assignment), expected, "{assignment:?}");
        }

        use crate::Slot;
        let progress = Cursor::Standard(Assignment::Progress).sources();
        assert_eq!(progress, [Assignment::Progress, Assignment::Wait]);
        assert_eq!(Cursor::Pencil.sources(), [] as [Assignment; 0]);
    }

    #[test]
    fn xcursor_groups_images_by_size_in_frame_order() {
        let steps = vec![
            vec![frame(32, [0; 4], 10), frame(24, [0; 4], 10)],
            vec![frame(32, [0; 4], 20), frame(24, [0; 4], 20)],
        ];
        let data = encode_xcursor(&steps);

        assert_eq!(&data[0..4], b"Xcur");
        assert_eq!(u32_at(&data, 4), 16);
        assert_eq!(u32_at(&data, 8), 0x1_0000);
        assert_eq!(u32_at(&data, 12), 4);

        let expected = [(24, 10), (24, 20), (32, 10), (32, 20)];
        for (index, (size, delay)) in expected.into_iter().enumerate() {
            let toc = 16 + index * 12;
            assert_eq!(u32_at(&data, toc), XCURSOR_IMAGE_TYPE);
            assert_eq!(u32_at(&data, toc + 4), size);

            let chunk = u32_at(&data, toc + 8) as usize;
            let fields: Vec<u32> = (0..9)
                .map(|field| u32_at(&data, chunk + field * 4))
                .collect();
            assert_eq!(
                fields,
                [36, XCURSOR_IMAGE_TYPE, size, 1, size, size, 1, 2, delay]
            );
        }

        let last_chunk = u32_at(&data, 16 + 3 * 12 + 8) as usize;
        assert_eq!(data.len(), last_chunk + 36 + 32 * 32 * 4);
    }

    #[test]
    fn xcursor_pixels_are_premultiplied_argb() {
        let cases = [
            ([255, 255, 255, 255], 0xffff_ffff),
            ([255, 0, 0, 128], 0x8080_0000),
            ([10, 20, 30, 0], 0x0000_0000),
        ];
        for (rgba, expected) in cases {
            let data = image_chunk(&frame(1, rgba, 0));
            assert_eq!(u32_at(&data, 36), expected, "{rgba:?}");
        }
    }
}
