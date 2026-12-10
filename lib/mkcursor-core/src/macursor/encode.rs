use super::{Cursor, Theme};

/// Writes a theme as a MaCursor `.cursor` property list.
pub fn theme(theme: &Theme) -> String {
    let mut cursors: Vec<_> = theme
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
        creator = escape_xml(&theme.creator),
        identifier = escape_xml(&theme.identifier),
        name = escape_xml(&theme.name),
        uuid = stable_uuid(&theme.identifier),
    )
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
        assert!(super::theme(&theme).contains("<string>A &amp; B &lt;C&gt;</string>"));
    }
}
