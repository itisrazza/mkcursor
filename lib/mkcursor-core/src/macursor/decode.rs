//! Reading MaCursor themes with the [`plist`] crate, which also reads binary
//! property lists.

use plist::{Dictionary, Value};

use super::{Cursor, Role, Theme};
use crate::{Slot, decode::Error};

/// Decodes a `.cursor` theme into what [`encode::theme`](super::encode::theme)
/// takes. Cursors whose identifiers mkcursor doesn't know are left out, and
/// representations stay encoded as PNGs.
pub fn theme(data: &[u8]) -> Result<Theme, Error> {
    let root = Value::from_reader(std::io::Cursor::new(data)).map_err(|_| Error::NotFormat {
        format: "MaCursor property list",
    })?;
    let root = root
        .as_dictionary()
        .ok_or(invalid("theme isn't a dictionary"))?;
    let text = |key: &str| {
        root.get(key)
            .and_then(Value::as_string)
            .unwrap_or_default()
            .to_string()
    };

    let cursors = match root.get("Cursors") {
        None => Vec::new(),
        Some(cursors) => cursors
            .as_dictionary()
            .ok_or(invalid("`Cursors` isn't a dictionary"))?
            .iter()
            .filter_map(|(identifier, cursor)| {
                let role = Role::ALL
                    .iter()
                    .copied()
                    .find(|role| role.identifier() == identifier)?;
                Some(
                    cursor
                        .as_dictionary()
                        .ok_or(invalid("cursor isn't a dictionary"))
                        .and_then(self::cursor)
                        .map(|cursor| (role, cursor)),
                )
            })
            .collect::<Result<_, _>>()?,
    };

    Ok(Theme {
        name: text("ThemeName"),
        creator: text("Creator"),
        identifier: text("Identifier"),
        cursors,
    })
}

fn cursor(dict: &Dictionary) -> Result<Cursor, Error> {
    let number = |key: &'static str| -> Result<f64, Error> {
        match dict.get(key) {
            Some(Value::Real(value)) => Ok(*value),
            Some(Value::Integer(value)) => value
                .as_signed()
                .map(|value| value as f64)
                .ok_or(invalid(key)),
            _ => Err(invalid(key)),
        }
    };
    let frame_count = match dict.get("FrameCount") {
        None => 1.0,
        Some(_) => number("FrameCount")?,
    };
    if !(1.0..=u16::MAX as f64).contains(&frame_count) || frame_count.fract() != 0.0 {
        return Err(invalid("FrameCount"));
    }

    let representations = dict
        .get("Representations")
        .and_then(Value::as_array)
        .ok_or(invalid("Representations"))?
        .iter()
        .map(|png| {
            png.as_data()
                .map(<[u8]>::to_vec)
                .ok_or(invalid("Representations"))
        })
        .collect::<Result<_, _>>()?;

    Ok(Cursor {
        points: (number("PointsWide")?, number("PointsHigh")?),
        hotspot: (number("HotSpotX")?, number("HotSpotY")?),
        frame_count: frame_count as usize,
        frame_duration_s: match dict.get("FrameDuration") {
            None => 0.0,
            Some(_) => number("FrameDuration")?,
        },
        representations,
    })
}

fn invalid(what: &'static str) -> Error {
    Error::Invalid { what, offset: 0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::macursor::encode;

    fn cursor(frame_count: usize, hotspot: (f64, f64), pngs: &[&[u8]]) -> Cursor {
        Cursor {
            points: (32.0, 32.0),
            hotspot,
            frame_count,
            frame_duration_s: 0.05,
            representations: pngs.iter().map(|png| png.to_vec()).collect(),
        }
    }

    #[test]
    fn round_trips_through_the_encoder() {
        let theme = Theme {
            name: "A & <B>".into(),
            creator: "Rareș".into(),
            identifier: "AB".into(),
            cursors: vec![
                (Role::Arrow, cursor(1, (3.0, 4.5), &[b"1x", b"2x"])),
                (Role::Busy, cursor(12, (16.0, 16.0), &[b"stacked"])),
                (Role::Wait, cursor(1, (0.0, 0.0), &[])),
            ],
        };
        let mut decoded = super::theme(encode::theme(&theme).as_bytes()).expect("theme decodes");
        // The encoder sorts cursors by identifier.
        decoded
            .cursors
            .sort_by_key(|(role, _)| Role::ALL.iter().position(|candidate| candidate == role));
        let mut expected = theme.clone();
        expected
            .cursors
            .sort_by_key(|(role, _)| Role::ALL.iter().position(|candidate| candidate == role));
        assert_eq!(decoded, expected);
    }

    #[test]
    fn reads_integers_binary_plists_and_unknown_cursors() {
        let mut cursor = Dictionary::new();
        for (key, value) in [
            ("PointsWide", 24),
            ("PointsHigh", 24),
            ("HotSpotX", 1),
            ("HotSpotY", 2),
        ] {
            cursor.insert(key.into(), Value::Integer(value.into()));
        }
        cursor.insert(
            "Representations".into(),
            Value::Array(vec![Value::Data(b"png".to_vec())]),
        );
        let mut cursors = Dictionary::new();
        cursors.insert(
            "com.apple.coregraphics.IBeam".into(),
            Value::Dictionary(cursor.clone()),
        );
        cursors.insert("com.example.Unknown".into(), Value::Dictionary(cursor));
        let mut root = Dictionary::new();
        root.insert("ThemeName".into(), Value::String("Binary".into()));
        root.insert("Cursors".into(), Value::Dictionary(cursors));

        let mut binary = Vec::new();
        Value::Dictionary(root)
            .to_writer_binary(&mut binary)
            .unwrap();
        let theme = super::theme(&binary).expect("binary theme decodes");
        assert_eq!(theme.name, "Binary");
        assert_eq!(theme.creator, "");
        assert_eq!(
            theme.cursors,
            [(
                Role::IBeam,
                Cursor {
                    points: (24.0, 24.0),
                    hotspot: (1.0, 2.0),
                    frame_count: 1,
                    frame_duration_s: 0.0,
                    representations: vec![b"png".to_vec()],
                }
            )]
        );
    }

    #[test]
    fn rejects_malformed_themes() {
        let wrap = |cursor: &str| {
            format!(
                "<plist version=\"1.0\"><dict><key>Cursors</key><dict><key>com.apple.coregraphics.Arrow</key><dict>{cursor}</dict></dict></dict></plist>"
            )
        };
        let complete = "<key>PointsWide</key><real>32</real><key>PointsHigh</key><real>32</real>\
            <key>HotSpotX</key><real>0</real><key>HotSpotY</key><real>0</real>";
        let cases = [
            ("not a property list", "hello".to_string()),
            (
                "not a dictionary",
                "<plist version=\"1.0\"><array/></plist>".to_string(),
            ),
            (
                "cursors aren't a dictionary",
                "<plist version=\"1.0\"><dict><key>Cursors</key><array/></dict></plist>"
                    .to_string(),
            ),
            ("no representations", wrap(complete)),
            (
                "no size",
                wrap("<key>Representations</key><array/><key>HotSpotX</key><real>0</real>"),
            ),
            (
                "no frames",
                wrap(&format!(
                    "{complete}<key>Representations</key><array/><key>FrameCount</key><integer>0</integer>"
                )),
            ),
            (
                "representation isn't data",
                wrap(&format!(
                    "{complete}<key>Representations</key><array><string>x</string></array>"
                )),
            ),
        ];
        for (description, text) in cases {
            assert!(super::theme(text.as_bytes()).is_err(), "{description}");
        }
    }
}
