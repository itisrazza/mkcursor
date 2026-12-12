//! The Cursors view: the project's cursors, their art at any zoom with the
//! hotspot and crop drawn over it, and every setting the project file holds.

use std::{path::PathBuf, rc::Rc, str::FromStr};

use leptos::{prelude::*, task::spawn_local};
use mkcursor::{
    core::{
        Assignment,
        project::{CursorDef, Hotspot as CorePoint, Roles, ScaleDef},
    },
    cursor::{Cursor, Display, Hotspot},
    export::{Rendition, renditions},
    render::{Artwork, encode_png},
    target::Target,
};
use web_sys::MouseEvent;

use crate::{
    files, host,
    state::{Analysis, Ctx, Problem},
};

/// Targets whose roles can be claimed with `target.<key>`.
const CLAIMABLE: &[Target] = &[Target::Windows, Target::MaCursor, Target::Xcursor];

/// The first image of a cursor's 1x art.
fn first_image(cursor: &Cursor) -> Option<PathBuf> {
    cursor.display.paths().first().map(|path| (*path).clone())
}

fn path_key(path: &std::path::Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// An object URL for a project image.
fn image_url(ctx: Ctx, path: &str) -> Option<String> {
    ctx.session.with_untracked(|session| {
        let session = session.as_ref()?;
        let data = session.files.get(path)?;
        Some(files::file_url(path, data))
    })
}

/// Whether every frame is an SVG, which renders sharp at any size rather
/// than being drawn for one scale.
fn is_vector(display: &Display) -> bool {
    display.paths().iter().all(|path| {
        path.extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("svg"))
    })
}

/// The label for a cursor's own image: SVGs scale themselves.
fn base_label(display: &Display) -> &'static str {
    if is_vector(display) { "Auto" } else { "1×" }
}

fn number(value: f64) -> String {
    let rounded = (value * 1000.0).round() / 1000.0;
    format!("{rounded}")
}

fn hotspot_text(hotspot: Hotspot) -> String {
    format!("{}, {}", number(hotspot.x), number(hotspot.y))
}

fn core_point(hotspot: Hotspot) -> CorePoint {
    CorePoint {
        x: hotspot.x,
        y: hotspot.y,
    }
}

fn edit_metadata(ctx: Ctx, edit: impl FnOnce(&mut mkcursor::project::Metadata)) {
    ctx.change(move |project| {
        edit(&mut project.metadata);
        Ok(Vec::new())
    });
}

/// Sets the hotspot of the image drawn for the scale `key`, or `None` to
/// go back to the 1x hotspot times the scale.
fn set_scale_hotspot(ctx: Ctx, cursor: &str, key: String, hotspot: Option<Hotspot>) {
    ctx.edit_cursor(cursor, move |cursor| {
        let entry = cursor.scales.entry(key.clone()).or_default();
        entry.hotspot = hotspot.map(core_point);
        if *entry == ScaleDef::default() {
            cursor.scales.shift_remove(&key);
        }
    });
}

/// Sets the roles a cursor claims on `target`; none removes the claim.
pub fn set_claims(cursor: &mut CursorDef, target: Target, mut roles: Vec<String>) {
    let key = target.key().to_string();
    match roles.len() {
        0 => {
            cursor.target.shift_remove(&key);
        }
        1 => {
            cursor.target.insert(key, Roles::One(roles.remove(0)));
        }
        _ => {
            cursor.target.insert(key, Roles::Many(roles));
        }
    }
}

#[component]
pub fn Editor() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let canvas = CanvasState::new();
    provide_context(canvas);

    // Keep a cursor selected while there are any.
    Effect::new(move |_| {
        let names: Vec<String> = ctx
            .analysis
            .with(|analysis| {
                analysis
                    .as_ref()
                    .map(|a| a.definitions.keys().cloned().collect())
            })
            .unwrap_or_default();
        let selected = ctx.selected.get_untracked();
        if selected.as_ref().is_none_or(|name| !names.contains(name)) {
            ctx.selected.set(names.first().cloned());
        }
    });

    view! {
        <div class="editor">
            <aside class="panel left">
                <ProjectFields/>
                <CursorList/>
            </aside>
            <section class="centre">
                <Canvas/>
            </section>
            <aside class="panel right">
                <Inspector/>
            </aside>
            <BottomPanel/>
        </div>
    }
}

#[component]
fn ProjectFields() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let field = move |get: fn(&mkcursor::project::Metadata) -> String| {
        move || {
            ctx.analysis.with(|analysis| {
                analysis
                    .as_ref()
                    .and_then(|analysis| analysis.metadata.as_ref())
                    .map(get)
                    .unwrap_or_default()
            })
        }
    };
    view! {
        <div class="section-title bar">"Project"</div>
        <div class="fields">
            <label for="project-name">"Name"</label>
            <input id="project-name" class="input" prop:value=field(|m| m.name.clone())
                on:change=move |ev| { let value = event_target_value(&ev); edit_metadata(ctx, |m| m.name = value) }/>
            <label for="project-author">"Author"</label>
            <input id="project-author" class="input" prop:value=field(|m| m.author.clone())
                on:change=move |ev| { let value = event_target_value(&ev); edit_metadata(ctx, |m| m.author = value) }/>
            <label for="project-license">"Licence"</label>
            <input id="project-license" class="input" prop:value=field(|m| m.license.clone().unwrap_or_default())
                on:change=move |ev| {
                    let value = event_target_value(&ev);
                    edit_metadata(ctx, |m| m.license = (!value.is_empty()).then_some(value))
                }/>
        </div>
    }
}

#[derive(Clone, PartialEq)]
struct ListRow {
    name: String,
    assign: String,
    hotspot: String,
    image: Option<String>,
    targets: Vec<(Target, bool)>,
    error: bool,
}

fn list_rows(analysis: &Analysis) -> Vec<ListRow> {
    analysis
        .definitions
        .iter()
        .map(|(name, definition)| {
            let cursor = analysis.cursors.get(name);
            let filled = analysis.targets_of(name);
            ListRow {
                name: name.clone(),
                assign: cursor
                    .and_then(|cursor| cursor.assignment)
                    .map(|assignment| assignment.name().to_string())
                    .unwrap_or_else(|| "no assign".into()),
                hotspot: definition
                    .hotspot
                    .map(|h| format!("{},{}", number(h.x), number(h.y)))
                    .unwrap_or_else(|| "0,0".into()),
                image: cursor.and_then(first_image).map(|path| path_key(&path)),
                targets: Target::ALL
                    .iter()
                    .map(|&target| (target, filled.contains(&target)))
                    .collect(),
                error: analysis
                    .problems
                    .iter()
                    .any(|problem| problem.error && problem.cursor.as_deref() == Some(name)),
            }
        })
        .collect()
}

#[component]
fn CursorList() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let filter = RwSignal::new(String::new());
    let adding = RwSignal::new(false);

    let rows = move || {
        let filter = filter.get().to_lowercase();
        ctx.analysis
            .with(|analysis| analysis.as_ref().map(|analysis| list_rows(analysis)))
            .unwrap_or_default()
            .into_iter()
            .filter(|row| {
                filter.is_empty() || row.name.contains(&filter) || row.assign.contains(&filter)
            })
            .collect::<Vec<_>>()
    };
    let count = move || {
        ctx.analysis
            .with(|a| a.as_ref().map_or(0, |a| a.definitions.len()))
    };

    view! {
        <div class="section-title bar">
            "Cursors · "{count}
            <span class="spacer"></span>
            <input class="input small" placeholder="Filter" aria-label="Filter cursors"
                prop:value=filter on:input=move |ev| filter.set(event_target_value(&ev))/>
            <button class="link" on:click=move |_| adding.update(|a| *a = !*a)>"+ Cursor"</button>
        </div>
        <Show when=move || adding.get()>
            <AddCursor done=move || adding.set(false)/>
        </Show>
        <div class="list-head cursor-row">
            <span></span><span>"name · assign"</span><span>"hotspot"</span><span title="Windows, MaCursor, Xcursor, Web">"W M X Web"</span>
        </div>
        <div class="list">
            <For each=rows key=|row| (row.name.clone(), row.assign.clone(), row.hotspot.clone(), row.image.clone(), row.targets.clone(), row.error)
                children=move |row| {
                    let name = row.name.clone();
                    let selected_name = row.name.clone();
                    let image = row.image.as_deref().and_then(|path| image_url(ctx, path));
                    view! {
                        <button class="cursor-row row"
                            class:selected=move || ctx.selected.get().as_deref() == Some(selected_name.as_str())
                            on:click=move |_| ctx.selected.set(Some(name.clone()))>
                            <span class="thumb checker">{image.map(|src| view! { <img src=src alt=""/> })}</span>
                            <span class="names">
                                <span class="strong ellipsis">{row.name.clone()}{row.error.then_some(" ⚠")}</span>
                                <span class="mono small muted">{row.assign.clone()}</span>
                            </span>
                            <span class="mono small">{row.hotspot.clone()}</span>
                            <span class="dots">
                                {row.targets.iter().map(|(target, filled)| view! {
                                    <span class="dot" class:filled=*filled title=format!("{}: {}", target.name(), if *filled { "built" } else { "no role" })>
                                        {if *filled { "●" } else { "○" }}
                                    </span>
                                }).collect_view()}
                            </span>
                        </button>
                    }
                }/>
        </div>
        <div class="legend muted small">"● built  ○ no role on that target"</div>
    }
}

#[component]
fn AddCursor(done: impl Fn() + Copy + Send + Sync + 'static) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let name = RwSignal::new(String::new());
    let image = RwSignal::new(String::new());
    let images = move || {
        ctx.session
            .with(|session| session.as_ref().map(|s| s.images()))
            .unwrap_or_default()
    };
    let add = move |_| {
        let name_value = name.get_untracked().trim().to_string();
        let image_value = image.get_untracked();
        let finds_itself = image_value == format!("{name_value}.svg")
            || image_value == format!("{name_value}.png");
        let added = name_value.clone();
        ctx.change(move |project| {
            let file =
                (!image_value.is_empty() && !finds_itself).then(|| PathBuf::from(image_value));
            project.add_cursor(
                &added,
                CursorDef {
                    file,
                    ..CursorDef::default()
                },
            )?;
            Ok(Vec::new())
        });
        ctx.selected.set(Some(name_value));
        done();
    };
    view! {
        <div class="add-cursor fields">
            <label for="new-cursor">"Name"</label>
            <input id="new-cursor" class="input mono" placeholder="e.g. pointer"
                prop:value=name on:input=move |ev| {
                    let value = event_target_value(&ev);
                    if image.get_untracked().is_empty()
                        && let Some(found) = images().into_iter().find(|path| path.starts_with(&format!("{value}.")))
                    {
                        image.set(found);
                    }
                    name.set(value);
                }/>
            <label for="new-cursor-image">"Image"</label>
            <select id="new-cursor-image" class="input" prop:value=image on:change=move |ev| image.set(event_target_value(&ev))>
                <option value="">"<name>.svg or .png"</option>
                {move || images().into_iter().map(|path| view! { <option value=path.clone()>{path.clone()}</option> }).collect_view()}
            </select>
            <span></span>
            <div class="row-buttons">
                <button class="button primary" on:click=add disabled=move || name.get().trim().is_empty()>"Add cursor"</button>
                <button class="button" on:click=move |_| done()>"Cancel"</button>
            </div>
        </div>
    }
}

/// What the canvas shows and how.
#[derive(Clone, Copy)]
struct CanvasState {
    /// Screen pixels per source unit; 0 fits the art to the canvas.
    zoom: RwSignal<f64>,
    grid: RwSignal<bool>,
    crop: RwSignal<bool>,
    hotspot: RwSignal<bool>,
    /// Which image: 0 for 1x, else the cursor's `scales` entry before it.
    scale: RwSignal<usize>,
    frame: RwSignal<usize>,
    playing: RwSignal<bool>,
    picking: RwSignal<bool>,
    pointer: RwSignal<Option<(f64, f64)>>,
    /// Which target's image the canvas shows, by its index in
    /// [`renditions`]; `None` shows the art itself.
    preview: RwSignal<Option<(Target, usize)>>,
}

impl CanvasState {
    fn new() -> Self {
        Self {
            zoom: RwSignal::new(0.0),
            grid: RwSignal::new(true),
            crop: RwSignal::new(true),
            hotspot: RwSignal::new(true),
            scale: RwSignal::new(0),
            frame: RwSignal::new(0),
            playing: RwSignal::new(false),
            picking: RwSignal::new(false),
            pointer: RwSignal::new(None),
            preview: RwSignal::new(None),
        }
    }
}

/// The image shown for the selected cursor, scale and frame.
#[derive(Clone, PartialEq)]
struct Shown {
    cursor: String,
    path: String,
    url: Option<String>,
    /// The image's scale: its pixels per source unit.
    scale: f64,
    /// The key to edit its hotspot under, for scales other than 1x.
    scale_key: Option<String>,
    /// In source units.
    width: f64,
    height: f64,
    /// In source units.
    hotspot: Hotspot,
    /// The crop, in source units.
    bounds: Option<(f64, f64, f64, f64)>,
    frames: usize,
    scales: Vec<String>,
}

/// The key a scale goes under in the project file, as written there if it
/// is.
fn scale_key(definition: Option<&CursorDef>, scale: f64) -> String {
    definition
        .and_then(|definition| {
            definition
                .scales
                .keys()
                .find(|key| {
                    key.parse::<f64>()
                        .is_ok_and(|value| (value - scale).abs() < 1e-6)
                })
                .cloned()
        })
        .unwrap_or_else(|| number(scale))
}

fn shown(ctx: Ctx, canvas: CanvasState) -> Option<Shown> {
    let name = ctx.selected.get()?;
    let scale_index = canvas.scale.get();
    let frame = canvas.frame.get();
    ctx.analysis.with(|analysis| {
        let analysis = analysis.as_ref()?;
        let cursor = analysis.cursors.get(&name)?;
        let definition = analysis.definitions.get(&name);

        let (scale, display, hotspot) = match scale_index
            .checked_sub(1)
            .and_then(|i| cursor.scales.get(i))
        {
            Some(scaled) => (scaled.scale, &scaled.display, scaled.hotspot),
            None => (1.0, &cursor.display, cursor.hotspot),
        };
        let paths = display.paths();
        let path = paths.get(frame.min(paths.len().saturating_sub(1)))?;
        let key = path_key(path);
        let (width, height) = analysis.sizes.get(&key).copied().unwrap_or((48.0, 48.0));
        let bounds = analysis.artwork.get(&name).map(|artwork| {
            (
                artwork.bounds.x,
                artwork.bounds.y,
                artwork.bounds.width,
                artwork.bounds.height,
            )
        });

        Some(Shown {
            cursor: name.clone(),
            url: image_url(ctx, &key),
            path: key,
            scale,
            scale_key: (scale_index > 0).then(|| scale_key(definition, scale)),
            width: width / scale,
            height: height / scale,
            hotspot: Hotspot::new(hotspot.x / scale, hotspot.y / scale),
            bounds,
            frames: paths.len(),
            scales: std::iter::once(base_label(&cursor.display).to_string())
                .chain(
                    cursor
                        .scales
                        .iter()
                        .map(|scaled| format!("{}×", number(scaled.scale))),
                )
                .collect(),
        })
    })
}

#[component]
fn Canvas() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let canvas = expect_context::<CanvasState>();

    // A new cursor starts at 1x, first frame.
    Effect::new(move |_| {
        ctx.selected.track();
        canvas.scale.set(0);
        canvas.frame.set(0);
        canvas.playing.set(false);
        canvas.picking.set(false);
    });

    // Plays animations at their own pace.
    Effect::new(move |previous: Option<Option<IntervalHandle>>| {
        if let Some(Some(handle)) = previous {
            handle.clear();
        }
        if !canvas.playing.get() {
            return None;
        }
        let duration = ctx.selected.with_untracked(|name| {
            ctx.analysis.with_untracked(|analysis| {
                let cursor = analysis.as_ref()?.cursors.get(name.as_ref()?)?;
                match &cursor.display {
                    Display::Animated(frames) => {
                        frames.first().map(|frame| frame.duration_ms as u64)
                    }
                    Display::Static(_) => None,
                }
            })
        })?;
        set_interval_with_handle(
            move || {
                let count = shown(ctx, canvas).map_or(1, |shown| shown.frames.max(1));
                canvas.frame.update(|frame| *frame = (*frame + 1) % count);
            },
            std::time::Duration::from_millis(duration.max(16)),
        )
        .ok()
    });

    let shown = Memo::new(move |_| shown(ctx, canvas));

    // Picking a hotspot needs the art itself.
    Effect::new(move |_| {
        if canvas.picking.get() {
            canvas.preview.set(None);
        }
    });

    // Rendered only while chosen, and again as the cursor changes.
    let preview = Memo::new(move |previous: Option<&Option<Preview>>| {
        if let Some(Some(previous)) = previous {
            files::revoke(&previous.url);
        }
        let (target, index) = canvas.preview.get()?;
        let name = ctx.selected.get()?;
        let frame = canvas.frame.get();
        ctx.analysis.with(|analysis| {
            let artwork = analysis.as_ref()?.artwork.get(&name)?;
            render_preview(artwork, target, index, frame)
        })
    });

    // What's on the canvas, in its own units: source units for the art,
    // pixels for a preview.
    let extent = move || match preview.get() {
        Some(preview) => Some(preview.size as f64),
        None => shown.with(|shown| shown.as_ref().map(|s| s.width.max(s.height))),
    };
    let zoom = move || {
        let zoom = canvas.zoom.get();
        if zoom > 0.0 {
            return zoom;
        }
        extent().map_or(8.0, |extent| {
            (440.0 / extent.max(1.0)).floor().clamp(1.0, 32.0)
        })
    };

    let units = move |event: &MouseEvent| {
        let zoom = zoom();
        (
            event.offset_x() as f64 / zoom,
            event.offset_y() as f64 / zoom,
        )
    };
    let click = move |event: MouseEvent| {
        if !canvas.picking.get_untracked() {
            return;
        }
        let Some(shown) = shown.get_untracked() else {
            return;
        };
        let (x, y) = units(&event);
        // Hotspots land on half units, the middle of a pixel at 1x.
        let snap = |value: f64| (value * shown.scale * 2.0).floor() / 2.0;
        let hotspot = Hotspot::new(snap(x), snap(y));
        let name = shown.cursor.clone();
        match shown.scale_key {
            None => ctx.edit_cursor(&name, |cursor| cursor.hotspot = Some(core_point(hotspot))),
            Some(key) => set_scale_hotspot(ctx, &name, key, Some(hotspot)),
        }
        canvas.picking.set(false);
    };

    let checkbox = move |label: &'static str, signal: RwSignal<bool>, disabled: Signal<bool>| {
        view! {
            <label class="check" class:disabled=disabled><input type="checkbox" prop:checked=signal disabled=disabled on:change=move |ev| signal.set(event_target_checked(&ev))/>{label}</label>
        }
    };
    let previewing = Signal::derive(move || canvas.preview.get().is_some());
    // Every target's sizes, the same for every cursor in the set.
    let options = Memo::new(move |_| {
        let name = ctx.selected.get();
        ctx.analysis.with(|analysis| {
            let artwork = analysis.as_ref()?.artwork.get(name.as_ref()?)?;
            Some(
                Target::ALL
                    .iter()
                    .map(|&target| (target, renditions(target, artwork)))
                    .collect::<Vec<_>>(),
            )
        })
    });

    // The hotspot's crosshair and label, at `x`, `y` on screen.
    let hotspot_marks = move |x: f64, y: f64, label: String| {
        view! {
            <div class="hotspot-line vertical" style=format!("left:{x}px")></div>
            <div class="hotspot-line horizontal" style=format!("top:{y}px")></div>
            <div class="hotspot-ring" style=format!("left:{x}px;top:{y}px")></div>
            <span class="hotspot-label mono" style=format!("left:{}px;top:{}px", x + 10.0, y - 22.0)>{label}</span>
        }
    };

    view! {
        <div class="canvas-toolbar">
            <span class="muted">"Scale"</span>
            <div class="segmented">
                {move || shown.get().map(|shown| shown.scales).unwrap_or_default().into_iter().enumerate().map(|(index, label)| view! {
                    <button class="segment" class:active=move || canvas.scale.get() == index && !previewing.get()
                        disabled=previewing
                        on:click=move |_| { canvas.scale.set(index); canvas.frame.set(0); }>{label}</button>
                }).collect_view()}
            </div>
            <Show when=move || shown.with(|s| s.as_ref().is_some_and(|s| s.frames > 1))>
                <span class="muted">"Frame"</span>
                <button class="button" on:click=move |_| canvas.playing.update(|p| *p = !*p)>
                    {move || if canvas.playing.get() { "Pause" } else { "Play" }}
                </button>
                <span class="mono small">{move || shown.with(|s| s.as_ref().map(|s| format!("{} / {}", canvas.frame.get() + 1, s.frames)))}</span>
            </Show>
            <span class="separator"></span>
            {checkbox("Grid", canvas.grid, Signal::stored(false))}
            {checkbox("Crop", canvas.crop, previewing)}
            {checkbox("Hotspot", canvas.hotspot, Signal::stored(false))}
            <span class="spacer"></span>
            <label class="muted" for="preview">"Preview as"</label>
            <select id="preview" class="input"
                prop:value=move || canvas.preview.get().map_or("source".to_string(), |(target, index)| format!("{}:{index}", target.key()))
                on:change=move |ev| canvas.preview.set(parse_preview(&event_target_value(&ev)))>
                <option value="source">"Source"</option>
                {move || options.get().unwrap_or_default().into_iter().map(|(target, renditions)| view! {
                    <optgroup label=target.name()>
                        {renditions.into_iter().enumerate().map(|(index, rendition)| view! {
                            <option value=format!("{}:{index}", target.key())>{rendition_label(target, &rendition)}</option>
                        }).collect_view()}
                    </optgroup>
                }).collect_view()}
            </select>
            <label class="muted" for="zoom">"Zoom"</label>
            <select id="zoom" class="input" on:change=move |ev| canvas.zoom.set(event_target_value(&ev).parse().unwrap_or(0.0))>
                <option value="0">"Fit"</option>
                {[1.0, 2.0, 4.0, 8.0, 10.0, 16.0, 24.0, 32.0].into_iter().map(|zoom| view! {
                    <option value=zoom.to_string()>{format!("{}%", zoom * 100.0)}</option>
                }).collect_view()}
            </select>
        </div>
        <div class="canvas-area">
            {move || {
                let zoom = zoom();
                let grid = canvas.grid.get() && zoom >= 4.0;
                let stage = move |side: (f64, f64), art: AnyView, marks: AnyView| view! {
                    <div class="stage checker" class:picking=move || canvas.picking.get()
                        style=format!("width:{}px;height:{}px", side.0, side.1)
                        on:click=click
                        on:mousemove=move |ev| canvas.pointer.set(Some(units(&ev)))
                        on:mouseleave=move |_| canvas.pointer.set(None)>
                        {art}
                        <Show when=move || grid>
                            <div class="pixel-grid" style=format!("background-size:{zoom}px {zoom}px")></div>
                        </Show>
                        {marks}
                    </div>
                };
                match (preview.get(), shown.get()) {
                    (_, None) => view! { <p class="empty">"Select a cursor, or fix the problems below to see its art."</p> }.into_any(),
                    (Some(preview), Some(shown)) => {
                        let side = preview.size as f64 * zoom;
                        let art = view! {
                            <img class="art" src=preview.url.clone() alt=format!("{} as rendered", shown.cursor)
                                style=format!("width:{side}px;height:{side}px")/>
                        }.into_any();
                        let (x, y) = preview.hotspot;
                        let marks = canvas.hotspot.get()
                            .then(|| hotspot_marks(x as f64 * zoom, y as f64 * zoom, format!("hotspot {x}, {y}")))
                            .into_any();
                        stage((side, side), art, marks).into_any()
                    }
                    (None, Some(shown)) => {
                        let width = shown.width * zoom;
                        let height = shown.height * zoom;
                        let art = shown.url.clone().map(|src| view! {
                            <img class="art" src=src alt=format!("{}, {}", shown.cursor, shown.path)
                                style=format!("width:{width}px;height:{height}px")/>
                        }).into_any();
                        let crop = canvas.crop.get().then(|| shown.bounds.map(|(x, y, w, h)| view! {
                            <div class="crop" style=format!("left:{}px;top:{}px;width:{}px;height:{}px", x * zoom, y * zoom, w * zoom, h * zoom)>
                                <span class="crop-label mono">{format!("crop {}×{}", number(w), number(h))}</span>
                            </div>
                        }));
                        let hotspot = canvas.hotspot.get().then(|| hotspot_marks(
                            shown.hotspot.x * zoom,
                            shown.hotspot.y * zoom,
                            format!("hotspot {}", hotspot_text(Hotspot::new(shown.hotspot.x * shown.scale, shown.hotspot.y * shown.scale))),
                        ));
                        stage((width, height), art, view! { {crop} {hotspot} }.into_any()).into_any()
                    }
                }
            }}
        </div>
        <div class="canvas-status mono small">
            {move || match (preview.get(), shown.get()) {
                (_, None) => String::new(),
                (Some(preview), Some(_)) => format!(
                    "{} {} × {} px at {}% display scaling, as the target writes it",
                    preview.target.name(), preview.size, preview.size, percent(preview.scaling),
                ),
                (None, Some(shown)) => format!(
                    "{} · {} × {} units{}",
                    shown.path, number(shown.width), number(shown.height),
                    if shown.path.ends_with(".svg") { " · SVG, re-rendered per size" } else { "" },
                ),
            }}
            <span class="spacer"></span>
            <span>{move || canvas.pointer.get().map(|(x, y)| {
                let unit = if previewing.get() { "px" } else { "" };
                format!("pointer {}, {}{unit}", number(x.floor()), number(y.floor()))
            })}</span>
            <span>{move || format!("{}%", zoom() * 100.0)}</span>
        </div>
    }
}

/// A display scaling as people set it: 1.0 is 100%.
fn percent(scaling: f64) -> String {
    format!("{}", (scaling * 100.0).round())
}

fn rendition_label(target: Target, rendition: &Rendition) -> String {
    format!(
        "{} {} px · {}%",
        target.name(),
        rendition.size,
        percent(rendition.scaling)
    )
}

/// Reads an option of the "Preview as" list: `<target key>:<index>`.
fn parse_preview(value: &str) -> Option<(Target, usize)> {
    let (key, index) = value.split_once(':')?;
    let target = Target::ALL
        .iter()
        .copied()
        .find(|target| target.key() == key)?;
    Some((target, index.parse().ok()?))
}

/// A cursor as a target writes it, at real size.
#[derive(Clone, PartialEq)]
struct Preview {
    target: Target,
    size: u32,
    scaling: f64,
    /// In pixels.
    hotspot: (u32, u32),
    url: String,
}

fn render_preview(
    artwork: &Artwork,
    target: Target,
    index: usize,
    frame: usize,
) -> Option<Preview> {
    let rendition = *renditions(target, artwork).get(index)?;
    let frames = rendition.render(artwork);
    let frame = frames.get(frame.min(frames.len().saturating_sub(1)))?;
    let png = encode_png(&frame.bitmap).ok()?;
    Some(Preview {
        target,
        size: rendition.size,
        scaling: rendition.scaling,
        hotspot: frame.hotspot,
        url: files::object_url(&png, "image/png"),
    })
}

#[component]
fn Inspector() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    move || {
        let Some(name) = ctx.selected.get() else {
            return view! { <p class="empty">"No cursor selected."</p> }.into_any();
        };
        let analysis = ctx.analysis.get();
        let Some(analysis) = analysis else {
            return ().into_any();
        };
        view! { <CursorInspector name=name analysis=analysis/> }.into_any()
    }
}

#[component]
fn CursorInspector(name: String, analysis: Rc<Analysis>) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let canvas = expect_context::<CanvasState>();
    let Some(definition) = analysis.definitions.get(&name) else {
        return ().into_any();
    };
    let cursor = analysis.cursors.get(&name).cloned();
    let images = ctx
        .session
        .with_untracked(|session| session.as_ref().map(|s| s.images()))
        .unwrap_or_default();
    let folder = ctx
        .session
        .with_untracked(|session| session.as_ref().and_then(|s| s.folder().cloned()));

    let assign = definition
        .assign
        .map(|a| a.name().to_string())
        .unwrap_or_default();
    let from_name = Assignment::from_str(&name).ok();
    let hotspot = definition
        .hotspot
        .map(|h| Hotspot::new(h.x, h.y))
        .unwrap_or_default();
    let animated = definition.frames.is_some();
    let duration = definition.frame_duration;
    let frames: Vec<String> = definition
        .frames
        .iter()
        .flatten()
        .map(|path| path_key(path))
        .collect();
    let file = definition.file.as_deref().map(path_key);
    let resolved = cursor
        .as_ref()
        .and_then(first_image)
        .map(|path| path_key(&path));
    let after_crop = analysis
        .artwork
        .get(&name)
        .map(|artwork| artwork.hotspot_at(1.0))
        .map(|(x, y)| format!("after crop: {}, {} px at 1×", number(x), number(y)));

    // Each handler edits this cursor by name.
    let n = name.clone();
    let rename = move |ev| {
        let to = event_target_value(&ev).trim().to_string();
        let from = n.clone();
        let renamed = to.clone();
        ctx.change(move |project| {
            project.rename_cursor(&from, &renamed)?;
            Ok(Vec::new())
        });
        if ctx
            .analysis
            .with_untracked(|a| a.as_ref().is_some_and(|a| a.cursors.contains_key(&to)))
        {
            ctx.selected.set(Some(to));
        }
    };
    let n = name.clone();
    let set_assign = move |ev| {
        let value = event_target_value(&ev);
        let assignment = Assignment::from_str(&value).ok();
        ctx.edit_cursor(&n, |cursor| cursor.assign = assignment);
    };
    let n = name.clone();
    let set_file = move |ev| {
        let value = event_target_value(&ev);
        ctx.edit_cursor(&n, |cursor| {
            cursor.file = (!value.is_empty()).then(|| PathBuf::from(value))
        });
    };
    let n = name.clone();
    let set_hotspot = move |axis: usize, value: String| {
        let Ok(value) = value.trim().parse::<f64>() else {
            return;
        };
        let mut hotspot = hotspot;
        if axis == 0 {
            hotspot.x = value
        } else {
            hotspot.y = value
        }
        ctx.edit_cursor(&n, |cursor| cursor.hotspot = Some(core_point(hotspot)));
    };
    let set_x = set_hotspot.clone();
    let set_y = set_hotspot;

    let n = name.clone();
    let first = resolved.clone().unwrap_or_default();
    let make_animated = move |_| {
        let first = PathBuf::from(&first);
        ctx.edit_cursor(&n, |cursor| {
            cursor.file = None;
            cursor.frames = Some(vec![first]);
        });
    };
    let n = name.clone();
    let first_frame = frames.first().cloned().unwrap_or_default();
    let make_static = move |_| {
        let first = PathBuf::from(&first_frame);
        ctx.edit_cursor(&n, |cursor| {
            cursor.frames = None;
            cursor.frame_duration = None;
            cursor.file = Some(first);
        });
    };
    let n = name.clone();
    let set_duration = move |ev| {
        let value = event_target_value(&ev).trim().parse::<u32>().ok();
        ctx.edit_cursor(&n, |cursor| cursor.frame_duration = value);
    };
    let n = name.clone();
    let all_frames = frames.clone();
    let set_frames = move |frames: Vec<String>| {
        let paths: Vec<PathBuf> = frames.iter().map(PathBuf::from).collect();
        ctx.edit_cursor(&n, |cursor| cursor.frames = Some(paths));
    };
    let n = name.clone();
    let remove = move |_| {
        if window()
            .confirm_with_message(&format!(
                "Remove the cursor `{n}` from mkcursor.toml? Its images stay."
            ))
            .unwrap_or(false)
        {
            let n = n.clone();
            ctx.change(move |project| {
                project.remove_cursor(&n);
                Ok(Vec::new())
            });
        }
    };

    let open_path = resolved.clone();
    let open = move |_| {
        if let (Some(folder), Some(path)) = (folder.clone(), open_path.clone()) {
            spawn_local(async move {
                if let Err(error) = host::open_file(&folder, &path).await {
                    ctx.fail(error);
                }
            });
        }
    };

    let vector = cursor
        .as_ref()
        .is_some_and(|cursor| is_vector(&cursor.display));
    let scales: Vec<(String, String, Hotspot, bool)> = cursor
        .as_ref()
        .map(|cursor| {
            cursor
                .scales
                .iter()
                .map(|scaled| {
                    let key = scale_key(Some(definition), scaled.scale);
                    let custom = definition
                        .scales
                        .get(&key)
                        .is_some_and(|entry| entry.hotspot.is_some());
                    let files = scaled
                        .display
                        .paths()
                        .iter()
                        .map(|path| path_key(path))
                        .collect::<Vec<_>>()
                        .join(", ");
                    (key, files, scaled.hotspot, custom)
                })
                .collect()
        })
        .unwrap_or_default();

    let claims: Vec<(Target, Vec<String>)> = CLAIMABLE
        .iter()
        .map(|&target| {
            let roles = definition
                .target
                .get(target.key())
                .map(|roles| roles.names().to_vec())
                .unwrap_or_default();
            (target, roles)
        })
        .collect();

    let this = name.as_str();
    let fills: Vec<(Target, String, String)> = analysis
        .plans
        .iter()
        .flat_map(|(target, rows)| {
            rows.iter().filter_map(move |row| {
                let (cursor, reason) = row.fill.as_ref()?;
                (cursor == this).then(|| (*target, row.role.to_string(), reason.to_string()))
            })
        })
        .collect();

    let assign_options = Assignment::ALL
        .iter()
        .map(|assignment| {
            let value = assignment.name();
            view! { <option value=value selected=assign == value>{value}</option> }
        })
        .collect_view();
    let default_label = match from_name {
        Some(assignment) => format!("{} (from the name)", assignment.name()),
        None => "none: set one, or claim roles".to_string(),
    };

    view! {
        <div class="section-title bar">"Cursor"<span class="spacer"></span><button class="link danger" on:click=remove>"Remove"</button></div>
        <div class="fields">
            <label for="cursor-name">"Name"</label>
            <input id="cursor-name" class="input mono" prop:value=name.clone() on:change=rename/>
            <label for="cursor-assign">"Assign"</label>
            <select id="cursor-assign" class="input mono" on:change=set_assign>
                <option value="" selected=assign.is_empty()>{default_label}</option>
                {assign_options}
            </select>
            {(!animated).then(|| {
                let file = file.clone();
                let resolved = resolved.clone();
                let options = images.iter().map(|path| {
                    let selected = file.as_deref() == Some(path.as_str());
                    view! { <option value=path.clone() selected=selected>{path.clone()}</option> }
                }).collect_view();
                view! {
                    <label for="cursor-file">"Image"</label>
                    <div class="inline">
                        <select id="cursor-file" class="input mono grow" on:change=set_file.clone()>
                            <option value="" selected=file.is_none()>{format!("{} (from the name)", resolved.clone().unwrap_or_else(|| "none found".into()))}</option>
                            {options}
                        </select>
                        <Show when=move || host::is_desktop()>
                            <button class="button" on:click=open.clone() title="Open in the app the system uses for it">"Open ↗"</button>
                        </Show>
                    </div>
                }
            })}
            <label>"Hotspot"</label>
            <div class="inline">
                <span class="muted">"x"</span>
                <input class="input mono narrow" aria-label="Hotspot x" prop:value=number(hotspot.x) on:change=move |ev| set_x(0, event_target_value(&ev))/>
                <span class="muted">"y"</span>
                <input class="input mono narrow" aria-label="Hotspot y" prop:value=number(hotspot.y) on:change=move |ev| set_y(1, event_target_value(&ev))/>
                <button class="button" class:active=move || canvas.picking.get() on:click=move |_| canvas.picking.update(|p| *p = !*p)
                    title="Click the art to place the hotspot">"Pick"</button>
            </div>
            <span></span>
            <span class="muted small">"source units"{after_crop.map(|text| format!(" · {text}"))}</span>
        </div>

        <div class="section-title bar">
            "Animation"<span class="spacer"></span>
            {if animated {
                view! { <button class="link" on:click=make_static>"Make static"</button> }.into_any()
            } else {
                view! { <button class="link" on:click=make_animated>"Make animated"</button> }.into_any()
            }}
        </div>
        {if animated {
            let images = images.clone();
            view! {
                <div class="frames">
                    {all_frames.iter().enumerate().map(|(index, frame)| {
                        let frames_for_change = all_frames.clone();
                        let frames_for_remove = all_frames.clone();
                        let set_change = set_frames.clone();
                        let set_remove = set_frames.clone();
                        let options = images.iter().map(|path| view! {
                            <option value=path.clone() selected=path == frame>{path.clone()}</option>
                        }).collect_view();
                        view! {
                            <div class="frame-row">
                                <span class="mono muted small">{index + 1}</span>
                                <select class="input mono grow" aria-label=format!("Frame {}", index + 1) on:change=move |ev| {
                                    let mut frames = frames_for_change.clone();
                                    frames[index] = event_target_value(&ev);
                                    set_change(frames);
                                }>{options}</select>
                                <button class="link" disabled=all_frames.len() == 1 on:click=move |_| {
                                    let mut frames = frames_for_remove.clone();
                                    frames.remove(index);
                                    set_remove(frames);
                                }>"Remove"</button>
                            </div>
                        }
                    }).collect_view()}
                    <div class="frame-row">
                        <span></span>
                        <button class="link" on:click={
                            let frames = all_frames.clone();
                            let set_frames = set_frames.clone();
                            move |_| {
                                let mut frames = frames.clone();
                                if let Some(last) = frames.last().cloned() { frames.push(last); }
                                set_frames(frames);
                            }
                        }>"+ Frame"</button>
                    </div>
                    <div class="fields">
                        <label for="frame-duration">"Duration"</label>
                        <div class="inline">
                            <input id="frame-duration" class="input mono narrow" placeholder="100"
                                prop:value=duration.map(|d| d.to_string()).unwrap_or_default() on:change=set_duration/>
                            <span class="muted">"ms per frame"</span>
                        </div>
                    </div>
                </div>
            }.into_any()
        } else {
            view! { <p class="note">"Static, one frame. Make it animated to list frames; each lasts 100 ms unless "<span class="mono">"frame-duration"</span>" says otherwise."</p> }.into_any()
        }}

        <div class="section-title bar">"Scales"</div>
        {if scales.is_empty() && vector {
            view! { <p class="note">"Auto: SVGs are rendered sharp at every size. Save "<span class="mono">"<file>@2x.svg"</span>" or "<span class="mono">".png"</span>" next to it only to draw a scale differently."</p> }.into_any()
        } else if scales.is_empty() {
            view! { <p class="note">"Only 1×. Save "<span class="mono">"<file>@2x.png"</span>" next to an image to draw a scale yourself; other sizes are rendered from the nearest one."</p> }.into_any()
        } else {
            view! {
                <table class="table compact">
                    <thead><tr><th>"Scale"</th><th>"Image"</th><th>"Hotspot (px)"</th><th></th></tr></thead>
                    <tbody>
                        {scales.into_iter().map(|(key, files, hotspot, custom)| {
                            let n = name.clone();
                            let k = key.clone();
                            let set = move |ev| {
                                let parts: Vec<f64> = event_target_value(&ev).split(',').filter_map(|p| p.trim().parse().ok()).collect();
                                if let [x, y] = parts[..] {
                                    set_scale_hotspot(ctx, &n, k.clone(), Some(Hotspot::new(x, y)));
                                }
                            };
                            let n = name.clone();
                            let k = key.clone();
                            let reset = move |_| set_scale_hotspot(ctx, &n, k.clone(), None);
                            view! {
                                <tr>
                                    <td class="mono">{format!("{key}×")}</td>
                                    <td class="mono small ellipsis">{files}</td>
                                    <td><input class="input mono narrow" prop:value=hotspot_text(hotspot) on:change=set aria-label=format!("Hotspot at {key}×")/></td>
                                    <td>{custom.then(|| view! { <button class="link" on:click=reset title="Use the 1× hotspot times the scale">"Reset"</button> })}</td>
                                </tr>
                            }
                        }).collect_view()}
                    </tbody>
                </table>
            }.into_any()
        }}

        <div class="section-title bar">"Target claims"</div>
        <div class="claims">
            {claims.into_iter().map(|(target, roles)| {
                let n = name.clone();
                let current = roles.clone();
                let add = move |ev| {
                    let role = event_target_value(&ev);
                    if role.is_empty() { return; }
                    let mut roles: Vec<String> = current.clone();
                    if !roles.contains(&role) { roles.push(role); }
                    ctx.edit_cursor(&n, |cursor| set_claims(cursor, target, roles));
                };
                view! {
                    <div class="claim-row">
                        <span class="muted">{target.name()}</span>
                        <span class="chips">
                            {roles.iter().map(|role| {
                                let n = name.clone();
                                let remaining: Vec<String> = roles.iter().filter(|r| *r != role).cloned().collect();
                                view! {
                                    <span class="chip mono">{role.clone()}
                                        <button class="chip-remove" aria-label=format!("Stop claiming {role}") on:click=move |_| {
                                            let remaining = remaining.clone();
                                            ctx.edit_cursor(&n, |cursor| set_claims(cursor, target, remaining));
                                        }>"×"</button>
                                    </span>
                                }
                            }).collect_view()}
                            <select class="input mono small" aria-label=format!("Claim a {} role", target.name()) on:change=add>
                                <option value="">"+ claim"</option>
                                {target.role_names().into_iter().map(|role| view! { <option value=role>{role}</option> }).collect_view()}
                            </select>
                        </span>
                    </div>
                }
            }).collect_view()}
        </div>

        <div class="section-title bar">"Fills these roles"</div>
        {if fills.is_empty() {
            view! { <p class="note">"None: no target uses this cursor yet."</p> }.into_any()
        } else {
            view! {
                <table class="table compact">
                    <tbody>
                        {fills.into_iter().map(|(target, role, reason)| {
                            let class = if reason == "assign" { "good" } else if reason == "explicit" { "claim" } else { "warning" };
                            view! {
                            <tr>
                                <td class="muted">{target.name()}</td>
                                <td class="mono">{role}</td>
                                <td class=class>{reason}</td>
                            </tr>
                        }}).collect_view()}
                    </tbody>
                </table>
            }.into_any()
        }}
    }.into_any()
}

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Problems,
    Toml,
}

#[component]
fn BottomPanel() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let tab = RwSignal::new(Tab::Problems);
    let problems = move || {
        ctx.analysis
            .with(|analysis| analysis.as_ref().map(|a| a.problems.clone()))
            .unwrap_or_default()
    };
    let count = move || {
        ctx.analysis
            .with(|a| a.as_ref().map_or(0, |a| a.problems.len()))
    };
    let has_errors = move || {
        ctx.analysis
            .with(|a| a.as_ref().is_some_and(|a| a.errors() > 0))
    };

    view! {
        <section class="bottom">
            <div class="tabs">
                <button class="tab" class:active=move || tab.get() == Tab::Problems on:click=move |_| tab.set(Tab::Problems)>
                    "Problems "<span class="badge" class:error=has_errors>{count}</span>
                </button>
                <button class="tab" class:active=move || tab.get() == Tab::Toml on:click=move |_| tab.set(Tab::Toml)>"mkcursor.toml"</button>
            </div>
            {move || match tab.get() {
                Tab::Problems => view! {
                    <div class="problems">
                        <For each=problems key=|problem: &Problem| (problem.message.clone(), problem.target) children=move |problem| {
                            let cursor = problem.cursor.clone();
                            view! {
                                <button class="problem row" on:click=move |_| if let Some(cursor) = cursor.clone() { ctx.selected.set(Some(cursor)) }>
                                    <span class=if problem.error { "icon error" } else { "icon warning" }>{if problem.error { "✕" } else { "!" }}</span>
                                    <span class="mono small">{problem.target.map(|t| t.key()).unwrap_or("project")}</span>
                                    <span>{problem.message.clone()}</span>
                                </button>
                            }
                        }/>
                        <Show when=move || count() == 0>
                            <p class="empty">"No problems: every cursor builds for every target the project builds."</p>
                        </Show>
                    </div>
                }.into_any(),
                Tab::Toml => view! { <TomlEditor/> }.into_any(),
            }}
        </section>
    }
}

#[component]
fn TomlEditor() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let text = move || ctx.analysis.with(|a| a.as_ref().map(|a| a.text.clone()));
    let draft = RwSignal::new(untrack(text).unwrap_or_default());
    // Follow edits made elsewhere.
    Effect::new(move |_| {
        if let Some(text) = text() {
            draft.set(text);
        }
    });
    let apply = move || ctx.set_text(draft.get_untracked());
    view! {
        <div class="toml">
            <textarea class="code" spellcheck="false" aria-label="mkcursor.toml"
                prop:value=draft
                on:input=move |ev| draft.set(event_target_value(&ev))
                on:blur=move |_| apply()
                on:keydown=move |ev: web_sys::KeyboardEvent| if (ev.ctrl_key() || ev.meta_key()) && ev.key() == "Enter" { apply() }></textarea>
            <div class="toml-actions">
                <button class="button" on:click=move |_| apply()>"Apply"</button>
                <span class="muted small">"Applied when you leave the field, or Ctrl+Enter. The other panes edit this file too, keeping your comments."</span>
            </div>
        </div>
    }
}
