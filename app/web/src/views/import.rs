//! Importing a built pack, for any target, as a new project.

use std::path::Path;

use leptos::{prelude::*, task::spawn_local};
use mkcursor::{
    import::import,
    io::{MemoryStore, ProjectStore},
    project::PROJECT_FILE,
    target::Target,
};

use crate::{
    host::{self, Files},
    state::{Ctx, Origin, Session, describe, open_folder},
};

/// A pack read and turned into a project, waiting to be kept.
#[derive(Clone)]
struct Converted {
    name: String,
    target: Target,
    warnings: Vec<String>,
    files: Files,
    cursors: usize,
}

fn convert(source_name: &str, source: Files) -> Result<Converted, String> {
    let mut store = MemoryStore::new();
    for (path, data) in &source {
        store
            .put(Path::new(path), data)
            .map_err(|error| error.to_string())?;
    }
    let mut into = MemoryStore::new();
    let imported = import(&store, source_name, &mut into).map_err(|error| describe(&error))?;
    let files: Files = into
        .files()
        .iter()
        .map(|(path, data)| (path.to_string_lossy().replace('\\', "/"), data.clone()))
        .collect();
    let cursors = files
        .get(PROJECT_FILE)
        .and_then(|text| mkcursor::core::project::ProjectFile::try_from(text.as_slice()).ok())
        .map_or(0, |file| file.cursors.len());
    Ok(Converted {
        name: imported.name,
        target: imported.target,
        warnings: imported.warnings.iter().map(ToString::to_string).collect(),
        files,
        cursors,
    })
}

fn stem(name: &str) -> &str {
    name.rsplit_once('.').map_or(name, |(stem, _)| stem)
}

#[component]
pub fn ImportDialog() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let converted = RwSignal::new_local(None::<Converted>);
    let error = RwSignal::new(None::<String>);
    let busy = RwSignal::new(false);

    let take = move |name: String, files: Files| {
        error.set(None);
        match convert(&name, files) {
            Ok(result) => converted.set(Some(result)),
            Err(message) => {
                converted.set(None);
                error.set(Some(message));
            }
        }
    };

    let pick_folder = move |_| {
        spawn_local(async move {
            busy.set(true);
            let picked = if host::can_write_folders() {
                match host::pick_folder().await {
                    Ok(Some(folder)) => host::read_folder(&folder, Vec::new())
                        .await
                        .map(|files| Some((folder.name(), files))),
                    Ok(None) => Ok(None),
                    Err(error) => Err(error),
                }
            } else {
                host::upload_folder().await
            };
            busy.set(false);
            match picked {
                Ok(Some((name, files))) => take(name, files),
                Ok(None) => {}
                Err(message) => error.set(Some(message)),
            }
        });
    };
    let pick_file = move |_| {
        spawn_local(async move {
            match host::upload_file(".zip,.cursor").await {
                Ok(Some((name, data))) => {
                    if name.to_ascii_lowercase().ends_with(".zip") {
                        match crate::files::read_zip(&data) {
                            Ok(files) => take(stem(&name).to_string(), files),
                            Err(message) => error.set(Some(message)),
                        }
                    } else {
                        take(stem(&name).to_string(), Files::from([(name.clone(), data)]));
                    }
                }
                Ok(None) => {}
                Err(message) => error.set(Some(message)),
            }
        });
    };

    let close = move || {
        converted.set(None);
        ctx.importing.set(false);
    };
    let open_copy = move |_| {
        let Some(result) = converted.get_untracked() else {
            return;
        };
        match Session::new(Origin::Copy, result.name.clone(), result.files) {
            Ok(session) => {
                ctx.open(session);
                ctx.say(format!(
                    "Imported {} from {}; save to download it as a zip",
                    result.name,
                    result.target.name()
                ));
                close();
            }
            Err(message) => error.set(Some(message)),
        }
    };
    let save_into = move |_| {
        let Some(result) = converted.get_untracked() else {
            return;
        };
        spawn_local(async move {
            let folder = match host::pick_folder().await {
                Ok(Some(folder)) => folder,
                Ok(None) => return,
                Err(message) => return error.set(Some(message)),
            };
            match host::folder_is_empty(&folder).await {
                Ok(true) => {}
                Ok(false) => {
                    return error.set(Some(format!(
                        "{} isn't empty: pick an empty folder, so nothing in it is overwritten",
                        folder.name()
                    )));
                }
                Err(message) => return error.set(Some(message)),
            }
            busy.set(true);
            for (path, data) in &result.files {
                if let Err(message) = host::write_file(&folder, path, data).await {
                    busy.set(false);
                    return error.set(Some(message));
                }
            }
            busy.set(false);
            close();
            open_folder(ctx, folder).await;
        });
    };

    view! {
        <div class="dialog-backdrop" on:click=move |_| close()>
            <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="import-title" on:click=|ev| ev.stop_propagation()>
                <div class="titlebar">
                    <span class="title" id="import-title">"Import a cursor pack"</span>
                    <span class="spacer"></span>
                    <button class="link" on:click=move |_| close() aria-label="Close">"×"</button>
                </div>
                <div class="dialog-body">
                    <p class="note">
                        "Turns a pack built for one target back into a project, so it can be built for the others. "
                        "mkcursor finds which target the pack is for."
                    </p>
                    <div class="import-sources">
                        <button class="action" on:click=pick_folder disabled=move || busy.get()>
                            <span class="action-name">"Folder…"</span>
                            <span class="action-note">"an Xcursor theme (index.theme or cursors/), or a Windows scheme (.inf with its .cur and .ani files)"</span>
                        </button>
                        <button class="action" on:click=pick_file disabled=move || busy.get()>
                            <span class="action-name">"File…"</span>
                            <span class="action-note">"a .zip of either, or a MaCursor .cursor theme"</span>
                        </button>
                    </div>
                    {move || error.get().map(|message| view! { <p class="problem-line error">{message}</p> })}
                    {move || converted.get().map(|result| view! {
                        <div class="section-title bar">"Found"</div>
                        <div class="fields">
                            <span class="muted">"Target"</span><span class="strong">{result.target.name()}</span>
                            <span class="muted">"Name"</span><span>{result.name.clone()}</span>
                            <span class="muted">"Cursors"</span><span class="mono">{result.cursors}</span>
                            <span class="muted">"Files"</span><span class="mono">{result.files.len()}" (PNGs and "{PROJECT_FILE}")"</span>
                        </div>
                        {result.warnings.iter().map(|warning| view! { <p class="problem-line warning">{warning.clone()}</p> }).collect_view()}
                    })}
                </div>
                <div class="dialog-actions">
                    <span class="spacer"></span>
                    <button class="button" on:click=move |_| close()>"Cancel"</button>
                    <button class="button" on:click=open_copy disabled=move || converted.with(Option::is_none)>"Open as a copy"</button>
                    <Show when=host::can_write_folders>
                        <button class="button primary" on:click=save_into disabled=move || busy.get() || converted.with(Option::is_none)>"Save into an empty folder…"</button>
                    </Show>
                </div>
            </div>
        </div>
    }
}
