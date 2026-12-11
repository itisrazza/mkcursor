//! The window before a project is open.

use std::str::FromStr;

use leptos::{prelude::*, task::spawn_local};
use mkcursor::{core::Assignment, edit::Document, project::PROJECT_FILE};

use crate::{
    app::ThemeToggle,
    files,
    host::{self, Files, Folder, Recent},
    state::{Ctx, Origin, Session, open_folder},
};

/// A project file listing every image whose name is a cursor role, SVGs
/// before PNGs.
fn new_project_file(title: &str, files: &Files) -> String {
    let mut document = Document::new(title, "");
    let mut stems: Vec<(&str, &str)> = files
        .keys()
        .filter(|path| !path.contains('/'))
        .filter_map(|path| path.rsplit_once('.'))
        .filter(|(stem, extension)| {
            Assignment::from_str(stem).is_ok() && matches!(*extension, "svg" | "png")
        })
        .collect();
    stems.sort_by_key(|(stem, extension)| (*stem, *extension != "svg"));
    stems.dedup_by_key(|(stem, _)| *stem);
    for (stem, _) in stems {
        // Names that are cursor roles find their own images.
        let _ = document.add_cursor(stem);
    }
    document.to_string()
}

async fn new_in_folder(ctx: Ctx, folder: Folder) {
    match host::read_file(&folder, PROJECT_FILE).await {
        Ok(Some(_)) => {
            ctx.say(format!(
                "{} already has a project; opening it",
                folder.name()
            ));
            return open_folder(ctx, folder).await;
        }
        Ok(None) => {}
        Err(error) => return ctx.fail(error),
    }
    let files = match host::read_folder(&folder, vec!["output".into()]).await {
        Ok(files) => files,
        Err(error) => return ctx.fail(error),
    };
    let text = new_project_file(&folder.name(), &files);
    if let Err(error) = host::write_file(&folder, PROJECT_FILE, text.as_bytes()).await {
        return ctx.fail(error);
    }
    open_folder(ctx, folder).await;
}

fn open_copy(ctx: Ctx, title: String, files: Files) {
    match Session::new(Origin::Copy, title, files) {
        Ok(session) => ctx.open(session),
        Err(error) => ctx.fail(error),
    }
}

fn when(opened: f64) -> String {
    let date = js_sys::Date::new(&opened.into());
    let minutes = (js_sys::Date::now() - opened) / 60_000.0;
    match minutes {
        m if m < 1.0 => "just now".into(),
        m if m < 60.0 => format!("{} min ago", m as u32),
        m if m < 60.0 * 24.0 => format!("{} h ago", (m / 60.0) as u32),
        _ => String::from(date.to_locale_date_string("default", &js_sys::Object::new())),
    }
}

#[component]
pub fn Start() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let writable = host::can_write_folders();
    let recent = LocalResource::new(|| async { host::recent_projects().await.unwrap_or_default() });
    let filter = RwSignal::new(String::new());

    let open = move |_| {
        spawn_local(async move {
            if writable {
                match host::pick_folder().await {
                    Ok(Some(folder)) => open_folder(ctx, folder).await,
                    Ok(None) => {}
                    Err(error) => ctx.fail(error),
                }
            } else {
                match host::upload_folder().await {
                    Ok(Some((title, files))) => open_copy(ctx, title, files),
                    Ok(None) => {}
                    Err(error) => ctx.fail(error),
                }
            }
        })
    };
    let new = move |_| {
        spawn_local(async move {
            if writable {
                match host::pick_folder().await {
                    Ok(Some(folder)) => new_in_folder(ctx, folder).await,
                    Ok(None) => {}
                    Err(error) => ctx.fail(error),
                }
            } else {
                match host::upload_folder().await {
                    Ok(Some((title, mut files))) => {
                        if !files.contains_key(PROJECT_FILE) {
                            let text = new_project_file(&title, &files);
                            files.insert(PROJECT_FILE.into(), text.into_bytes());
                        }
                        open_copy(ctx, title, files);
                    }
                    Ok(None) => {}
                    Err(error) => ctx.fail(error),
                }
            }
        })
    };
    let zip = move |_| {
        spawn_local(async move {
            match host::upload_file(".zip").await {
                Ok(Some((name, data))) => match files::read_zip(&data) {
                    Ok(files) => {
                        let title = name.trim_end_matches(".zip").to_string();
                        open_copy(ctx, title, files);
                    }
                    Err(error) => ctx.fail(format!("reading {name}: {error}")),
                },
                Ok(None) => {}
                Err(error) => ctx.fail(error),
            }
        })
    };
    let example = move |_| open_copy(ctx, "example".into(), files::example());

    let open_recent = move |entry: Recent| {
        spawn_local(async move { open_folder(ctx, entry.folder).await });
    };
    let forget = move |key: String| {
        spawn_local(async move {
            host::forget_project(&key).await;
            recent.refetch();
        });
    };

    let rows = move || {
        let filter = filter.get().to_lowercase();
        recent
            .get()
            .map(|list| {
                list.iter()
                    .filter(|entry| {
                        filter.is_empty()
                            || entry.name.to_lowercase().contains(&filter)
                            || entry.key.to_lowercase().contains(&filter)
                    })
                    .cloned()
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    };

    view! {
        <div class="window">
            <header class="titlebar">
                <span class="logo" aria-hidden="true">
                    <svg width="14" height="14" viewBox="0 0 16 16"><path d="M3 2v11l3-3 2 4.5 2-1-2-4.3h4.2z" fill="currentColor"/></svg>
                </span>
                <span class="brand">"mkcursor"</span>
                <span class="mono muted">{if host::is_desktop() { "desktop" } else { "web" }}" · "{env!("CARGO_PKG_VERSION")}</span>
                <span class="spacer"></span>
                <span class="muted">{if host::is_desktop() {
                    "Compiles the cursors you draw in your own tools."
                } else {
                    "Runs in your browser. Files never leave this device."
                }}</span>
                <ThemeToggle/>
            </header>
            <div class="start">
                <nav class="start-actions panel">
                    <div class="section-title">"Start"</div>
                    <button class="action" on:click=open>
                        <span class="action-name">"Open folder…"</span>
                        <span class="action-note">{if writable {
                            "Edit mkcursor.toml in place and build into the folder"
                        } else {
                            "This browser can't write folders: saving downloads a zip"
                        }}</span>
                    </button>
                    <button class="action" on:click=new>
                        <span class="action-name">"New project…"</span>
                        <span class="action-note">"Pick a folder of SVGs or PNGs; images named after cursor roles become cursors"</span>
                    </button>
                    <button class="action" on:click=move |_| ctx.importing.set(true)>
                        <span class="action-name">"Import pack…"</span>
                        <span class="action-note">"An Xcursor theme, a Windows scheme or a MaCursor .cursor"</span>
                    </button>
                    <button class="action" on:click=zip>
                        <span class="action-name">"Open .zip…"</span>
                        <span class="action-note">"A zipped project; saving downloads it again"</span>
                    </button>
                    <button class="action" on:click=example>
                        <span class="action-name">"Try the example"</span>
                        <span class="action-note">"11 cursors, opened in memory"</span>
                    </button>
                    <span class="spacer"></span>
                    <p class="hint">
                        "mkcursor never edits art. Draw in Figma, Inkscape, Aseprite or anything that exports SVG or PNG; "
                        "mkcursor reads the files and compiles them into packs."
                    </p>
                </nav>
                <section class="start-recent">
                    <div class="pane-header">
                        <span class="section-title">"Recent projects"</span>
                        <span class="spacer"></span>
                        <input class="input" placeholder="Filter" aria-label="Filter projects"
                            prop:value=filter on:input=move |ev| filter.set(event_target_value(&ev))/>
                    </div>
                    <div class="table-scroll">
                        <table class="table">
                            <thead><tr><th>"Project"</th><th>"Where"</th><th>"Cursors"</th><th>"Opened"</th><th></th></tr></thead>
                            <tbody>
                                <For each=rows key=|entry| (entry.key.clone(), entry.opened as u64) children=move |entry| {
                                    let open_entry = entry.clone();
                                    let key = entry.key.clone();
                                    view! {
                                        <tr class="clickable" on:click=move |_| open_recent(open_entry.clone())>
                                            <td><div class="strong">{entry.name.clone()}</div><div class="muted small">{entry.author.clone()}</div></td>
                                            <td class="mono small">{entry.key.clone()}</td>
                                            <td class="mono">{entry.cursors}</td>
                                            <td class="muted">{when(entry.opened)}</td>
                                            <td><button class="link" on:click=move |ev| { ev.stop_propagation(); forget(key.clone()); }>"Forget"</button></td>
                                        </tr>
                                    }
                                }/>
                            </tbody>
                        </table>
                        <Show when=move || rows().is_empty()>
                            <p class="empty">{if writable {
                                "Folders you open appear here."
                            } else {
                                "This browser can't keep access to folders, so there are no recent projects."
                            }}</p>
                        </Show>
                    </div>
                    <div class="start-notes">
                        <div>
                            <div class="section-title">"Web and desktop"</div>
                            <table class="table compact">
                                <thead><tr><th></th><th>"Desktop"</th><th>"Web"</th></tr></thead>
                                <tbody>
                                    <tr><td class="muted">"Project files"</td><td>"read and written in place"</td><td>"in place where the browser allows folder access, else zip in, zip out"</td></tr>
                                    <tr><td class="muted">"Art edits"</td><td>"picked up when the window regains focus"</td><td>"the same, or Reload"</td></tr>
                                    <tr><td class="muted">"Build output"</td><td>"the output folder"</td><td>"the output folder, or a zip"</td></tr>
                                </tbody>
                            </table>
                        </div>
                        <div class="muted">
                            <div class="section-title">"One codebase"</div>
                            "Both are this app, compiled to WebAssembly over the same mkcursor library as the command line, "
                            "so a CI build with "<span class="mono">"mkcursor build"</span>" makes the same packs."
                        </div>
                    </div>
                </section>
            </div>
            <footer class="statusbar">
                {move || ctx.notice.get().map(|(message, error)| view! { <span class:error=error>{message}</span> })}
            </footer>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_projects_list_images_named_after_roles() {
        let files: Files = [
            "default.svg",
            "default.png",
            "pointer.png",
            "logo.svg",
            "art/text.svg",
        ]
        .into_iter()
        .map(|path| (path.to_string(), Vec::new()))
        .collect();
        let text = new_project_file("Mine", &files);
        let project = mkcursor::core::project::ProjectFile::try_from(text.as_bytes()).unwrap();
        assert_eq!(project.name, "Mine");
        assert_eq!(
            project.cursors.keys().collect::<Vec<_>>(),
            ["default", "pointer"],
            "only roles, only at the top, each once"
        );
    }
}
