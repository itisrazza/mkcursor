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
//! * [FreeDesktop: Role conventions specification](https://www.freedesktop.org/specifications/cursor-spec/)
//! * [Xcursor(3)](https://www.x.org/releases/current/doc/man/man3/Xcursor.3.xhtml)
//! * [Bibata cursor theme X11 names and aliases](https://github.com/ful1e5/Bibata_Cursor/blob/main/configs/normal/x.build.toml)

use crate::Assignment;

pub mod decode;
pub mod encode;

/// A FreeDesktop cursor role: a standard (CSS) name, or an X11 cursor with
/// no standard equivalent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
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

impl TryFrom<Assignment> for Role {
    type Error = crate::Error;

    fn try_from(assignment: Assignment) -> Result<Self, Self::Error> {
        crate::resolve(assignment)
    }
}

impl crate::Slot for Role {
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
            Role::Standard(assignment) => assignment.name(),
            Role::XCursor => "x-cursor",
            Role::CenterPtr => "center-ptr",
            Role::RightPtr => "right-ptr",
            Role::Pencil => "pencil",
            Role::ColorPicker => "color-picker",
            Role::DotBox => "dotbox",
            Role::DndAsk => "dnd-ask",
            Role::PointerMove => "pointer-move",
            Role::UpArrow => "up-arrow",
            Role::DownArrow => "down-arrow",
            Role::LeftArrow => "left-arrow",
            Role::RightArrow => "right-arrow",
            Role::TopTee => "top-tee",
            Role::BottomTee => "bottom-tee",
            Role::LeftTee => "left-tee",
            Role::RightTee => "right-tee",
            Role::UlAngle => "ul-angle",
            Role::UrAngle => "ur-angle",
            Role::LlAngle => "ll-angle",
            Role::LrAngle => "lr-angle",
        }
    }

    /// Standard cursors fall back on related ones, so applications asking
    /// for them still get something from this theme.
    fn sources(self) -> &'static [Assignment] {
        use Assignment as A;

        match self {
            Role::Standard(A::Default) => &[A::Default],
            Role::Standard(A::ContextMenu) => &[A::ContextMenu],
            Role::Standard(A::Help) => &[A::Help],
            Role::Standard(A::Pointer) => &[A::Pointer],
            Role::Standard(A::Progress) => &[A::Progress, A::Wait],
            Role::Standard(A::Wait) => &[A::Wait, A::Progress],
            Role::Standard(A::Cell) => &[A::Cell, A::Crosshair],
            Role::Standard(A::Crosshair) => &[A::Crosshair],
            Role::Standard(A::Text) => &[A::Text],
            Role::Standard(A::VerticalText) => &[A::VerticalText, A::Text],
            Role::Standard(A::Alias) => &[A::Alias],
            Role::Standard(A::Copy) => &[A::Copy],
            Role::Standard(A::Move) => &[A::Move, A::AllScroll],
            Role::Standard(A::NoDrop) => &[A::NoDrop, A::NotAllowed],
            Role::Standard(A::NotAllowed) => &[A::NotAllowed, A::NoDrop],
            Role::Standard(A::Grab) => &[A::Grab],
            Role::Standard(A::Grabbing) => &[A::Grabbing],
            Role::Standard(A::AllScroll) => &[A::AllScroll, A::Move],
            Role::Standard(A::ColResize) => &[A::ColResize, A::EwResize],
            Role::Standard(A::RowResize) => &[A::RowResize, A::NsResize],
            Role::Standard(A::NResize) => &[A::NResize, A::NsResize, A::RowResize],
            Role::Standard(A::EResize) => &[A::EResize, A::EwResize, A::ColResize],
            Role::Standard(A::SResize) => &[A::SResize, A::NsResize, A::RowResize],
            Role::Standard(A::WResize) => &[A::WResize, A::EwResize, A::ColResize],
            Role::Standard(A::NeResize) => &[A::NeResize, A::NeswResize],
            Role::Standard(A::NwResize) => &[A::NwResize, A::NwseResize],
            Role::Standard(A::SeResize) => &[A::SeResize, A::NwseResize],
            Role::Standard(A::SwResize) => &[A::SwResize, A::NeswResize],
            Role::Standard(A::EwResize) => &[A::EwResize, A::ColResize],
            Role::Standard(A::NsResize) => &[A::NsResize, A::RowResize],
            Role::Standard(A::NeswResize) => &[A::NeswResize],
            Role::Standard(A::NwseResize) => &[A::NwseResize],
            Role::Standard(A::ZoomIn) => &[A::ZoomIn],
            Role::Standard(A::ZoomOut) => &[A::ZoomOut],
            _ => &[],
        }
    }
}

impl Role {
    /// The file names this cursor is written as: its main name, then
    /// aliases.
    pub fn file_names(self) -> Vec<&'static str> {
        match self {
            Role::Standard(assignment) => std::iter::once(assignment.name())
                .chain(aliases(assignment).iter().copied())
                .collect(),
            _ => self.x11_names().to_vec(),
        }
    }

    fn x11_names(self) -> &'static [&'static str] {
        match self {
            Role::Standard(_) => &[],
            Role::XCursor => &["X_cursor", "x-cursor", "pirate"],
            Role::CenterPtr => &["center_ptr"],
            Role::RightPtr => &["right_ptr", "draft_large", "draft_small"],
            Role::Pencil => &["pencil", "draft"],
            Role::ColorPicker => &["tcross", "color-picker"],
            Role::DotBox => &["dotbox", "dot_box_mask", "draped_box", "icon", "target"],
            Role::DndAsk => &["dnd-ask"],
            Role::PointerMove => &["pointer-move"],
            Role::UpArrow => &["sb_up_arrow", "up-arrow"],
            Role::DownArrow => &["sb_down_arrow", "down-arrow"],
            Role::LeftArrow => &["sb_left_arrow", "left-arrow"],
            Role::RightArrow => &["sb_right_arrow", "right-arrow"],
            Role::TopTee => &["top_tee"],
            Role::BottomTee => &["bottom_tee"],
            Role::LeftTee => &["left_tee"],
            Role::RightTee => &["right_tee"],
            Role::UlAngle => &["ul_angle"],
            Role::UrAngle => &["ur_angle"],
            Role::LlAngle => &["ll_angle"],
            Role::LrAngle => &["lr_angle"],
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_never_repeat_across_cursors() {
        use crate::Slot;

        let mut names: Vec<&str> = Role::ALL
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
        crate::assert_slot_names::<Role>();
    }

    #[test]
    fn standard_cursors_fall_back_on_related_ones() {
        let cases = [
            (Assignment::Default, Ok(Role::Standard(Assignment::Default))),
            (Assignment::Wait, Ok(Role::Standard(Assignment::Wait))),
            (Assignment::ZoomIn, Ok(Role::Standard(Assignment::ZoomIn))),
        ];
        for (assignment, expected) in cases {
            assert_eq!(Role::try_from(assignment), expected, "{assignment:?}");
        }

        use crate::Slot;
        let progress = Role::Standard(Assignment::Progress).sources();
        assert_eq!(progress, [Assignment::Progress, Assignment::Wait]);
        assert_eq!(Role::Pencil.sources(), [] as [Assignment; 0]);
    }
}
