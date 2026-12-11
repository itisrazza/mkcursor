//! The app's state: the open session, its live project, and the actions
//! that change them.

use std::rc::Rc;

use leptos::prelude::*;
use mkcursor::{
    core::project::ProjectFile,
    project::{self, PROJECT_FILE, Project},
};

pub use crate::model::{Analysis, Problem, describe};
use crate::{
    files,
    host::{self, Files, Folder},
    model::Live,
};

/// Where a project came from, which decides how it's saved.
#[derive(Clone, Debug)]
pub enum Origin {
    /// A folder opened in place: saving writes into it.
    Folder(Folder),
    /// Files read once, from a folder the browser can't write, a zip, an
    /// import or the example: saving downloads a zip.
    Copy,
}

/// Where the open project lives.
#[derive(Clone, Debug)]
pub struct Session {
    pub origin: Origin,
    /// The folder's name, used for zips and titles.
    pub title: String,
    /// The project's files, `mkcursor.toml` aside.
    pub files: Rc<Files>,
    /// `mkcursor.toml` as read, until the project opens.
    text: String,
}

impl Session {
    pub fn new(origin: Origin, title: String, mut files: Files) -> Result<Self, String> {
        let text = files
            .remove(PROJECT_FILE)
            .ok_or_else(|| format!("there's no {PROJECT_FILE} here"))?;
        let text = String::from_utf8(text).map_err(|_| format!("{PROJECT_FILE} isn't UTF-8"))?;
        Ok(Self {
            origin,
            title,
            files: Rc::new(files),
            text,
        })
    }

    pub fn folder(&self) -> Option<&Folder> {
        match &self.origin {
            Origin::Folder(folder) => Some(folder),
            Origin::Copy => None,
        }
    }

    /// Image files, for picking a cursor's art.
    pub fn images(&self) -> Vec<String> {
        self.files
            .keys()
            .filter(|path| {
                matches!(
                    path.rsplit('.')
                        .next()
                        .map(str::to_ascii_lowercase)
                        .as_deref(),
                    Some("svg" | "png" | "gif" | "jpg" | "jpeg" | "webp" | "bmp")
                )
            })
            .cloned()
            .collect()
    }
}

/// The app's views of an open project.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum View {
    Cursors,
    Roles,
    Build,
}

/// The app's state, shared through context.
#[derive(Clone, Copy)]
pub struct Ctx {
    pub session: RwSignal<Option<Session>, LocalStorage>,
    /// The project, kept live; read it through `analysis`, which follows
    /// every change.
    pub live: StoredValue<Option<Live>, LocalStorage>,
    pub analysis: RwSignal<Option<Rc<Analysis>>, LocalStorage>,
    pub view: RwSignal<View>,
    pub selected: RwSignal<Option<String>>,
    pub importing: RwSignal<bool>,
    /// A message for the status bar: (text, is an error).
    pub notice: RwSignal<Option<(String, bool)>>,
}

impl Ctx {
    pub fn new() -> Self {
        Self {
            session: RwSignal::new_local(None),
            live: StoredValue::new_local(None),
            analysis: RwSignal::new_local(None),
            view: RwSignal::new(View::Cursors),
            selected: RwSignal::new(None),
            importing: RwSignal::new(false),
            notice: RwSignal::new(None),
        }
    }

    pub fn say(&self, message: impl Into<String>) {
        self.notice.set(Some((message.into(), false)));
    }

    pub fn fail(&self, message: impl Into<String>) {
        self.notice.set(Some((message.into(), true)));
    }

    /// Opens a project, replacing any open one.
    pub fn open(&self, session: Session) {
        files::forget_file_urls();
        let live = Live::open(session.files.clone(), session.text.clone());
        if let (Some(folder), Some(project)) = (session.folder(), live.project()) {
            let folder = folder.clone();
            let name = project.metadata.name.clone();
            let author = project.metadata.author.clone();
            let cursors = project.cursors.len() as u32;
            leptos::task::spawn_local(async move {
                host::remember_project(&folder, &name, &author, cursors).await;
            });
        }
        self.live.set_value(Some(live));
        self.session.set(Some(session));
        self.refresh();
        self.selected.set(self.analysis.with_untracked(|a| {
            a.as_ref()
                .and_then(|a| a.definitions.keys().next().cloned())
        }));
        self.view.set(View::Cursors);
        self.notice.set(None);
    }

    pub fn close(&self) {
        files::forget_file_urls();
        self.session.set(None);
        self.live.set_value(None);
        self.analysis.set(None);
        self.selected.set(None);
    }

    /// Publishes the project as it stands to the views.
    fn refresh(&self) {
        let analysis = self
            .live
            .try_update_value(|live| live.as_mut().map(Live::analyse))
            .flatten();
        self.analysis.set(analysis.map(Rc::new));
    }

    /// Changes the live project as one step to undo; see [`Live::change`].
    pub fn change(&self, change: impl FnOnce(&mut Project) -> Result<Vec<String>, project::Error>) {
        let result = self
            .live
            .try_update_value(|live| live.as_mut().map(|live| live.change(change)));
        match result.flatten() {
            Some(Ok(())) => self.refresh(),
            Some(Err(error)) => {
                self.fail(error);
                self.refresh();
            }
            None => {}
        }
    }

    /// Changes one cursor's settings.
    pub fn edit_cursor(
        &self,
        name: &str,
        edit: impl FnOnce(&mut mkcursor::core::project::CursorDef),
    ) {
        let name = name.to_string();
        self.change(move |project| {
            project.edit_cursor(&name, edit)?;
            Ok(vec![name])
        });
    }

    /// Replaces the project file's text, as typed.
    pub fn set_text(&self, text: String) {
        self.live.update_value(|live| {
            if let Some(live) = live {
                live.set_text(text);
            }
        });
        self.refresh();
    }

    pub fn undo(&self) {
        if self.step(Live::undo) {
            self.refresh();
        }
    }

    pub fn redo(&self) {
        if self.step(Live::redo) {
            self.refresh();
        }
    }

    fn step(&self, step: fn(&mut Live) -> bool) -> bool {
        self.live
            .try_update_value(|live| live.as_mut().is_some_and(step))
            .unwrap_or(false)
    }

    /// Writes the project file into its folder, or downloads the project
    /// as a zip when it has none.
    pub fn save(&self) {
        let (Some(session), Some(text)) = (
            self.session.get_untracked(),
            self.analysis
                .with_untracked(|a| a.as_ref().map(|a| a.text.clone())),
        ) else {
            return;
        };
        let ctx = *self;
        let saved = move |text: String| {
            ctx.live.update_value(|live| {
                if let Some(live) = live {
                    live.saved(text);
                }
            });
            ctx.refresh();
        };
        match session.origin.clone() {
            Origin::Folder(folder) => leptos::task::spawn_local(async move {
                match host::write_file(&folder, PROJECT_FILE, text.as_bytes()).await {
                    Ok(()) => {
                        saved(text);
                        ctx.say(format!("Saved {PROJECT_FILE}"));
                    }
                    Err(error) => ctx.fail(error),
                }
            }),
            Origin::Copy => {
                let zip = files::write_zip(
                    session
                        .files
                        .iter()
                        .map(|(path, data)| (path.as_str(), data.as_slice()))
                        .chain([(PROJECT_FILE, text.as_bytes())]),
                );
                host::download(&format!("{}.zip", session.title), &zip, "application/zip");
                saved(text);
                self.say("Downloaded the project as a zip");
            }
        }
    }

    /// Reads the project's folder again, picking up art changed in other
    /// apps; only images whose bytes changed are decoded again. A project
    /// file changed on disk replaces this one only if this one has no
    /// unsaved changes.
    pub fn reload(&self, quiet: bool) {
        let Some(session) = self.session.get_untracked() else {
            return;
        };
        let Some(folder) = session.folder().cloned() else {
            if !quiet {
                self.say("This project was read once, so there's nothing to reload");
            }
            return;
        };
        let skip = self.output_folders();
        let ctx = *self;
        leptos::task::spawn_local(async move {
            let mut files = match host::read_folder(&folder, skip).await {
                Ok(files) => files,
                Err(error) => return ctx.fail(error),
            };
            let disk = files
                .remove(PROJECT_FILE)
                .and_then(|text| String::from_utf8(text).ok());
            let (saved, dirty) = ctx
                .live
                .with_value(|live| {
                    live.as_ref().map(|live| {
                        (
                            live.saved_text().to_string(),
                            live.text() != live.saved_text(),
                        )
                    })
                })
                .unwrap_or_default();
            let disk = disk.filter(|disk| *disk != saved);
            if disk.is_some() && dirty {
                ctx.fail(format!(
                    "{PROJECT_FILE} changed on disk; saving will overwrite it"
                ));
            }
            let disk = disk.filter(|_| !dirty);

            let changed = *session.files != files;
            if !changed && disk.is_none() {
                if !quiet {
                    ctx.say("Nothing changed on disk");
                }
                return;
            }
            let files = Rc::new(files);
            ctx.session.update(|current| {
                if let Some(current) = current {
                    current.files = files.clone();
                }
            });
            ctx.live.update_value(|live| {
                if let Some(live) = live {
                    live.replace_files(files, disk);
                }
            });
            files::forget_file_urls();
            ctx.refresh();
            if !quiet {
                ctx.say("Reloaded the project's files");
            }
        });
    }

    /// Folders not to read as part of the project: where builds go.
    pub fn output_folders(&self) -> Vec<String> {
        let mut skip = vec![mkcursor::project::DEFAULT_OUTPUT.to_string()];
        if let Some(analysis) = self.analysis.get_untracked()
            && let Some(output) = &analysis.build.output
            && output.is_relative()
        {
            skip.push(output.to_string_lossy().replace('\\', "/"));
        }
        skip
    }
}

/// Reads a folder into a session, after asking for access again if it
/// came from an earlier visit.
pub async fn open_folder(ctx: Ctx, folder: Folder) {
    match host::allow_folder(&folder).await {
        Ok(true) => {}
        Ok(false) => return ctx.fail("mkcursor needs access to the folder to open it"),
        Err(error) => return ctx.fail(error),
    }
    // Read the project file first, so its output folder can be skipped.
    let output = match host::read_file(&folder, PROJECT_FILE).await {
        Ok(Some(text)) => ProjectFile::try_from(text.as_slice())
            .ok()
            .and_then(|file| file.build)
            .and_then(|build| build.output)
            .filter(|output| output.is_relative())
            .map(|output| output.to_string_lossy().replace('\\', "/")),
        Ok(None) => {
            return ctx.fail(format!(
                "{} has no {PROJECT_FILE}; use New project to start one there",
                folder.name()
            ));
        }
        Err(error) => return ctx.fail(error),
    };
    let skip = [Some(mkcursor::project::DEFAULT_OUTPUT.to_string()), output]
        .into_iter()
        .flatten()
        .collect();
    match host::read_folder(&folder, skip).await {
        Ok(files) => match Session::new(Origin::Folder(folder.clone()), folder.name(), files) {
            Ok(session) => ctx.open(session),
            Err(error) => ctx.fail(error),
        },
        Err(error) => ctx.fail(error),
    }
}
