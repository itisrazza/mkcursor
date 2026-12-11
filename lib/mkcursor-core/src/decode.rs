//! Shared pieces of the targets' decoders: errors, and bounds-checked reads
//! so malformed files are reported rather than panicking.

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum Error {
    #[error("not {format} data")]
    NotFormat { format: &'static str },

    #[error("ends early: needed {needed} bytes at offset {offset}, but there are {length}")]
    Truncated {
        offset: usize,
        needed: usize,
        length: usize,
    },

    #[error("invalid {what} at offset {offset}")]
    Invalid { what: &'static str, offset: usize },

    #[error("unsupported {what} at offset {offset}")]
    Unsupported { what: String, offset: usize },
}

pub(crate) fn bytes(data: &[u8], offset: usize, needed: usize) -> Result<&[u8], Error> {
    offset
        .checked_add(needed)
        .and_then(|end| data.get(offset..end))
        .ok_or(Error::Truncated {
            offset,
            needed,
            length: data.len(),
        })
}

pub(crate) fn u16_at(data: &[u8], offset: usize) -> Result<u16, Error> {
    bytes(data, offset, 2).map(|bytes| u16::from_le_bytes([bytes[0], bytes[1]]))
}

pub(crate) fn u32_at(data: &[u8], offset: usize) -> Result<u32, Error> {
    bytes(data, offset, 4)
        .map(|bytes| u32::from_le_bytes(bytes.try_into().expect("four bytes were read")))
}

pub(crate) fn i32_at(data: &[u8], offset: usize) -> Result<i32, Error> {
    u32_at(data, offset).map(|value| value as i32)
}

/// Converts premultiplied colour back to straight alpha.
pub(crate) fn unpremultiply(channel: u8, alpha: u8) -> u8 {
    match alpha {
        0 => 0,
        alpha => ((channel as u32 * 255 + alpha as u32 / 2) / alpha as u32).min(255) as u8,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_are_bounds_checked() {
        let data = [1, 0, 0, 0, 2];
        assert_eq!(u32_at(&data, 0), Ok(1));
        assert_eq!(u16_at(&data, 3), Ok(0x0200));
        assert_eq!(
            u32_at(&data, 2),
            Err(Error::Truncated {
                offset: 2,
                needed: 4,
                length: 5
            })
        );
        assert!(bytes(&data, usize::MAX, 2).is_err());
    }

    #[test]
    fn unpremultiplies_channels() {
        let cases = [
            (0, 0, 0),
            (10, 0, 0),
            (128, 128, 255),
            (64, 128, 128),
            (255, 255, 255),
        ];
        for (channel, alpha, expected) in cases {
            assert_eq!(unpremultiply(channel, alpha), expected, "{channel}/{alpha}");
        }
    }
}
