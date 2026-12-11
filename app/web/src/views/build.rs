//! The Build view: which targets to build and where, the build itself, and
//! what it wrote.

use std::{path::PathBuf, sync::Arc};

use leptos::{prelude::*, task::spawn_local};
use mkcursor::{core::project::BuildDef, io::MemoryStore, project::PROJECT_FILE, target::Target};

use crate::{
    files, host,
    state::{Ctx, describe},
};

/// One target's build.
#[derive(Clone)]
struct Built {
    target: Target,
    files: Arc<Vec<(String, Vec<u8>)>>,
    warnings: Vec<String>,
    error: Option<String>,
}

impl Built {
    fn size(&self) -> usize {
        self.files.iter().map(|(_, data)| data.len()).sum()
    }
}

fn size(bytes: usize) -> String {
    match bytes {
        0..1024 => format!("{bytes} B"),
        1024..1_048_576 => format!("{:.1} KB", bytes as f64 / 1024.0),
        _ => format!("{:.1} MB", bytes as f64 / 1_048_576.0),
    }
}

fn is_text(path: &str) -> bool {
    matches!(
        path.rsplit('.').next(),
        Some("css" | "inf" | "theme" | "plist" | "txt" | "html" | "json" | "toml")
    )
}

/// Runs every target the project builds.
fn build_all(ctx: Ctx) -> Result<Vec<Built>, String> {
    let errors = ctx
        .analysis
        .with_untracked(|a| a.as_ref().map_or(0, |a| a.errors()));
    if errors > 0 {
        return Err("Fix the project's errors first: see Problems in the Cursors view".into());
    }
    ctx.live
        .with_value(|live| live.as_ref().map(build_with))
        .ok_or("No project is open")?
}

/// Exports each target from the art the live project already holds.
fn build_with(live: &crate::model::Live) -> Result<Vec<Built>, String> {
    let build = live.build()?;
    Ok(build
        .project
        .build
        .targets
        .iter()
        .map(|&target| {
            let mut store = MemoryStore::new();
            match build.export(target, &mut store) {
                Ok(warnings) => {
                    let mut files: Vec<(String, Vec<u8>)> = store
                        .files()
                        .iter()
                        .map(|(path, data)| {
                            (path.to_string_lossy().replace('\\', "/"), data.clone())
                        })
                        .collect();
                    files.sort();
                    Built {
                        target,
                        files: Arc::new(files),
                        warnings: warnings.iter().map(ToString::to_string).collect(),
                        error: None,
                    }
                }
                Err(error) => Built {
                    target,
                    files: Arc::default(),
                    warnings: Vec::new(),
                    error: Some(describe(&error)),
                },
            }
        })
        .collect())
}

/// Changes the `[build]` table.
fn set_build(ctx: Ctx, edit: impl FnOnce(&mut BuildDef)) {
    ctx.change(move |project| {
        let mut build = project.build_definition().clone();
        edit(&mut build);
        project.set_build(build)?;
        Ok(Vec::new())
    });
}

/// The CSS the web target wrote, with its images as object URLs, and the
/// classes it defines.
fn try_it(built: &Built) -> (String, Vec<String>, Vec<String>) {
    let mut urls = Vec::new();
    let mut css = String::new();
    for (path, data) in built.files.iter() {
        if path == "cursors.css" {
            css = String::from_utf8_lossy(data).into_owned();
        }
    }
    for (path, data) in built.files.iter() {
        if path.ends_with(".png") {
            let url = files::object_url(data, "image/png");
            css = css.replace(&format!("url(\"{path}\")"), &format!("url(\"{url}\")"));
            urls.push(url);
        }
    }
    let classes = css
        .lines()
        .filter_map(|line| line.strip_prefix(".cursor-")?.strip_suffix(" {"))
        .map(|class| format!("cursor-{class}"))
        .collect();
    (css, classes, urls)
}

#[component]
pub fn BuildView() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let results = RwSignal::new_local(Vec::<Built>::new());
    let building = RwSignal::new(false);
    let shown = RwSignal::new(None::<(Target, String)>);

    let chosen = move || {
        ctx.analysis
            .with(|analysis| {
                analysis
                    .as_ref()
                    .and_then(|analysis| analysis.settings.as_ref())
                    .map(|settings| settings.targets.clone())
            })
            .unwrap_or_default()
    };
    let explicit_targets = move || {
        ctx.analysis
            .with(|analysis| analysis.as_ref().is_some_and(|a| a.build.targets.is_some()))
    };
    let output = move || {
        ctx.analysis
            .with(|analysis| {
                analysis
                    .as_ref()
                    .and_then(|analysis| analysis.build.output.clone())
                    .map(|output| output.to_string_lossy().replace('\\', "/"))
            })
            .unwrap_or_default()
    };
    let in_folder = move || {
        ctx.session
            .with(|s| s.as_ref().is_some_and(|s| s.folder().is_some()))
    };

    let toggle = move |target: Target, on: bool| {
        let mut targets = chosen();
        targets.retain(|each| *each != target);
        if on {
            targets.push(target);
        }
        targets.sort();
        if targets.is_empty() {
            return ctx.fail("Build at least one target");
        }
        let all = targets.len() == Target::ALL.len() && !explicit_targets();
        let keys = (!all).then(|| targets.iter().map(|t| t.key().to_string()).collect());
        set_build(ctx, move |build| build.targets = keys);
    };
    let set_output = move |ev| {
        let value = event_target_value(&ev).trim().to_string();
        set_build(ctx, move |build| {
            build.output = (!value.is_empty()).then(|| PathBuf::from(value));
        });
    };

    let run = move |_| {
        building.set(true);
        // Let the button show it's working before the build holds the page.
        set_timeout(
            move || {
                let result = build_all(ctx);
                building.set(false);
                let built = match result {
                    Ok(built) => built,
                    Err(error) => return ctx.fail(error),
                };
                results.set(built.clone());
                shown.set(None);
                let failed = built.iter().filter(|b| b.error.is_some()).count();
                let folder = ctx
                    .session
                    .with_untracked(|s| s.as_ref().and_then(|s| s.folder().cloned()));
                let Some(folder) = folder else {
                    if failed == 0 {
                        ctx.say("Built; download the packs below");
                    } else {
                        ctx.fail(format!("{failed} target(s) failed to build"));
                    }
                    return;
                };
                let output = ctx
                    .analysis
                    .with_untracked(|a| {
                        a.as_ref()
                            .and_then(|a| a.settings.as_ref())
                            .map(|settings| settings.output.clone())
                    })
                    .unwrap_or_default();
                if output.is_absolute() {
                    return ctx.fail(format!(
                        "Built, but not written: the app writes inside the project's folder only, and {} is outside it. `mkcursor build` writes there.",
                        output.display()
                    ));
                }
                let output = output.to_string_lossy().replace('\\', "/");
                spawn_local(async move {
                    let mut written = 0;
                    for built in built.iter().filter(|b| b.error.is_none()) {
                        for (path, data) in built.files.iter() {
                            let path = format!("{output}/{}/{path}", built.target.key());
                            if let Err(error) = host::write_file(&folder, &path, data).await {
                                return ctx.fail(error);
                            }
                            written += 1;
                        }
                    }
                    if failed == 0 {
                        ctx.say(format!("Built: wrote {written} files into {output}/"));
                    } else {
                        ctx.fail(format!(
                            "{failed} target(s) failed; wrote {written} files into {output}/"
                        ));
                    }
                });
            },
            std::time::Duration::from_millis(30),
        );
    };

    let download = move |built: &Built| {
        let zip = files::write_zip(
            built
                .files
                .iter()
                .map(|(path, data)| (path.as_str(), data.as_slice())),
        );
        let title = ctx
            .session
            .with_untracked(|s| s.as_ref().map(|s| s.title.clone()))
            .unwrap_or_default();
        host::download(
            &format!("{title}-{}.zip", built.target.key()),
            &zip,
            "application/zip",
        );
    };
    let download_all = move |_| {
        let built = results.get_untracked();
        let paths: Vec<(String, &[u8])> = built
            .iter()
            .flat_map(|built| {
                built.files.iter().map(move |(path, data)| {
                    (format!("{}/{path}", built.target.key()), data.as_slice())
                })
            })
            .collect();
        let zip = files::write_zip(paths.iter().map(|(path, data)| (path.as_str(), *data)));
        let title = ctx
            .session
            .with_untracked(|s| s.as_ref().map(|s| s.title.clone()))
            .unwrap_or_default();
        host::download(&format!("{title}-packs.zip"), &zip, "application/zip");
    };
    let reveal = move |_| {
        let folder = ctx
            .session
            .with_untracked(|s| s.as_ref().and_then(|s| s.folder().cloned()));
        let output = ctx
            .analysis
            .with_untracked(|a| {
                a.as_ref()
                    .and_then(|a| a.settings.as_ref())
                    .map(|settings| settings.output.clone())
            })
            .unwrap_or_default();
        if let Some(folder) = folder {
            spawn_local(async move {
                if let Err(error) = host::reveal(&folder, &output.to_string_lossy()).await {
                    ctx.fail(error);
                }
            });
        }
    };

    view! {
        <div class="build">
            <aside class="panel left">
                <div class="section-title bar">"Targets"</div>
                <div class="checks">
                    {Target::ALL.iter().map(|&target| view! {
                        <label class="check-row">
                            <input type="checkbox" prop:checked=move || chosen().contains(&target)
                                on:change=move |ev| toggle(target, event_target_checked(&ev))/>
                            <span class="strong">{target.name()}</span>
                            <span class="muted small">{target.description()}</span>
                        </label>
                    }).collect_view()}
                </div>
                <p class="note">
                    "Saved as "<span class="mono">"build.targets"</span>" in "{PROJECT_FILE}
                    ". "<span class="mono">"mkcursor build --target"</span>" overrides it."
                </p>
                <div class="section-title bar">"Output"</div>
                <div class="fields">
                    <label for="build-output">"Folder"</label>
                    <input id="build-output" class="input mono" placeholder=mkcursor::project::DEFAULT_OUTPUT
                        prop:value=output on:change=set_output/>
                </div>
                <p class="note">
                    "Each target goes in its own folder inside, such as "<span class="mono">"output/windows"</span>
                    ". "<span class="mono">"mkcursor build --output"</span>" overrides it."
                </p>
                <div class="build-actions">
                    <button class="button primary" on:click=run disabled=move || building.get()>
                        {move || if building.get() { "Building…" } else { "Build" }}
                    </button>
                    <Show when=move || !results.with(Vec::is_empty)>
                        <button class="button" on:click=download_all>"Download all .zip"</button>
                    </Show>
                    <Show when=move || host::is_desktop() && in_folder()>
                        <button class="button" on:click=reveal>"Show in folder"</button>
                    </Show>
                </div>
                <Show when=move || !in_folder()>
                    <p class="note">"This project isn't a folder the app can write, so builds are downloads."</p>
                </Show>
            </aside>
            <section class="centre">
                <Show when=move || results.with(Vec::is_empty)>
                    <p class="empty">"Build to see every file each target writes, preview the text ones and try the web cursors here."</p>
                </Show>
                <For each=move || results.get() key=|built| (built.target, built.files.len(), built.size()) children=move |built| {
                    let target = built.target;
                    let for_download = built.clone();
                    view! {
                        <div class="pane-header">
                            <span class="section-title">{target.name()}</span>
                            <span class="muted small">{format!("{} files · {}", built.files.len(), size(built.size()))}</span>
                            <span class="spacer"></span>
                            <button class="link" on:click=move |_| download(&for_download)>"Download .zip"</button>
                        </div>
                        {built.error.clone().map(|error| view! { <p class="problem-line error">{error}</p> })}
                        {built.warnings.iter().map(|warning| view! { <p class="problem-line warning">{warning.clone()}</p> }).collect_view()}
                        <table class="table compact files">
                            <tbody>
                                {built.files.iter().map(|(path, data)| {
                                    let text = is_text(path);
                                    let path_for_click = path.to_string();
                                    let path_for_class = path.clone();
                                    view! {
                                        <tr class:clickable=text
                                            class:selected=move || shown.with(|s| s.as_ref().is_some_and(|(t, p)| *t == target && *p == path_for_class))
                                            on:click=move |_| if text {
                                                shown.set(Some((target, path_for_click.clone())));
                                            }>
                                            <td class="mono">{format!("{}/{path}", target.key())}</td>
                                            <td class="mono small muted align-right">{size(data.len())}</td>
                                        </tr>
                                    }
                                }).collect_view()}
                            </tbody>
                        </table>
                        {(target == Target::Web).then(|| view! { <TryIt built=built.clone()/> })}
                    }
                }/>
            </section>
            <aside class="panel right">
                {move || {
                    let Some((target, path)) = shown.get() else {
                        return view! { <p class="empty">"Click a text file to read it."</p> }.into_any();
                    };
                    let text = results.with(|results| {
                        results.iter().find(|b| b.target == target)
                            .and_then(|b| b.files.iter().find(|(p, _)| *p == path))
                            .map(|(_, data)| String::from_utf8_lossy(data).into_owned())
                    }).unwrap_or_default();
                    view! {
                        <div class="section-title bar mono">{format!("{}/{path}", target.key())}</div>
                        <pre class="code preview">{text}</pre>
                    }.into_any()
                }}
            </aside>
        </div>
    }
}

/// Tiles using the web target's CSS as built, to hover over.
#[component]
fn TryIt(built: Built) -> impl IntoView {
    let (css, classes, urls) = try_it(&built);
    on_cleanup(move || {
        for url in &urls {
            files::revoke(url);
        }
    });
    view! {
        <div class="pane-header">
            <span class="section-title">"Try it"</span>
            <span class="muted small">"hover a tile: this is cursors.css as built"</span>
        </div>
        <style>{css}</style>
        <div class="tiles">
            {classes.into_iter().map(|class| {
                let label = class.trim_start_matches("cursor-").to_string();
                view! { <div class=format!("tile {class}")><span class="mono small">{label}</span></div> }
            }).collect_view()}
        </div>
    }
}
