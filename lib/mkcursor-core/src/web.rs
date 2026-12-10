//! Web cursor support.
//!
//! * [Mozilla Developer Network - `cursor` CSS property](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/cursor)
//! * [CSS Basic User Interface Module Level 4 - 5.1.1. Styling the Cursor: the 'cursor' property](https://drafts.csswg.org/css-ui/#cursor)

/// Standard web cursor assignments.
///
/// See:
/// * [Mozilla Developer Network - `cursor` CSS property](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/cursor)
/// * [CSS Basic User Interface Module Level 4 - 5.1.1. Styling the Cursor: the 'cursor' property](https://drafts.csswg.org/css-ui/#cursor)
#[derive(Debug, Clone, Copy)]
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

impl TryFrom<crate::Assignment> for Assignment {
    type Error = crate::Error;

    fn try_from(assignment: crate::Assignment) -> Result<Self, Self::Error> {
        Ok(match assignment {
            crate::Assignment::Default => Assignment::Default,
            crate::Assignment::ContextMenu => Assignment::ContextMenu,
            crate::Assignment::Help => Assignment::Help,
            crate::Assignment::Pointer => Assignment::Pointer,
            crate::Assignment::Progress => Assignment::Progress,
            crate::Assignment::Wait => Assignment::Wait,
            crate::Assignment::Cell => Assignment::Cell,
            crate::Assignment::Crosshair => Assignment::Crosshair,
            crate::Assignment::Text => Assignment::Text,
            crate::Assignment::VerticalText => Assignment::VerticalText,
            crate::Assignment::Alias => Assignment::Alias,
            crate::Assignment::Copy => Assignment::Copy,
            crate::Assignment::Move => Assignment::Move,
            crate::Assignment::NoDrop => Assignment::NoDrop,
            crate::Assignment::NotAllowed => Assignment::NotAllowed,
            crate::Assignment::Grab => Assignment::Grab,
            crate::Assignment::Grabbing => Assignment::Grabbing,
            crate::Assignment::AllScroll => Assignment::AllScroll,
            crate::Assignment::ColResize => Assignment::ColResize,
            crate::Assignment::RowResize => Assignment::RowResize,
            crate::Assignment::NResize => Assignment::NResize,
            crate::Assignment::EResize => Assignment::EResize,
            crate::Assignment::SResize => Assignment::SResize,
            crate::Assignment::WResize => Assignment::WResize,
            crate::Assignment::NeResize => Assignment::NeResize,
            crate::Assignment::NwResize => Assignment::NwResize,
            crate::Assignment::SeResize => Assignment::SeResize,
            crate::Assignment::SwResize => Assignment::SwResize,
            crate::Assignment::EwResize => Assignment::EwResize,
            crate::Assignment::NsResize => Assignment::NsResize,
            crate::Assignment::NeswResize => Assignment::NeswResize,
            crate::Assignment::NwseResize => Assignment::NwseResize,
            crate::Assignment::ZoomIn => Assignment::ZoomIn,
            crate::Assignment::ZoomOut => Assignment::ZoomOut,
        })
    }
}

impl Assignment {
    pub fn css_value(self) -> &'static str {
        match self {
            Assignment::Default => "default",
            Assignment::ContextMenu => "context-menu",
            Assignment::Help => "help",
            Assignment::Pointer => "pointer",
            Assignment::Progress => "progress",
            Assignment::Wait => "wait",
            Assignment::Cell => "cell",
            Assignment::Crosshair => "crosshair",
            Assignment::Text => "text",
            Assignment::VerticalText => "vertical-text",
            Assignment::Alias => "alias",
            Assignment::Copy => "copy",
            Assignment::Move => "move",
            Assignment::NoDrop => "no-drop",
            Assignment::NotAllowed => "not-allowed",
            Assignment::Grab => "grab",
            Assignment::Grabbing => "grabbing",
            Assignment::AllScroll => "all-scroll",
            Assignment::ColResize => "col-resize",
            Assignment::RowResize => "row-resize",
            Assignment::NResize => "n-resize",
            Assignment::EResize => "e-resize",
            Assignment::SResize => "s-resize",
            Assignment::WResize => "w-resize",
            Assignment::NeResize => "ne-resize",
            Assignment::NwResize => "nw-resize",
            Assignment::SeResize => "se-resize",
            Assignment::SwResize => "sw-resize",
            Assignment::EwResize => "ew-resize",
            Assignment::NsResize => "ns-resize",
            Assignment::NeswResize => "nesw-resize",
            Assignment::NwseResize => "nwse-resize",
            Assignment::ZoomIn => "zoom-in",
            Assignment::ZoomOut => "zoom-out",
        }
    }
}
