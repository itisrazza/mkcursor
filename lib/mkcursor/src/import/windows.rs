//! Reading Windows cursors: `.cur` and `.ani` files.

use mkcursor_core::{
    Frame,
    windows::{CursorFrame, Image},
};

use super::Error;
use crate::render::decode_png;

/// Turns one size of a `.cur` file into a frame, decoding it if it's a PNG.
/// `file` names the cursor file in errors.
pub fn frame(file: &str, frame: CursorFrame) -> Result<Frame, Error> {
    let bitmap = match frame.image {
        Image::Bitmap(bitmap) => bitmap,
        Image::Png(png) => decode_png(&png).map_err(|source| Error::Image {
            file: file.to_string(),
            source,
        })?,
    };
    Ok(Frame {
        bitmap,
        hotspot: frame.hotspot,
        duration_ms: frame.duration_ms,
    })
}
