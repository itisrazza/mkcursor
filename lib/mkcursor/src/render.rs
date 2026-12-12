use std::{
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    sync::Arc,
};

use image::{ImageEncoder, RgbaImage, codecs::png::PngEncoder, imageops::FilterType};
use mkcursor_core::{Bitmap, Frame};
use resvg::{tiny_skia, usvg};

use crate::{
    cursor::{Cursor, Display, Hotspot},
    io::ProjectStore,
};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("reading {path}")]
    Read {
        path: PathBuf,
        source: std::io::Error,
    },

    #[error("parsing SVG {path}")]
    Svg { path: PathBuf, source: usvg::Error },

    #[error("decoding image {path}")]
    Image {
        path: PathBuf,
        source: image::ImageError,
    },

    #[error("{path} has no size")]
    Empty { path: PathBuf },

    #[error("encoding PNG")]
    EncodePng(#[source] image::ImageError),
}

/// A decoded source image. Clones share the decoded image.
#[derive(Clone)]
pub enum Source {
    Svg(Arc<usvg::Tree>),
    Raster(Arc<RgbaImage>),
}

impl Source {
    pub fn load(store: &dyn ProjectStore, path: &Path) -> Result<Self, Error> {
        let data = store.get(path).map_err(|source| Error::Read {
            path: path.to_path_buf(),
            source,
        })?;
        Self::decode(path, &data)
    }

    /// Decodes an image's bytes; `path` only decides the format and names
    /// it in errors.
    pub fn decode(path: &Path, data: &[u8]) -> Result<Self, Error> {
        let is_svg = path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("svg"));

        let source = if is_svg {
            usvg::Tree::from_data(data, &usvg::Options::default(), &usvg::Resolvers::default())
                .map(|tree| Source::Svg(Arc::new(tree)))
                .map_err(|source| Error::Svg {
                    path: path.to_path_buf(),
                    source,
                })?
        } else {
            image::load_from_memory(data)
                .map(|image| Source::Raster(Arc::new(image.into_rgba8())))
                .map_err(|source| Error::Image {
                    path: path.to_path_buf(),
                    source,
                })?
        };

        match source.size() {
            (width, height) if width > 0.0 && height > 0.0 => Ok(source),
            _ => Err(Error::Empty {
                path: path.to_path_buf(),
            }),
        }
    }

    /// The canvas size, in source units.
    pub fn size(&self) -> (f64, f64) {
        match self {
            Source::Svg(tree) => (tree.size().width() as f64, tree.size().height() as f64),
            Source::Raster(image) => (image.width() as f64, image.height() as f64),
        }
    }

    /// Renders the source scaled by `scale`, with `origin` (in source units)
    /// at the top left of a `width` by `height` image.
    fn rasterize(&self, origin: (f64, f64), scale: f64, width: u32, height: u32) -> Bitmap {
        let rgba = match self {
            Source::Svg(tree) => {
                let mut pixmap =
                    tiny_skia::Pixmap::new(width, height).expect("render sizes are non-zero");
                let transform = tiny_skia::Transform::from_row(
                    scale as f32,
                    0.0,
                    0.0,
                    scale as f32,
                    (-origin.0 * scale) as f32,
                    (-origin.1 * scale) as f32,
                );
                resvg::render(tree, transform, &mut pixmap.as_mut());
                pixmap.take_demultiplied()
            }
            Source::Raster(image) => {
                let scaled = |value: u32| ((value as f64 * scale).round() as u32).max(1);
                let resized = image::imageops::resize(
                    image.as_ref(),
                    scaled(image.width()),
                    scaled(image.height()),
                    FilterType::Lanczos3,
                );
                let mut canvas = RgbaImage::new(width, height);
                image::imageops::replace(
                    &mut canvas,
                    &resized,
                    (-origin.0 * scale).round() as i64,
                    (-origin.1 * scale).round() as i64,
                );
                canvas.into_raw()
            }
        };

        Bitmap {
            width,
            height,
            rgba,
        }
    }

    /// The smallest region, in source units, holding every visible pixel.
    pub fn content_bounds(&self) -> Option<Region> {
        match self {
            Source::Raster(image) => visible_region(image.as_raw(), image.width(), 1.0),
            Source::Svg(_) => {
                let (width, height) = self.size();
                // Measure at a high resolution so the crop stays tight at large
                // sizes, and at a whole number of pixels per unit so edges
                // drawn on whole or half units are measured exactly. A
                // fractional grid rounds them outwards, which leaves an empty
                // row or column at the largest sizes.
                let oversample = (CONTENT_PROBE_SIZE / width.max(height)).floor().max(1.0);
                let bitmap = self.rasterize(
                    (0.0, 0.0),
                    oversample,
                    (width * oversample).ceil() as u32,
                    (height * oversample).ceil() as u32,
                );
                visible_region(&bitmap.rgba, bitmap.width, oversample)
            }
        }
    }
}

/// The smallest region holding every visible pixel of an RGBA image, in
/// units of `pixels_per_unit` pixels.
fn visible_region(rgba: &[u8], width: u32, pixels_per_unit: f64) -> Option<Region> {
    rgba.as_chunks::<4>()
        .0
        .iter()
        .enumerate()
        .filter(|(_, [_, _, _, alpha])| *alpha > 0)
        .map(|(index, _)| (index as u32 % width, index as u32 / width))
        .fold(None, |bounds: Option<(u32, u32, u32, u32)>, (x, y)| {
            Some(match bounds {
                None => (x, y, x, y),
                Some((left, top, right, bottom)) => {
                    (left.min(x), top.min(y), right.max(x), bottom.max(y))
                }
            })
        })
        .map(|(left, top, right, bottom)| Region {
            x: left as f64 / pixels_per_unit,
            y: top as f64 / pixels_per_unit,
            width: (right + 1 - left) as f64 / pixels_per_unit,
            height: (bottom + 1 - top) as f64 / pixels_per_unit,
        })
}

/// Scales written in decimal match despite rounding.
const SCALE_TOLERANCE: f64 = 1e-6;

/// Resolution [`Source::content_bounds`] measures at, in pixels.
const CONTENT_PROBE_SIZE: f64 = 512.0;

/// A rectangle in source units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Region {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Region {
    fn scaled(self, factor: f64) -> Region {
        Region {
            x: self.x * factor,
            y: self.y * factor,
            width: self.width * factor,
            height: self.height * factor,
        }
    }

    fn union(self, other: Region) -> Region {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        Region {
            x,
            y,
            width: (self.x + self.width).max(other.x + other.width) - x,
            height: (self.y + self.height).max(other.y + other.height) - y,
        }
    }

    /// The smallest region of whole units holding this one. Art drawn on
    /// whole units then stays on the pixel grid at every whole scale,
    /// instead of shifting by a fraction of a pixel and blurring.
    fn whole(self) -> Region {
        let floor = |value: f64| (value + SCALE_TOLERANCE).floor();
        let ceil = |value: f64| (value - SCALE_TOLERANCE).ceil();
        let (x, y) = (floor(self.x), floor(self.y));
        Region {
            x,
            y,
            width: ceil(self.x + self.width) - x,
            height: ceil(self.y + self.height) - y,
        }
    }
}

/// Square sizes, in 1x pixels or points, that cropped art is padded up to.
pub const STANDARD_SIZES: &[u32] = &[16, 24, 32, 48, 64, 96, 128, 256];

/// One scale's decoded images, a frame each.
#[derive(Clone)]
pub struct ScaledSources {
    pub scale: f64,
    pub sources: Vec<Source>,
    /// In these images' pixels.
    pub hotspot: Hotspot,
}

/// A decoded image and the bounds of its visible content.
type Measured = (Source, Option<Region>);

/// Decoded images kept between builds, so a project can change without
/// decoding and measuring its art again. An image is decoded again only
/// when its file's bytes change.
#[derive(Clone, Default)]
pub struct Images {
    decoded: HashMap<PathBuf, Decoded>,
}

#[derive(Clone)]
struct Decoded {
    fingerprint: (usize, u64),
    source: Source,
    bounds: Option<Region>,
}

impl Images {
    pub fn new() -> Self {
        Self::default()
    }

    /// The image at `path` with its [`content_bounds`](Source::content_bounds),
    /// decoded only if it isn't held as it is in `store`.
    pub fn load(&mut self, store: &dyn ProjectStore, path: &Path) -> Result<Measured, Error> {
        let data = store.get(path).map_err(|source| Error::Read {
            path: path.to_path_buf(),
            source,
        })?;
        let mut hasher = DefaultHasher::new();
        data.hash(&mut hasher);
        let fingerprint = (data.len(), hasher.finish());

        if let Some(decoded) = self.decoded.get(path)
            && decoded.fingerprint == fingerprint
        {
            return Ok((decoded.source.clone(), decoded.bounds));
        }
        let source = Source::decode(path, &data)?;
        let bounds = source.content_bounds();
        self.decoded.insert(
            path.to_path_buf(),
            Decoded {
                fingerprint,
                source: source.clone(),
                bounds,
            },
        );
        Ok((source, bounds))
    }

    /// Forgets images whose paths fail `keep`, such as ones no cursor uses.
    pub fn retain(&mut self, mut keep: impl FnMut(&Path) -> bool) {
        self.decoded.retain(|path, _| keep(path));
    }

    /// How many images are held.
    pub fn len(&self) -> usize {
        self.decoded.len()
    }

    pub fn is_empty(&self) -> bool {
        self.decoded.is_empty()
    }
}

/// A cursor's decoded images, ready to be rendered at any size.
///
/// Rendering crops to [`bounds`](Artwork::bounds), the visible art plus the
/// hotspot, at one pixel per source unit at 1x. The crop is then padded to
/// the [`base_size`](Artwork::base_size) that fits `extent` source units;
/// sharing one extent across a set gives its cursors one size.
///
/// Images drawn for a scale are used at that scale; other scales scale down
/// the next larger image, or up the largest.
#[derive(Clone)]
pub struct Artwork {
    pub durations: Vec<u32>,
    pub hotspot: Hotspot,
    pub bounds: Region,
    /// Smallest scale first, 1x included.
    images: Vec<ScaledSources>,
    extent: f64,
}

impl Artwork {
    pub fn load(store: &dyn ProjectStore, cursor: &Cursor) -> Result<Self, Error> {
        Self::load_with(store, cursor, &mut Images::new())
    }

    /// [`load`](Artwork::load), decoding only images `images` doesn't
    /// already hold as they are in `store`.
    pub fn load_with(
        store: &dyn ProjectStore,
        cursor: &Cursor,
        images: &mut Images,
    ) -> Result<Self, Error> {
        let mut load = |display: &Display| {
            display
                .paths()
                .into_iter()
                .map(|path| images.load(store, path))
                .collect::<Result<Vec<_>, Error>>()
        };
        let durations = match &cursor.display {
            Display::Static(_) => vec![0],
            Display::Animated(frames) => frames
                .iter()
                .map(|frame| frame.duration_ms as u32)
                .collect(),
        };
        let mut images = vec![(1.0, load(&cursor.display)?, cursor.hotspot)];
        for scaled in &cursor.scales {
            images.push((scaled.scale, load(&scaled.display)?, scaled.hotspot));
        }
        Ok(Self::assemble(images, durations))
    }

    pub fn new(frames: Vec<(Source, u32)>, hotspot: Hotspot) -> Self {
        Self::with_scales(frames, hotspot, Vec::new())
    }

    pub fn with_scales(
        frames: Vec<(Source, u32)>,
        hotspot: Hotspot,
        scales: Vec<ScaledSources>,
    ) -> Self {
        let (sources, durations): (Vec<Source>, Vec<u32>) = frames.into_iter().unzip();
        let measure = |sources: Vec<Source>| {
            sources
                .into_iter()
                .map(|source| {
                    let bounds = source.content_bounds();
                    (source, bounds)
                })
                .collect()
        };
        let images = std::iter::once((1.0, measure(sources), hotspot))
            .chain(
                scales
                    .into_iter()
                    .map(|image| (image.scale, measure(image.sources), image.hotspot)),
            )
            .collect();
        Self::assemble(images, durations)
    }

    /// Builds from each scale's images with their measured
    /// [`content_bounds`](Source::content_bounds), 1x first.
    fn assemble(measured: Vec<(f64, Vec<Measured>, Hotspot)>, durations: Vec<u32>) -> Self {
        let hotspot = measured[0].2;
        let mut art = Vec::new();
        let mut images: Vec<ScaledSources> = measured
            .into_iter()
            .map(|(scale, frames, hotspot)| {
                let (sources, bounds): (Vec<Source>, Vec<Option<Region>>) =
                    frames.into_iter().unzip();
                // Every scale's art fits the crop, in 1x units.
                art.extend(
                    bounds
                        .into_iter()
                        .flatten()
                        .map(|region| region.scaled(1.0 / scale)),
                );
                ScaledSources {
                    scale,
                    sources,
                    hotspot,
                }
            })
            .collect();
        images.sort_by(|a, b| a.scale.total_cmp(&b.scale));

        let point = |hotspot: Hotspot| Region {
            x: hotspot.x,
            y: hotspot.y,
            width: 0.0,
            height: 0.0,
        };

        let hotspots = images
            .iter()
            .map(|image| point(image.hotspot).scaled(1.0 / image.scale));
        let bounds = hotspots
            .chain(art.iter().copied())
            .reduce(Region::union)
            .expect("there is at least the 1x hotspot");

        // Fully transparent art keeps its canvas.
        let bounds = if art.is_empty() {
            let (width, height) = images
                .iter()
                .find(|image| image.scale == 1.0)
                .expect("the 1x image is always present")
                .sources[0]
                .size();
            point(hotspot).union(Region {
                x: 0.0,
                y: 0.0,
                width,
                height,
            })
        } else {
            bounds
        }
        .whole();

        Self {
            durations,
            hotspot,
            bounds,
            images,
            extent: bounds.width.max(bounds.height),
        }
    }

    /// The source units the padded image must hold.
    pub fn extent(&self) -> f64 {
        self.extent
    }

    /// The source units this cursor's own crop needs, whatever extent it
    /// is padded to.
    pub fn own_extent(&self) -> f64 {
        self.bounds.width.max(self.bounds.height)
    }

    /// Pads to fit `extent` instead of this cursor's own size.
    pub fn with_extent(self, extent: f64) -> Self {
        Self { extent, ..self }
    }

    /// The 1x image size: the smallest standard size holding the extent.
    pub fn base_size(&self) -> u32 {
        let needed = self.extent.ceil() as u32;
        STANDARD_SIZES
            .iter()
            .copied()
            .find(|&size| size >= needed)
            .unwrap_or(needed)
    }

    pub fn is_animated(&self) -> bool {
        self.durations.len() > 1
    }

    /// The image drawn for `scale`, else the next larger one, else the
    /// largest.
    fn image_for(&self, scale: f64) -> &ScaledSources {
        self.images
            .iter()
            .find(|image| image.scale >= scale - SCALE_TOLERANCE)
            .unwrap_or_else(|| self.images.last().expect("the 1x image is always present"))
    }

    /// The crop's top left corner in `image`'s pixels, drawn at `ratio`
    /// output pixels each. It falls on a whole output pixel, so the art and
    /// the hotspot shift together.
    fn origin_in(&self, image: &ScaledSources, ratio: f64) -> (f64, f64) {
        let snap = |units: f64| (units * image.scale * ratio + SCALE_TOLERANCE).floor() / ratio;
        (snap(self.bounds.x), snap(self.bounds.y))
    }

    /// The hotspot at `scale` pixels per source unit, in fractional pixels.
    pub fn hotspot_at(&self, scale: f64) -> (f64, f64) {
        let image = self.image_for(scale);
        let ratio = scale / image.scale;
        let (x, y) = self.origin_in(image, ratio);
        ((image.hotspot.x - x) * ratio, (image.hotspot.y - y) * ratio)
    }

    /// Renders every frame at `scale` pixels per source unit into a `size`
    /// square.
    pub fn render(&self, scale: f64, size: u32) -> Vec<Frame> {
        let image = self.image_for(scale);
        let ratio = scale / image.scale;
        let origin = self.origin_in(image, ratio);
        let (x, y) = self.hotspot_at(scale);
        let pixel = |value: f64| (value.floor().max(0.0) as u32).min(size - 1);

        image
            .sources
            .iter()
            .zip(&self.durations)
            .map(|(source, duration_ms)| Frame {
                bitmap: source.rasterize(origin, ratio, size, size),
                hotspot: (pixel(x), pixel(y)),
                duration_ms: *duration_ms,
            })
            .collect()
    }

    /// Renders for a platform whose image sizes are fixed, where `nominal` is
    /// its 1x size. Art too big for `nominal` is shrunk to fit.
    pub fn render_nominal(&self, size: u32, nominal: u32) -> Vec<Frame> {
        let scale = size as f64 / nominal.max(self.base_size()) as f64;
        self.render(scale, size)
    }

    /// [`render_nominal`](Artwork::render_nominal) at each size, grouped by
    /// frame.
    pub fn render_steps(&self, sizes: &[u32], nominal: u32) -> Vec<Vec<Frame>> {
        let by_size: Vec<Vec<Frame>> = sizes
            .iter()
            .map(|&size| self.render_nominal(size, nominal))
            .collect();
        (0..self.durations.len())
            .map(|step| by_size.iter().map(|frames| frames[step].clone()).collect())
            .collect()
    }
}

/// Decodes a PNG, or any image format mkcursor reads, into a bitmap.
pub fn decode_png(png: &[u8]) -> Result<Bitmap, image::ImageError> {
    let image = image::load_from_memory(png)?.into_rgba8();
    Ok(Bitmap {
        width: image.width(),
        height: image.height(),
        rgba: image.into_raw(),
    })
}

pub fn encode_png(bitmap: &Bitmap) -> Result<Vec<u8>, Error> {
    let mut png = Vec::new();
    PngEncoder::new(&mut png)
        .write_image(
            &bitmap.rgba,
            bitmap.width,
            bitmap.height,
            image::ExtendedColorType::Rgba8,
        )
        .map_err(Error::EncodePng)?;
    Ok(png)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::MemoryStore;

    const SQUARE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48" viewBox="0 0 48 48">
        <rect x="24" y="24" width="24" height="24" fill="#ff0000"/>
    </svg>"##;

    fn store_with(path: &str, data: &[u8]) -> MemoryStore {
        let mut store = MemoryStore::new();
        store.put(Path::new(path), data).unwrap();
        store
    }

    fn pixel(bitmap: &Bitmap, x: u32, y: u32) -> [u8; 4] {
        let offset = ((y * bitmap.width + x) * 4) as usize;
        bitmap.rgba[offset..offset + 4].try_into().unwrap()
    }

    fn square_artwork(hotspot: Hotspot) -> Artwork {
        let store = store_with("a.svg", SQUARE.as_bytes());
        let source = Source::load(&store, Path::new("a.svg")).unwrap();
        Artwork::new(vec![(source, 0)], hotspot)
    }

    #[test]
    fn measures_visible_content_in_source_units() {
        let store = store_with("a.svg", SQUARE.as_bytes());
        let source = Source::load(&store, Path::new("a.svg")).unwrap();
        let expected = Region {
            x: 24.0,
            y: 24.0,
            width: 24.0,
            height: 24.0,
        };
        assert_eq!(source.content_bounds(), Some(expected));
    }

    #[test]
    fn crops_and_pads_to_a_standard_size() {
        let artwork = square_artwork(Hotspot::new(24.0, 24.0));
        assert_eq!(artwork.base_size(), 24);

        // (scale, size, last opaque pixel)
        let cases = [(1.0, 24, 23), (2.0, 48, 47), (1.0, 32, 23), (0.5, 16, 11)];
        for (scale, size, edge) in cases {
            let frame = &artwork.render(scale, size)[0];
            assert_eq!((frame.bitmap.width, frame.bitmap.height), (size, size));
            assert_eq!(
                pixel(&frame.bitmap, 0, 0),
                [255, 0, 0, 255],
                "{scale}x {size}"
            );
            assert_eq!(
                pixel(&frame.bitmap, edge, edge),
                [255, 0, 0, 255],
                "{scale}x {size}"
            );
            if edge + 1 < size {
                assert_eq!(
                    pixel(&frame.bitmap, edge + 1, edge + 1),
                    [0; 4],
                    "{scale}x {size}"
                );
            }
            assert_eq!(frame.hotspot, (0, 0));
        }
    }

    #[test]
    fn picks_the_smallest_standard_size_that_fits() {
        let artwork = square_artwork(Hotspot::new(24.0, 24.0));
        let cases = [
            (10.0, 16),
            (16.0, 16),
            (16.5, 24),
            (21.3, 24),
            (40.0, 48),
            (300.0, 300),
        ];
        for (extent, expected) in cases {
            let artwork = square_artwork(Hotspot::new(24.0, 24.0)).with_extent(extent);
            assert_eq!(artwork.base_size(), expected, "extent {extent}");
        }
        assert_eq!(artwork.extent(), 24.0);
    }

    #[test]
    fn scales_relative_to_a_platforms_nominal_size() {
        let artwork = square_artwork(Hotspot::new(36.0, 36.0));
        // (size, nominal, hotspot): 24 units of art at 1x of a 32 px cursor
        // occupy 24 px, and grow with the cursor size.
        let cases = [
            (32, 32, (12, 12)),
            (64, 32, (24, 24)),
            (24, 24, (12, 12)),
            (48, 16, (24, 24)),
        ];
        for (size, nominal, hotspot) in cases {
            let frame = &artwork.render_nominal(size, nominal)[0];
            assert_eq!(frame.bitmap.width, size);
            assert_eq!(frame.hotspot, hotspot, "{size} px at nominal {nominal}");
        }
    }

    #[test]
    fn keeps_hotspots_in_canvas_coordinates() {
        // (hotspot, expected pixel hotspot, whether (0, 0) is art)
        let cases = [
            (Hotspot::new(30.0, 36.0), (6, 12), true),
            (Hotspot::new(47.9, 47.9), (23, 23), true),
            // A hotspot outside the art stretches the crop to include it.
            (Hotspot::new(12.0, 12.0), (0, 0), false),
        ];
        for (hotspot, expected, art_at_origin) in cases {
            let frame = &square_artwork(hotspot).render(1.0, 48)[0];
            assert_eq!(frame.hotspot, expected, "{hotspot:?}");
            assert_eq!(
                pixel(&frame.bitmap, 0, 0)[3] == 255,
                art_at_origin,
                "{hotspot:?}"
            );
        }
    }

    /// A PNG source filled with one colour.
    fn solid(width: u32, height: u32, colour: [u8; 4]) -> Source {
        let bitmap = Bitmap {
            width,
            height,
            rgba: colour.repeat((width * height) as usize),
        };
        let png = encode_png(&bitmap).unwrap();
        Source::load(&store_with("a.png", &png), Path::new("a.png")).unwrap()
    }

    #[test]
    fn uses_images_drawn_for_a_scale() {
        const RED: [u8; 4] = [255, 0, 0, 255];
        const BLUE: [u8; 4] = [0, 0, 255, 255];
        // A 4 unit square at 1x, and one drawn at 2x with its hotspot a pixel
        // off from twice the 1x one.
        let artwork = Artwork::with_scales(
            vec![(solid(4, 4, RED), 0)],
            Hotspot::new(1.0, 1.0),
            vec![ScaledSources {
                scale: 2.0,
                sources: vec![solid(8, 8, BLUE)],
                hotspot: Hotspot::new(3.0, 2.0),
            }],
        );

        // (scale, colour, hotspot)
        let cases = [
            (0.5, RED, (0, 0)),
            (1.0, RED, (1, 1)),
            (1.5, BLUE, (2, 1)),
            (2.0, BLUE, (3, 2)),
            (4.0, BLUE, (6, 4)),
        ];
        for (scale, colour, hotspot) in cases {
            let size = (4.0 * scale) as u32;
            let frame = &artwork.render(scale, size)[0];
            assert_eq!(pixel(&frame.bitmap, size / 2, size / 2), colour, "{scale}x");
            assert_eq!(frame.hotspot, hotspot, "{scale}x");
        }
    }

    #[test]
    fn keeps_raster_art_and_hotspot_together() {
        // Art from 1.5 units in, so the crop's corner falls between pixels at
        // most scales.
        let art = Bitmap {
            width: 8,
            height: 8,
            rgba: (0..64)
                .flat_map(|index| match (index % 8 >= 3, index / 8 >= 3) {
                    (true, true) => [255; 4],
                    _ => [0; 4],
                })
                .collect(),
        };
        let png = encode_png(&art).unwrap();
        let source = Source::load(&store_with("a.png", &png), Path::new("a.png")).unwrap();
        let artwork = Artwork::with_scales(
            vec![(source, 0)],
            Hotspot::new(4.0, 4.0),
            vec![ScaledSources {
                scale: 2.0,
                sources: vec![solid(1, 1, [0; 4])],
                hotspot: Hotspot::new(3.0, 3.0),
            }],
        );
        // The empty 2x image reaches 1.5 units in; the crop rounds out to
        // the whole unit before it.
        assert_eq!(artwork.bounds.x, 1.0);

        let frame = &artwork.render(1.0, 8)[0];
        let (x, y) = frame.hotspot;
        // The hotspot sits one pixel inside the art's corner, as drawn.
        assert_eq!(pixel(&frame.bitmap, x - 1, y - 1), [255; 4]);
        assert_eq!(pixel(&frame.bitmap, x - 2, y - 2), [0; 4]);
    }

    #[test]
    fn images_decode_again_only_when_files_change() {
        let mut store = store_with("a.svg", SQUARE.as_bytes());
        let mut images = Images::new();
        let (_, first) = images.load(&store, Path::new("a.svg")).unwrap();
        assert_eq!(first.map(|region| region.x), Some(24.0));
        assert_eq!(images.load(&store, Path::new("a.svg")).unwrap().1, first);
        assert_eq!(images.len(), 1);

        let moved = SQUARE.replace(r#"x="24""#, r#"x="8""#);
        store.put(Path::new("a.svg"), moved.as_bytes()).unwrap();
        let (_, second) = images.load(&store, Path::new("a.svg")).unwrap();
        assert_eq!(
            second.map(|region| region.x),
            Some(8.0),
            "the new bytes are decoded"
        );

        images.retain(|path| path != Path::new("a.svg"));
        assert!(images.is_empty());
    }

    #[test]
    fn crops_to_whole_units() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32">
            <rect x="10.3" y="4.5" width="5" height="11.2" fill="#000"/>
        </svg>"##;
        let source =
            Source::load(&store_with("a.svg", svg.as_bytes()), Path::new("a.svg")).unwrap();
        let artwork = Artwork::new(vec![(source, 0)], Hotspot::new(10.5, 4.5));
        assert_eq!(
            artwork.bounds,
            Region {
                x: 10.0,
                y: 4.0,
                width: 6.0,
                height: 12.0,
            },
            "fractional edges round outwards"
        );

        // Edges on whole units stay put.
        let artwork = square_artwork(Hotspot::new(24.0, 24.0));
        assert_eq!(artwork.bounds.x, 24.0);
        assert_eq!(artwork.extent(), 24.0);
    }

    #[test]
    fn crops_to_fit_every_scale() {
        // The 2x image reaches 1 unit further right than the 1x one.
        let artwork = Artwork::with_scales(
            vec![(solid(4, 4, [255; 4]), 0)],
            Hotspot::default(),
            vec![ScaledSources {
                scale: 2.0,
                sources: vec![solid(10, 8, [255; 4])],
                hotspot: Hotspot::default(),
            }],
        );
        assert_eq!(artwork.extent(), 5.0);
    }

    #[test]
    fn renders_png_and_round_trips_through_encoding() {
        let original = Bitmap {
            width: 2,
            height: 1,
            rgba: vec![255, 0, 0, 255, 0, 0, 255, 128],
        };
        let png = encode_png(&original).unwrap();
        let source = Source::load(&store_with("a.png", &png), Path::new("a.png")).unwrap();

        assert_eq!(source.size(), (2.0, 1.0));
        let bitmap = Artwork::new(vec![(source, 0)], Hotspot::default()).render(1.0, 2)[0]
            .bitmap
            .clone();
        assert_eq!(pixel(&bitmap, 0, 0), [255, 0, 0, 255]);
        assert_eq!(pixel(&bitmap, 1, 0), [0, 0, 255, 128]);
        assert_eq!(
            pixel(&bitmap, 0, 1),
            [0, 0, 0, 0],
            "padding below a wide image"
        );
    }

    #[test]
    fn decodes_pngs_it_encoded() {
        let bitmap = Bitmap {
            width: 2,
            height: 1,
            rgba: vec![255, 0, 0, 255, 0, 0, 255, 128],
        };
        assert_eq!(decode_png(&encode_png(&bitmap).unwrap()).unwrap(), bitmap);
        assert!(decode_png(b"\x89PNG\r\n\x1a\nnot really").is_err());
    }

    #[test]
    fn reports_unreadable_sources() {
        let store = store_with("bad.svg", b"not svg");
        let cases = [("missing.svg", "read"), ("bad.svg", "svg")];
        for (path, description) in cases {
            assert!(
                Source::load(&store, Path::new(path)).is_err(),
                "{description}"
            );
        }
    }
}
