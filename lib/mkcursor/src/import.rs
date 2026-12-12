//! Turning decoded cursors back into a project.
//!
//! A target's decoders give each role's images as steps of frames, one frame
//! per size. [`write()`] saves them as PNGs and writes a `mkcursor.toml` that
//! fills the same roles, so the pack can be built for any other target.
//!
//! Roles whose images are identical share one cursor. Each cursor takes the
//! direct assignment of one of its roles, and claims with `target.<key>` any
//! role that assignment wouldn't give it, such as roles only the target has.
//!
//! [`import()`] finds which target a folder holds and does both steps.

use std::{
    fmt,
    path::{Path, PathBuf},
};

use image::{RgbaImage, imageops::FilterType};
use indexmap::IndexMap;
use mkcursor_core::{
    Assignment, Bitmap, Frame, Slot,
    project::{CursorDef, Hotspot, ProjectFile, Roles, ScaleDef},
};

use crate::{
    io::ProjectStore,
    project::PROJECT_FILE,
    render::{self, encode_png},
    target::Target,
};

/// A decoded cursor pack.
#[derive(Debug, Clone)]
pub struct Pack<S> {
    pub target: Target,
    /// The image width, in pixels, the target shows at 100% scale. It becomes
    /// the project's 1x. `None` when cursors have sizes of their own, as on
    /// MaCursor: each cursor's smallest image is then its 1x.
    pub nominal: Option<u32>,
    pub name: String,
    pub author: String,
    /// Each role's animation steps, each holding one frame per size. Static
    /// cursors have one step.
    pub cursors: Vec<(S, Vec<Vec<Frame>>)>,
}

pub mod macursor;
pub mod windows;
pub mod xcursor;

/// What [`import()`] found.
#[derive(Debug, Clone, PartialEq)]
pub struct Imported {
    pub target: Target,
    /// The pack's name, which the project takes.
    pub name: String,
    pub warnings: Vec<Warning>,
}

/// Reads the pack in `source`, whichever target it's for, and writes it as a
/// project into `into`. `fallback_name` names the pack if its files don't,
/// such as after its folder.
///
/// Recognises an Xcursor theme folder (`index.theme` or `cursors/`), and a
/// Windows cursor scheme (an `.inf` file with the `.cur` and `.ani` files it
/// lists), and a MaCursor theme (a `.cursor` file).
pub fn import(
    source: &dyn ProjectStore,
    fallback_name: &str,
    into: &mut dyn ProjectStore,
) -> Result<Imported, Error> {
    if into.get(Path::new(PROJECT_FILE)).is_ok() {
        return Err(Error::ProjectExists);
    }

    let is_xcursor = source.get(Path::new("index.theme")).is_ok()
        || source
            .list(Path::new("cursors"))
            .is_ok_and(|files| !files.is_empty());
    if is_xcursor {
        finish(xcursor::read(source, fallback_name)?, into)
    } else if macursor::find(source)?.is_some() {
        finish(macursor::read(source, fallback_name)?, into)
    } else if windows::recognize(source) {
        finish(windows::read(source, fallback_name)?, into)
    } else {
        Err(Error::Unrecognized)
    }
}

fn finish<S: Slot>(
    (pack, mut warnings): (Pack<S>, Vec<Warning>),
    into: &mut dyn ProjectStore,
) -> Result<Imported, Error> {
    warnings.extend(write(&pack, into)?);
    Ok(Imported {
        target: pack.target,
        name: pack.name,
        warnings,
    })
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(
        "found no pack to import: expected an Xcursor theme folder (with `index.theme` or `cursors/`), a Windows cursor scheme (an `.inf` file and its cursors), or a MaCursor `.cursor` theme"
    )]
    Unrecognized,

    #[error(
        "found Windows cursors but no `.inf` file saying which role each fills; add the scheme's `install.inf` (mkcursor doesn't guess roles from file names)"
    )]
    NoScheme,

    #[error("found several `.inf` files ({}); import a folder with only one, or name it `install.inf`", files.join(", "))]
    SeveralSchemes { files: Vec<String> },

    #[error("found several `.cursor` themes ({}); import one at a time", files.join(", "))]
    SeveralThemes { files: Vec<String> },

    #[error("reading `{file}`")]
    Decode {
        file: String,
        source: mkcursor_core::decode::Error,
    },

    #[error("the folder already holds a project ({PROJECT_FILE}); import into a new folder")]
    ProjectExists,

    #[error("decoding an image in `{file}`")]
    Image {
        file: String,
        source: image::ImageError,
    },

    #[error("reading {path}")]
    Read {
        path: PathBuf,
        source: std::io::Error,
    },

    #[error("writing {path}")]
    Write {
        path: PathBuf,
        source: std::io::Error,
    },

    #[error("encoding a PNG for `{cursor}`")]
    Png {
        cursor: String,
        source: render::Error,
    },

    #[error("writing {PROJECT_FILE}")]
    Manifest(#[from] mkcursor_core::project::Error),
}

/// Something the project can't hold exactly as the pack had it.
#[derive(Debug, Clone, PartialEq)]
pub enum Warning {
    /// The project gives every frame one duration; the first one's is used.
    UniformDuration { cursor: String, duration_ms: u32 },
    /// There was no image at the nominal size, so one was resampled from
    /// `from` pixels.
    Resampled { cursor: String, from: u32 },
    /// Only some frames had an image at this size, so it was left out.
    MissingSize { cursor: String, size: u32 },
    /// The cursor had no images, or none at a size every frame has.
    Empty { role: String },
    /// A file in the pack was left out.
    Skipped { file: String, reason: String },
    /// Two files for one role hold different images; only `kept` is used.
    Differs { file: String, kept: String },
}

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Warning::UniformDuration {
                cursor,
                duration_ms,
            } => write!(
                f,
                "`{cursor}` has uneven frame durations; every frame now lasts {duration_ms} ms"
            ),
            Warning::Resampled { cursor, from } => write!(
                f,
                "`{cursor}` has no image at the target's 100% size; it was resampled from {from} px"
            ),
            Warning::MissingSize { cursor, size } => write!(
                f,
                "`{cursor}` is left without its {size} px images: only some frames have one"
            ),
            Warning::Empty { role } => write!(f, "`{role}` is skipped: it has no images"),
            Warning::Skipped { file, reason } => write!(f, "`{file}` is skipped: {reason}"),
            Warning::Differs { file, kept } => write!(
                f,
                "`{file}` is skipped: it fills the same role as `{kept}` with different images"
            ),
        }
    }
}

/// One cursor of the project being written: the roles sharing its images.
struct Group<'a, S> {
    roles: Vec<S>,
    steps: &'a [Vec<Frame>],
    assignment: Option<Assignment>,
    name: String,
}

/// Writes `pack` as a project into `store`: its images, then
/// `mkcursor.toml`.
pub fn write<S: Slot>(pack: &Pack<S>, store: &mut dyn ProjectStore) -> Result<Vec<Warning>, Error> {
    let mut warnings = Vec::new();
    let mut groups = group(pack, &mut warnings);
    assign(&mut groups);
    name(&mut groups, pack.target);

    let mut cursors = IndexMap::new();
    for group in &groups {
        let mut definition = images(pack.nominal, group, store, &mut warnings)?;
        definition.target = claims(&groups, group, pack.target);
        cursors.insert(group.name.clone(), definition);
    }

    let manifest = ProjectFile {
        version: ProjectFile::VERSION,
        name: pack.name.clone(),
        author: pack.author.clone(),
        license: None,
        build: None,
        cursors,
    };
    put(store, PROJECT_FILE.into(), manifest.to_toml()?.as_bytes())?;
    Ok(warnings)
}

/// Gathers roles with identical images, in the target's role order.
fn group<'a, S: Slot>(pack: &'a Pack<S>, warnings: &mut Vec<Warning>) -> Vec<Group<'a, S>> {
    let order = |slot: &S| S::ALL.iter().position(|candidate| candidate == slot);
    let mut cursors: Vec<&(S, Vec<Vec<Frame>>)> = pack.cursors.iter().collect();
    cursors.sort_by_key(|(slot, _)| order(slot));

    let mut groups: Vec<Group<S>> = Vec::new();
    for (slot, steps) in cursors {
        // A size every step has, which the 1x image can come from.
        let common = steps.first().is_some_and(|first| {
            first.iter().any(|frame| {
                steps
                    .iter()
                    .all(|step| frame_at(step, frame.bitmap.width).is_some())
            })
        });
        if !common {
            warnings.push(Warning::Empty {
                role: slot.name().to_string(),
            });
            continue;
        }
        match groups
            .iter_mut()
            .find(|group| group.steps == steps.as_slice())
        {
            Some(group) => group.roles.push(*slot),
            None => groups.push(Group {
                roles: vec![*slot],
                steps,
                assignment: None,
                name: String::new(),
            }),
        }
    }
    groups
}

/// Gives each group the direct assignment of one of its roles, preferring
/// the one most of its roles accept. An assignment goes to the first group
/// that wants it; later ones claim their roles instead.
fn assign<S: Slot>(groups: &mut [Group<S>]) {
    let mut taken: Vec<Assignment> = Vec::new();
    for group in groups {
        let accepted_by = |assignment: &Assignment| {
            group
                .roles
                .iter()
                .filter(|role| role.sources().contains(assignment))
                .count()
        };
        let mut candidates: Vec<Assignment> = group
            .roles
            .iter()
            .filter_map(|role| role.sources().first().copied())
            .filter(|assignment| !taken.contains(assignment))
            .collect();
        // Stable, so ties keep role order.
        candidates.sort_by_key(|assignment| std::cmp::Reverse(accepted_by(assignment)));

        group.assignment = candidates.first().copied();
        taken.extend(group.assignment);
    }
}

/// Names each cursor after its assignment, so it needs no `assign`. Cursors
/// without one are named after their first role, never after an assignment,
/// which would assign them implicitly.
fn name<S: Slot>(groups: &mut [Group<S>], target: Target) {
    let mut used: Vec<String> = groups
        .iter()
        .filter_map(|group| {
            group
                .assignment
                .map(|assignment| assignment.name().to_string())
        })
        .collect();

    for group in groups {
        if let Some(assignment) = group.assignment {
            group.name = assignment.name().to_string();
            continue;
        }

        let role = group.roles[0].name();
        let base = match role.parse::<Assignment>() {
            Ok(_) => format!("{}-{role}", target.key()),
            Err(_) => role.to_string(),
        };
        let name = std::iter::once(base.clone())
            .chain((2..).map(|index| format!("{base}-{index}")))
            .find(|candidate| !used.contains(candidate))
            .expect("some suffix is free");
        used.push(name.clone());
        group.name = name;
    }
}

/// The roles `group` must claim: those assignments alone would give to
/// another cursor, or to none.
fn claims<S: Slot>(
    groups: &[Group<S>],
    group: &Group<S>,
    target: Target,
) -> IndexMap<String, Roles> {
    let filled_by = |role: S| {
        role.sources().iter().find_map(|source| {
            groups
                .iter()
                .find(|candidate| candidate.assignment == Some(*source))
        })
    };

    let claimed: Vec<String> = group
        .roles
        .iter()
        .filter(|role| filled_by(**role).is_none_or(|filler| filler.name != group.name))
        .map(|role| role.name().to_string())
        .collect();

    match claimed.len() {
        0 => IndexMap::new(),
        1 => IndexMap::from([(target.key().to_string(), Roles::One(claimed[0].clone()))]),
        _ => IndexMap::from([(target.key().to_string(), Roles::Many(claimed))]),
    }
}

/// Writes a cursor's images and returns its definition, less its claims.
fn images<S: Slot>(
    nominal: Option<u32>,
    group: &Group<S>,
    store: &mut dyn ProjectStore,
    warnings: &mut Vec<Warning>,
) -> Result<CursorDef, Error> {
    let cursor = group.name.as_str();
    let animated = group.steps.len() > 1;

    // Sizes every step has, smallest first.
    let mut sizes: Vec<u32> = group.steps[0]
        .iter()
        .map(|frame| frame.bitmap.width)
        .collect();
    sizes.sort();
    sizes.dedup();
    sizes.retain(|&size| {
        let everywhere = group
            .steps
            .iter()
            .all(|step| frame_at(step, size).is_some());
        if !everywhere {
            warnings.push(Warning::MissingSize {
                cursor: cursor.to_string(),
                size,
            });
        }
        everywhere
    });

    // The 1x frames, resampling from the nearest larger size (else the
    // largest) when the pack has none.
    let nominal = nominal.unwrap_or(sizes[0]);
    let base = sizes
        .iter()
        .copied()
        .find(|&size| size >= nominal)
        .or(sizes.last().copied())
        .expect("every step has a frame at some size");
    if base != nominal {
        warnings.push(Warning::Resampled {
            cursor: cursor.to_string(),
            from: base,
        });
    }
    let one_x: Vec<Frame> = group
        .steps
        .iter()
        .map(|step| {
            let frame = frame_at(step, base).expect("sizes are in every step");
            match base == nominal {
                true => frame.clone(),
                false => resample(frame, nominal as f64 / base as f64),
            }
        })
        .collect();

    let width = (group.steps.len() - 1).to_string().len();
    let stem = |index: usize| match animated {
        true => format!("{cursor}/{index:0width$}"),
        false => cursor.to_string(),
    };

    let mut paths = Vec::new();
    for (index, frame) in one_x.iter().enumerate() {
        let path = PathBuf::from(format!("{}.png", stem(index)));
        put_png(store, cursor, path.clone(), &frame.bitmap)?;
        paths.push(path);
    }

    let hotspot = one_x[0].hotspot;
    let mut scales = IndexMap::new();
    for &size in sizes.iter().filter(|&&size| size != nominal) {
        let scale = size as f64 / nominal as f64;
        for (index, step) in group.steps.iter().enumerate() {
            let frame = frame_at(step, size).expect("sizes are in every step");
            let path = PathBuf::from(format!("{}@{scale}x.png", stem(index)));
            put_png(store, cursor, path, &frame.bitmap)?;
        }

        let found = frame_at(&group.steps[0], size)
            .expect("sizes are in every step")
            .hotspot;
        let expected = (hotspot.0 as f64 * scale, hotspot.1 as f64 * scale);
        if (found.0 as f64, found.1 as f64) != expected {
            scales.insert(
                scale.to_string(),
                ScaleDef {
                    hotspot: Some(point(found)),
                    ..ScaleDef::default()
                },
            );
        }
    }

    let durations: Vec<u32> = one_x.iter().map(|frame| frame.duration_ms).collect();
    if durations.iter().any(|duration| *duration != durations[0]) {
        warnings.push(Warning::UniformDuration {
            cursor: cursor.to_string(),
            duration_ms: durations[0],
        });
    }

    let (file, frames, frame_duration) = match animated {
        true => (None, Some(paths), Some(durations[0])),
        false => (paths.pop(), None, None),
    };
    Ok(CursorDef {
        hotspot: Some(point(hotspot)),
        file,
        frames,
        frame_duration,
        scales,
        ..CursorDef::default()
    })
}

/// A step's frame at `width` pixels wide; the first, if several are.
fn frame_at(step: &[Frame], width: u32) -> Option<&Frame> {
    step.iter().find(|frame| frame.bitmap.width == width)
}

fn point((x, y): (u32, u32)) -> Hotspot {
    Hotspot {
        x: x as f64,
        y: y as f64,
    }
}

fn resample(frame: &Frame, factor: f64) -> Frame {
    let scaled = |value: u32| ((value as f64 * factor).round() as u32).max(1);
    let Bitmap {
        width,
        height,
        rgba,
    } = &frame.bitmap;
    let image = RgbaImage::from_raw(*width, *height, rgba.clone()).expect("bitmaps hold RGBA");
    let resized = image::imageops::resize(
        &image,
        scaled(*width),
        scaled(*height),
        FilterType::Lanczos3,
    );
    Frame {
        bitmap: Bitmap {
            width: resized.width(),
            height: resized.height(),
            rgba: resized.into_raw(),
        },
        hotspot: (
            (frame.hotspot.0 as f64 * factor) as u32,
            (frame.hotspot.1 as f64 * factor) as u32,
        ),
        duration_ms: frame.duration_ms,
    }
}

fn put_png(
    store: &mut dyn ProjectStore,
    cursor: &str,
    path: PathBuf,
    bitmap: &Bitmap,
) -> Result<(), Error> {
    let png = encode_png(bitmap).map_err(|source| Error::Png {
        cursor: cursor.to_string(),
        source,
    })?;
    put(store, path, &png)
}

fn read_file(store: &dyn ProjectStore, path: &Path) -> Result<Vec<u8>, Error> {
    store.get(path).map_err(|source| Error::Read {
        path: path.to_path_buf(),
        source,
    })
}

fn put(store: &mut dyn ProjectStore, path: PathBuf, data: &[u8]) -> Result<(), Error> {
    store
        .put(&path, data)
        .map_err(|source| Error::Write { path, source })
}

#[cfg(test)]
mod tests {
    use mkcursor_core::{Assignment as A, macursor, windows, xcursor};

    use super::*;
    use crate::{io::MemoryStore, project::Project, roles};

    /// A `size` square frame filled with `shade`, so images differ by shade.
    fn frame(size: u32, shade: u8, hotspot: (u32, u32), duration_ms: u32) -> Frame {
        Frame {
            bitmap: Bitmap {
                width: size,
                height: size,
                rgba: [shade, 0, 0, 255].repeat((size * size) as usize),
            },
            hotspot,
            duration_ms,
        }
    }

    /// A static cursor at 1x and 2x of a 24 px nominal size.
    fn still(shade: u8) -> Vec<Vec<Frame>> {
        vec![vec![
            frame(24, shade, (2, 3), 0),
            frame(48, shade, (4, 6), 0),
        ]]
    }

    fn pack<S>(target: Target, nominal: u32, cursors: Vec<(S, Vec<Vec<Frame>>)>) -> Pack<S> {
        Pack {
            target,
            nominal: Some(nominal),
            name: "Imported".into(),
            author: "Someone".into(),
            cursors,
        }
    }

    /// Writes the pack, checks the project opens and validates, and that
    /// each of the pack's roles is filled by the cursor holding its images.
    fn written<S: Slot + fmt::Debug>(pack: &Pack<S>) -> (Project, String, Vec<Warning>) {
        let mut store = MemoryStore::new();
        let warnings = write(pack, &mut store).expect("pack is written");
        let manifest =
            String::from_utf8(store.files()[&PathBuf::from(PROJECT_FILE)].clone()).unwrap();
        let project =
            Project::open_with(store).unwrap_or_else(|error| panic!("{error:?}\n{manifest}"));
        roles::validate(&project).unwrap_or_else(|error| panic!("{error}\n{manifest}"));

        let plan = roles::plan(&project, pack.target);
        let filler = |slot: S| {
            plan.iter()
                .find(|row| row.role == slot.name())
                .and_then(|row| row.fill.clone())
                .map(|(cursor, _)| cursor)
                .unwrap_or_else(|| panic!("{slot:?} is filled\n{manifest}"))
        };
        for (slot, steps) in &pack.cursors {
            for (other, other_steps) in &pack.cursors {
                assert_eq!(
                    filler(*slot) == filler(*other),
                    steps == other_steps,
                    "{slot:?} and {other:?} share a cursor only if they share images\n{manifest}"
                );
            }
        }
        (project, manifest, warnings)
    }

    #[test]
    fn roles_come_back_from_every_target() {
        use xcursor::Role as X;
        let (_, manifest, warnings) = written(&pack(
            Target::Xcursor,
            24,
            vec![
                (X::Standard(A::Default), still(1)),
                (X::Standard(A::Wait), still(2)),
                (X::Standard(A::Progress), still(2)),
                (X::Pencil, still(3)),
                (X::Standard(A::NoDrop), still(4)),
                (X::Standard(A::NotAllowed), still(4)),
            ],
        ));
        assert_eq!(warnings, []);
        assert!(manifest.contains("[cursors.pencil]"), "{manifest}");
        assert!(
            manifest.contains("[cursors.pencil.target]\nxcursor = \"pencil\""),
            "{manifest}"
        );

        use windows::Role as W;
        written(&pack(
            Target::Windows,
            32,
            vec![
                (W::Arrow, still(1)),
                (W::Wait, still(2)),
                (W::AppStarting, still(2)),
                (W::Pin, still(3)),
                (W::Help, still(3)),
                (W::Cross, still(4)),
            ],
        ));

        use macursor::Role as M;
        let (_, manifest, _) = written(&pack(
            Target::MaCursor,
            24,
            vec![
                (M::Arrow, still(1)),
                (M::ArrowS, still(1)),
                (M::ArrowCtx, still(2)),
                (M::CtxMenu, still(3)),
                (M::Busy, still(4)),
                (M::Wait, still(5)),
                (M::Poof, still(6)),
            ],
        ));
        // `context-menu` goes to the first role wanting it; the other is
        // named so it isn't assigned implicitly.
        assert!(
            manifest.contains("[cursors.macursor-context-menu]"),
            "{manifest}"
        );
    }

    #[test]
    fn shared_images_take_the_assignment_most_roles_accept() {
        use windows::Role as W;
        let (project, manifest, _) = written(&pack(
            Target::Windows,
            32,
            vec![(W::AppStarting, still(2)), (W::Wait, still(2))],
        ));
        // Both roles accept `progress`, so no claims are needed.
        assert_eq!(project.cursors.keys().collect::<Vec<_>>(), ["progress"]);
        assert!(!manifest.contains("target."), "{manifest}");
    }

    #[test]
    fn writes_scales_frames_and_hotspots() {
        use xcursor::Role as X;
        let animated = vec![
            vec![
                frame(24, 1, (2, 3), 50),
                frame(36, 1, (3, 5), 50),
                frame(48, 1, (5, 6), 50),
            ],
            vec![
                frame(24, 2, (2, 3), 50),
                frame(36, 2, (3, 5), 50),
                frame(48, 2, (5, 6), 50),
            ],
        ];
        let mut store = MemoryStore::new();
        let warnings = write(
            &pack(Target::Xcursor, 24, vec![(X::Standard(A::Wait), animated)]),
            &mut store,
        )
        .unwrap();
        assert_eq!(warnings, []);

        let mut files: Vec<String> = store
            .files()
            .keys()
            .map(|path| path.to_string_lossy().replace('\\', "/"))
            .collect();
        files.sort();
        assert_eq!(
            files,
            [
                "mkcursor.toml",
                "wait/0.png",
                "wait/0@1.5x.png",
                "wait/0@2x.png",
                "wait/1.png",
                "wait/1@1.5x.png",
                "wait/1@2x.png",
            ]
        );

        let manifest =
            String::from_utf8(store.files()[&PathBuf::from(PROJECT_FILE)].clone()).unwrap();
        assert_eq!(
            manifest,
            "version = 0\nname = \"Imported\"\nauthor = \"Someone\"\n\n\
             [cursors.wait]\nhotspot = [2.0, 3.0]\nframes = [\"wait/0.png\", \"wait/1.png\"]\nframe-duration = 50\n\n\
             [cursors.wait.scales.\"1.5\"]\nhotspot = [3.0, 5.0]\n\n\
             [cursors.wait.scales.2]\nhotspot = [5.0, 6.0]\n"
        );

        let project = Project::open_with(store).unwrap();
        let scales: Vec<f64> = project.cursors["wait"]
            .scales
            .iter()
            .map(|scaled| scaled.scale)
            .collect();
        assert_eq!(scales, [1.5, 2.0]);
    }

    #[test]
    fn warns_about_what_the_project_cant_hold() {
        use xcursor::Role as X;
        let cases = [
            (
                "uneven durations",
                vec![
                    vec![frame(24, 1, (0, 0), 30)],
                    vec![frame(24, 2, (0, 0), 60)],
                ],
                vec![Warning::UniformDuration {
                    cursor: "default".into(),
                    duration_ms: 30,
                }],
            ),
            (
                "a size only one frame has",
                vec![
                    vec![frame(24, 1, (0, 0), 30), frame(32, 1, (0, 0), 30)],
                    vec![frame(24, 2, (0, 0), 30)],
                ],
                vec![Warning::MissingSize {
                    cursor: "default".into(),
                    size: 32,
                }],
            ),
            (
                "no image at the nominal size",
                vec![vec![frame(32, 1, (4, 4), 0), frame(64, 1, (8, 8), 0)]],
                vec![Warning::Resampled {
                    cursor: "default".into(),
                    from: 32,
                }],
            ),
            (
                "no images",
                vec![vec![]],
                vec![Warning::Empty {
                    role: "default".into(),
                }],
            ),
            (
                "no size every frame has",
                vec![
                    vec![frame(24, 1, (0, 0), 30)],
                    vec![frame(32, 2, (0, 0), 30)],
                ],
                vec![Warning::Empty {
                    role: "default".into(),
                }],
            ),
        ];
        for (description, steps, expected) in cases {
            let mut store = MemoryStore::new();
            let warnings = write(
                &pack(Target::Xcursor, 24, vec![(X::Standard(A::Default), steps)]),
                &mut store,
            )
            .expect(description);
            assert_eq!(warnings, expected, "{description}");
            Project::open_with(store).unwrap_or_else(|error| panic!("{description}: {error:?}"));
        }
    }

    #[test]
    fn resamples_a_missing_nominal_size() {
        use xcursor::Role as X;
        let mut store = MemoryStore::new();
        write(
            &pack(
                Target::Xcursor,
                24,
                vec![(X::Standard(A::Default), vec![vec![frame(48, 1, (8, 8), 0)]])],
            ),
            &mut store,
        )
        .unwrap();
        let project = Project::open_with(store).unwrap();
        let cursor = &project.cursors["default"];
        assert_eq!(cursor.hotspot, crate::cursor::Hotspot::new(4.0, 4.0));
        assert_eq!(cursor.scales.len(), 1, "the 48 px image is 2x");
    }

    #[test]
    fn warnings_read_as_sentences() {
        let cases = [
            (
                Warning::UniformDuration {
                    cursor: "wait".into(),
                    duration_ms: 50,
                },
                "`wait` has uneven frame durations; every frame now lasts 50 ms",
            ),
            (
                Warning::Resampled {
                    cursor: "wait".into(),
                    from: 32,
                },
                "`wait` has no image at the target's 100% size; it was resampled from 32 px",
            ),
            (
                Warning::MissingSize {
                    cursor: "wait".into(),
                    size: 48,
                },
                "`wait` is left without its 48 px images: only some frames have one",
            ),
            (
                Warning::Empty {
                    role: "wait".into(),
                },
                "`wait` is skipped: it has no images",
            ),
            (
                Warning::Skipped {
                    file: "notes.txt".into(),
                    reason: "not Xcursor data".into(),
                },
                "`notes.txt` is skipped: not Xcursor data",
            ),
            (
                Warning::Differs {
                    file: "left_ptr".into(),
                    kept: "default".into(),
                },
                "`left_ptr` is skipped: it fills the same role as `default` with different images",
            ),
        ];
        for (warning, expected) in cases {
            assert_eq!(warning.to_string(), expected);
        }
    }
}
