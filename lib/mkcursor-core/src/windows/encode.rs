// https://gist.github.com/david-ly/687922256a5c6a7b7b98a52980a984a1

use crate::Bitmap;

use super::{Animation, CursorFrame, Image, Role};

const BITMAPINFOHEADER_SIZE: u32 = 40;
const ICONDIR_SIZE: usize = 6;
const ICONDIRENTRY_SIZE: usize = 16;

/// Encodes one cursor image at several sizes as a `.cur` file.
///
/// Bitmaps are stored as 32-bit BGRA with an AND mask derived from alpha,
/// which every Windows version since XP reads. PNGs are stored as they are,
/// which needs Windows Vista or later.
pub fn cur(sizes: &[CursorFrame]) -> Vec<u8> {
    let images: Vec<Vec<u8>> = sizes
        .iter()
        .map(|frame| match &frame.image {
            Image::Bitmap(bitmap) => dib(bitmap),
            Image::Png(png) => png.clone(),
        })
        .collect();

    let header = [0u16, 2, sizes.len() as u16]
        .into_iter()
        .flat_map(|value| value.to_le_bytes());

    let first_offset = ICONDIR_SIZE + ICONDIRENTRY_SIZE * sizes.len();
    let offsets = images.iter().scan(first_offset, |offset, image| {
        let current = *offset;
        *offset += image.len();
        Some(current)
    });

    let entries = sizes
        .iter()
        .zip(&images)
        .zip(offsets)
        .flat_map(|((frame, image), offset)| directory_entry(frame, image.len(), offset));

    header
        .chain(entries)
        .chain(images.iter().flatten().copied())
        .collect()
}

fn directory_entry(frame: &CursorFrame, length: usize, offset: usize) -> Vec<u8> {
    // A dimension of 256 is stored as 0, as is one a PNG doesn't give.
    let dimension = |value: u32| (value % 256) as u8;
    let (width, height) = frame.image.size().unwrap_or_default();

    [dimension(width), dimension(height), 0, 0]
        .into_iter()
        .chain((frame.hotspot.0 as u16).to_le_bytes())
        .chain((frame.hotspot.1 as u16).to_le_bytes())
        .chain((length as u32).to_le_bytes())
        .chain((offset as u32).to_le_bytes())
        .collect()
}

fn dib(bitmap: &Bitmap) -> Vec<u8> {
    let width = bitmap.width as usize;
    let rows: Vec<&[u8]> = bitmap.rgba.chunks_exact(width * 4).rev().collect();

    let color = rows.iter().flat_map(|row| {
        row.as_chunks::<4>()
            .0
            .iter()
            .flat_map(|[r, g, b, a]| [*b, *g, *r, *a])
    });

    let mask_stride = width.div_ceil(32) * 4;
    let mask = rows.iter().flat_map(|row| {
        let mut bits = vec![0u8; mask_stride];
        row.as_chunks::<4>()
            .0
            .iter()
            .enumerate()
            .filter(|(_, [_, _, _, alpha])| *alpha == 0)
            .for_each(|(x, _)| bits[x / 8] |= 0x80 >> (x % 8));
        bits
    });

    let image_size = (width * 4 + mask_stride) * rows.len();
    let header = [BITMAPINFOHEADER_SIZE, bitmap.width, bitmap.height * 2]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .chain(1u16.to_le_bytes())
        .chain(32u16.to_le_bytes())
        .chain(
            [0u32, image_size as u32, 0, 0, 0, 0]
                .into_iter()
                .flat_map(u32::to_le_bytes),
        );

    header.chain(color).chain(mask).collect()
}

/// Encodes an animated cursor as an `.ani` file.
pub fn ani(animation: &Animation) -> Vec<u8> {
    let steps = &animation.steps;
    const AF_ICON: u32 = 1;

    let header = [
        36,
        steps.len() as u32,
        steps.len() as u32,
        0,
        0,
        0,
        0,
        1,
        AF_ICON,
    ]
    .into_iter()
    .flat_map(u32::to_le_bytes)
    .collect::<Vec<u8>>();

    let rates = steps
        .iter()
        .map(|sizes| jiffies(sizes.first().map_or(0, |frame| frame.duration_ms)))
        .flat_map(u32::to_le_bytes)
        .collect::<Vec<u8>>();

    let frames = steps
        .iter()
        .flat_map(|sizes| chunk(b"icon", &cur(sizes)))
        .collect::<Vec<u8>>();

    let body = [
        list(
            b"INFO",
            &[
                chunk(b"INAM", &zstr(&animation.title)),
                chunk(b"IART", &zstr(&animation.author)),
            ]
            .concat(),
        ),
        chunk(b"anih", &header),
        chunk(b"rate", &rates),
        list(b"fram", &frames),
    ]
    .concat();

    riff(b"ACON", &body)
}

/// Converts milliseconds to the 1/60 s "jiffies" `.ani` files count in.
fn jiffies(duration_ms: u32) -> u32 {
    ((duration_ms * 60 + 500) / 1000).max(1)
}

fn zstr(text: &str) -> Vec<u8> {
    text.bytes().chain([0]).collect()
}

fn chunk(id: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let padding = data.len() % 2;
    id.iter()
        .copied()
        .chain((data.len() as u32).to_le_bytes())
        .chain(data.iter().copied())
        .chain(std::iter::repeat_n(0, padding))
        .collect()
}

fn list(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    chunk(b"LIST", &[kind.as_slice(), data].concat())
}

fn riff(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    chunk(b"RIFF", &[kind.as_slice(), data].concat())
}

/// Generates an `install.inf` that copies the cursor files to
/// `%WINDIR%\Cursors\<scheme>` and registers them as a scheme in Mouse
/// Properties.
pub fn install_inf(scheme: &str, files: &[(Role, String)]) -> String {
    let scheme = escape_inf(scheme);
    let file_for = |slot: Role| {
        files
            .iter()
            .find(|(assigned, _)| *assigned == slot)
            .map(|(_, file)| file)
    };

    let scheme_value = Role::SCHEME_ORDER
        .iter()
        .map(|&slot| {
            file_for(slot)
                .map(|file| format!("%10%\\%CUR_DIR%\\{}", escape_inf(file)))
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(",");

    let mut unique_files: Vec<&String> = files.iter().map(|(_, file)| file).collect();
    unique_files.sort();
    unique_files.dedup();
    let copy_files = unique_files
        .iter()
        .map(|file| format!("{file}\r\n"))
        .collect::<String>();

    format!(
        "[Version]\r\n\
         signature=\"$CHICAGO$\"\r\n\
         \r\n\
         [DefaultInstall]\r\n\
         CopyFiles = Scheme.Cur\r\n\
         AddReg = Scheme.Reg\r\n\
         \r\n\
         [DestinationDirs]\r\n\
         Scheme.Cur = 10,\"%CUR_DIR%\"\r\n\
         \r\n\
         [Scheme.Reg]\r\n\
         HKCU,\"Control Panel\\Cursors\\Schemes\",\"%SCHEME_NAME%\",0x00020000,\"{scheme_value}\"\r\n\
         \r\n\
         [Scheme.Cur]\r\n\
         {copy_files}\
         \r\n\
         [Strings]\r\n\
         CUR_DIR = \"Cursors\\{scheme}\"\r\n\
         SCHEME_NAME = \"{scheme}\"\r\n"
    )
}

fn escape_inf(text: &str) -> String {
    text.replace('%', "%%").replace('"', "\"\"")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Frame;

    fn frame(size: u32, hotspot: (u32, u32)) -> Frame {
        let rgba = (0..size * size)
            .flat_map(|index| {
                if index == 0 {
                    [10, 20, 30, 0]
                } else {
                    [10, 20, 30, 255]
                }
            })
            .collect();
        Frame {
            bitmap: Bitmap {
                width: size,
                height: size,
                rgba,
            },
            hotspot,
            duration_ms: 100,
        }
    }

    fn u16_at(data: &[u8], offset: usize) -> u16 {
        u16::from_le_bytes([data[offset], data[offset + 1]])
    }

    fn u32_at(data: &[u8], offset: usize) -> u32 {
        u32::from_le_bytes(data[offset..offset + 4].try_into().unwrap())
    }

    #[test]
    fn cur_directory_describes_each_size() {
        let sizes = [frame(32, (3, 4)), frame(48, (5, 6)), frame(256, (7, 8))];
        let data = cur(&sizes.clone().map(CursorFrame::from));

        assert_eq!(u16_at(&data, 0), 0);
        assert_eq!(u16_at(&data, 2), 2, "type is cursor");
        assert_eq!(u16_at(&data, 4), 3);

        let cases = [(0, 32u8, 3u16, 4u16), (1, 48, 5, 6), (2, 0, 7, 8)];
        for (index, dimension, x, y) in cases {
            let entry = ICONDIR_SIZE + index * ICONDIRENTRY_SIZE;
            assert_eq!(data[entry], dimension);
            assert_eq!(data[entry + 1], dimension);
            assert_eq!(u16_at(&data, entry + 4), x);
            assert_eq!(u16_at(&data, entry + 6), y);

            let length = u32_at(&data, entry + 8) as usize;
            let offset = u32_at(&data, entry + 12) as usize;
            assert_eq!(u32_at(&data, offset), BITMAPINFOHEADER_SIZE);
            assert_eq!(u32_at(&data, offset + 8), 2 * sizes[index].bitmap.height);
            assert!(offset + length <= data.len());
        }
    }

    #[test]
    fn dib_is_bottom_up_bgra_with_alpha_mask() {
        let data = dib(&frame(32, (0, 0)).bitmap);
        let pixels = BITMAPINFOHEADER_SIZE as usize;

        // The transparent pixel (0, 0) is on the last stored row.
        let last_row = pixels + 31 * 32 * 4;
        assert_eq!(&data[last_row..last_row + 4], &[30, 20, 10, 0]);
        assert_eq!(&data[pixels..pixels + 4], &[30, 20, 10, 255]);

        let mask = pixels + 32 * 32 * 4;
        assert_eq!(data[mask], 0, "first stored mask row is opaque");
        assert_eq!(
            data[mask + 31 * 4],
            0x80,
            "last stored mask row masks (0, 0)"
        );
        assert_eq!(data.len(), mask + 32 * 4);
    }

    #[test]
    fn ani_is_a_riff_acon_with_a_frame_per_step() {
        let steps = vec![
            vec![frame(32, (0, 0)).into()],
            vec![frame(32, (0, 0)).into()],
        ];
        let data = ani(&Animation {
            title: "Wait".into(),
            author: "Me".into(),
            steps,
        });

        assert_eq!(&data[0..4], b"RIFF");
        assert_eq!(u32_at(&data, 4) as usize, data.len() - 8);
        assert_eq!(&data[8..12], b"ACON");

        let find = |id: &[u8]| data.windows(4).position(|window| window == id).unwrap();
        let anih = find(b"anih");
        assert_eq!(u32_at(&data, anih + 8), 36);
        assert_eq!(u32_at(&data, anih + 12), 2, "frame count");
        assert_eq!(u32_at(&data, find(b"rate") + 8), 6, "100 ms is 6 jiffies");
        assert_eq!(
            data.windows(4).filter(|window| window == b"icon").count(),
            2
        );
    }

    #[test]
    fn jiffies_round_and_never_reach_zero() {
        let cases = [(0, 1), (8, 1), (16, 1), (50, 3), (100, 6), (1000, 60)];
        for (ms, expected) in cases {
            assert_eq!(jiffies(ms), expected, "{ms} ms");
        }
    }

    #[test]
    fn inf_lists_files_in_scheme_order() {
        let files = [
            (Role::Hand, "pointer.cur".to_string()),
            (Role::Arrow, "default.cur".to_string()),
            (Role::Wait, "wait.ani".to_string()),
            (Role::AppStarting, "wait.ani".to_string()),
        ];
        let inf = install_inf("100% \"Cursors\"", &files);

        let scheme_line = inf.lines().find(|line| line.starts_with("HKCU")).unwrap();
        let value = scheme_line
            .split_once(",0x00020000,\"")
            .and_then(|(_, value)| value.strip_suffix('"'))
            .unwrap();
        let entries: Vec<&str> = value.split(',').collect();
        assert_eq!(entries.len(), Role::SCHEME_ORDER.len());
        assert_eq!(entries[0], "%10%\\%CUR_DIR%\\default.cur");
        assert_eq!(entries[2], "%10%\\%CUR_DIR%\\wait.ani");
        assert_eq!(entries[3], "%10%\\%CUR_DIR%\\wait.ani");
        assert_eq!(entries[14], "%10%\\%CUR_DIR%\\pointer.cur");
        assert_eq!(entries[1], "");

        assert_eq!(
            inf.matches("wait.ani\r\n").count(),
            1,
            "files are copied once"
        );
        assert!(inf.contains("SCHEME_NAME = \"100%% \"\"Cursors\"\"\""));
    }
}
