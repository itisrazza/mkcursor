use leptos::{ev, prelude::*};
use wasm_bindgen::JsCast;

use crate::{
    host,
    state::{Ctx, View},
    views::{
        build::BuildView, editor::Editor, import::ImportDialog, roles::RolesView, start::Start,
    },
};

const THEME_KEY: &str = "mkcursor-theme";

fn storage() -> Option<web_sys::Storage> {
    window().local_storage().ok().flatten()
}

/// The theme last picked, else the system's.
fn initial_theme() -> &'static str {
    let saved = storage().and_then(|storage| storage.get_item(THEME_KEY).ok().flatten());
    match saved.as_deref() {
        Some("light") => "light",
        Some("dark") => "dark",
        _ => match window().match_media("(prefers-color-scheme: light)") {
            Ok(Some(query)) if query.matches() => "light",
            _ => "dark",
        },
    }
}

/// Whether a key press belongs to a text field, whose own undo should run.
fn typing(event: &web_sys::KeyboardEvent) -> bool {
    event
        .target()
        .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
        .is_some_and(|element| {
            matches!(element.tag_name().as_str(), "INPUT" | "TEXTAREA" | "SELECT")
        })
}

#[component]
pub fn App() -> impl IntoView {
    let ctx = Ctx::new();
    provide_context(ctx);

    let theme = RwSignal::new(initial_theme());
    Effect::new(move |_| {
        if let Some(root) = document().document_element() {
            let _ = root.set_attribute("data-theme", theme.get());
        }
    });
    provide_context(theme);

    let keys = window_event_listener(ev::keydown, move |event| {
        let command = event.ctrl_key() || event.meta_key();
        if !command || ctx.session.with_untracked(Option::is_none) {
            return;
        }
        match event.key().to_lowercase().as_str() {
            "s" => {
                event.prevent_default();
                ctx.save();
            }
            "z" if !typing(&event) => {
                event.prevent_default();
                if event.shift_key() {
                    ctx.redo();
                } else {
                    ctx.undo();
                }
            }
            "y" if !typing(&event) => {
                event.prevent_default();
                ctx.redo();
            }
            _ => {}
        }
    });
    // Art changed in another app shows up when the window comes back.
    let focus = window_event_listener(ev::focus, move |_| ctx.reload(true));
    let unload = window_event_listener(ev::beforeunload, move |event| {
        let dirty = ctx
            .session
            .with_untracked(|session| session.as_ref().is_some_and(|session| session.is_dirty()));
        if dirty {
            event.prevent_default();
        }
    });
    on_cleanup(move || {
        keys.remove();
        focus.remove();
        unload.remove();
    });

    view! {
        <div class="app">
            <Show when=move || ctx.session.with(Option::is_some) fallback=|| view! { <Start/> }>
                <Workspace/>
            </Show>
            <Show when=move || ctx.importing.get()>
                <ImportDialog/>
            </Show>
        </div>
    }
}

#[component]
pub fn ThemeToggle() -> impl IntoView {
    let theme = expect_context::<RwSignal<&'static str>>();
    let toggle = move |_| {
        let next = if theme.get_untracked() == "dark" {
            "light"
        } else {
            "dark"
        };
        theme.set(next);
        if let Some(storage) = storage() {
            let _ = storage.set_item(THEME_KEY, next);
        }
    };
    view! {
        <button class="button" on:click=toggle title="Switch between dark and light">
            {move || if theme.get() == "dark" { "Light theme" } else { "Dark theme" }}
        </button>
    }
}

#[component]
fn Workspace() -> impl IntoView {
    let ctx = expect_context::<Ctx>();

    let title = move || {
        ctx.session.with(|session| {
            session.as_ref().map(|session| {
                let place = match session.folder() {
                    Some(folder) => folder.path(),
                    None => format!("{} (copy)", session.title),
                };
                format!("{place} — mkcursor.toml")
            })
        })
    };
    let dirty = move || {
        ctx.session
            .with(|session| session.as_ref().is_some_and(|s| s.is_dirty()))
    };
    let can_undo = move || {
        ctx.session
            .with(|session| session.as_ref().is_some_and(|s| !s.undo.is_empty()))
    };
    let can_redo = move || {
        ctx.session
            .with(|session| session.as_ref().is_some_and(|s| !s.redo.is_empty()))
    };
    let has_folder = move || {
        ctx.session
            .with(|session| session.as_ref().is_some_and(|s| s.folder().is_some()))
    };

    let tab = move |view: View, label: &'static str| {
        view! {
            <button
                class="segment"
                class:active=move || ctx.view.get() == view
                on:click=move |_| ctx.view.set(view)
            >
                {label}
            </button>
        }
    };

    view! {
        <div class="window">
            <header class="titlebar">
                <span class="logo" aria-hidden="true">
                    <svg width="14" height="14" viewBox="0 0 16 16"><path d="M3 2v11l3-3 2 4.5 2-1-2-4.3h4.2z" fill="currentColor"/></svg>
                </span>
                <span class="brand">"mkcursor"</span>
                <span class="title">{title}<Show when=dirty><span class="dirty" title="Unsaved changes">" ●"</span></Show></span>
                <span class="mono muted">{if host::is_desktop() { "desktop" } else { "web" }}</span>
            </header>
            <div class="toolbar">
                <div class="segmented" role="tablist">
                    {tab(View::Cursors, "Cursors")}
                    {tab(View::Roles, "Roles")}
                    {tab(View::Build, "Build")}
                </div>
                <span class="separator"></span>
                <button class="button" on:click=move |_| ctx.save() title="Ctrl+S">
                    {move || if has_folder() { "Save" } else { "Download .zip" }}
                </button>
                <Show when=has_folder>
                    <button class="button" on:click=move |_| ctx.reload(false) title="Read the folder's files again">"Reload"</button>
                </Show>
                <button class="button" on:click=move |_| ctx.undo() disabled=move || !can_undo() title="Ctrl+Z">"Undo"</button>
                <button class="button" on:click=move |_| ctx.redo() disabled=move || !can_redo() title="Ctrl+Shift+Z">"Redo"</button>
                <span class="separator"></span>
                <button class="button" on:click=move |_| ctx.importing.set(true)>"Import pack…"</button>
                <span class="spacer"></span>
                <ThemeToggle/>
                <button class="button" on:click=move |_| ctx.close()>"Close project"</button>
            </div>
            <main class="workspace">
                {move || match ctx.view.get() {
                    View::Cursors => view! { <Editor/> }.into_any(),
                    View::Roles => view! { <RolesView/> }.into_any(),
                    View::Build => view! { <BuildView/> }.into_any(),
                }}
            </main>
            <StatusBar/>
        </div>
    }
}

#[component]
fn StatusBar() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let summary = move || {
        ctx.analysis.with(|analysis| {
            let Some(analysis) = analysis else {
                return String::new();
            };
            let mut parts = vec![format!("{} cursors", analysis.definitions.len())];
            if let Some(size) = analysis.base_size() {
                parts.push(format!("set extent {size} px"));
            }
            if let Some(project) = &analysis.project {
                parts.push(format!("{} targets", project.build.targets.len()));
            }
            let errors = analysis.errors();
            let warnings = analysis.problems.len() - errors;
            parts.push(format!("{errors} errors, {warnings} warnings"));
            parts.join("  ·  ")
        })
    };
    let saved = move || {
        ctx.session.with(|session| match session {
            Some(session) if session.is_dirty() => "unsaved",
            Some(_) => "saved",
            None => "",
        })
    };
    view! {
        <footer class="statusbar">
            <span>{summary}</span>
            <span class="spacer"></span>
            {move || ctx.notice.get().map(|(message, error)| view! {
                <span class:error=error class:notice=!error>{message}</span>
            })}
            <span class:warning=move || saved() == "unsaved">{saved}</span>
        </footer>
    }
}
