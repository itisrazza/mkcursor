//! The open project, what mkcursor makes of it, and the actions that change
//! it.

use std::{path::Path, rc::Rc};

use indexmap::IndexMap;
use leptos::prelude::*;
use mkcursor::{
    core::project::{BuildDef, CursorDef, ProjectFile},
    edit::{self, Document},
    export::{Build, Warning},
    io::{MemoryStore, ProjectStore},
    project::{PROJECT_FILE, Project},
    render::Artwork,
    roles::{self, Row},
    target::Target,
};

use crate::{
    files,
    host::{self, Files, Folder},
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

/// The open project.
#[derive(Clone, Debug)]
pub struct Session {
    pub origin: Origin,
    /// The folder's name, used for zips and titles.
    pub title: String,
    /// The project's files, `mkcursor.toml` aside.
    pub files: Rc<Files>,
    /// `mkcursor.toml` as edited.
    pub text: String,
    /// `mkcursor.toml` as last saved or read.
    pub saved: String,
    pub undo: Vec<String>,
    pub redo: Vec<String>,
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
            saved: text.clone(),
            text,
            undo: Vec::new(),
            redo: Vec::new(),
        })
    }

    pub fn is_dirty(&self) -> bool {
        self.text != self.saved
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

/// Something wrong with the project, for the problems panel.
#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    pub error: bool,
    /// The cursor it's about, to select when clicked.
    pub cursor: Option<String>,
    pub target: Option<Target>,
    pub message: String,
}

/// What mkcursor makes of the project as it stands.
pub struct Analysis {
    /// Cursor definitions as written, for showing what's set and what's
    /// defaulted.
    pub definitions: IndexMap<String, CursorDef>,
    pub build: BuildDef,
    pub project: Option<Project>,
    /// Each cursor's art, once every image loads.
    pub artwork: IndexMap<String, Artwork>,
    pub problems: Vec<Problem>,
    pub plans: Vec<(Target, Vec<Row>)>,
}

impl Analysis {
    pub fn new(files: &Files, text: &str) -> Self {
        let mut analysis = Self {
            definitions: IndexMap::new(),
            build: BuildDef::default(),
            project: None,
            artwork: IndexMap::new(),
            problems: Vec::new(),
            plans: Vec::new(),
        };

        match ProjectFile::try_from(text.as_bytes()) {
            Ok(file) => {
                analysis.definitions = file.cursors;
                analysis.build = file.build.unwrap_or_default();
            }
            Err(error) => {
                analysis.error(None, describe(&error));
                return analysis;
            }
        }

        let mut store = MemoryStore::new();
        for (path, data) in files {
            let _ = store.put(Path::new(path), data);
        }
        let _ = store.put(Path::new(PROJECT_FILE), text.as_bytes());

        let project = match Project::open_with(store) {
            Ok(project) => project,
            Err(error) => {
                let cursor = cursor_named(&error.to_string(), &analysis.definitions);
                analysis.error(cursor, describe(&error));
                return analysis;
            }
        };

        analysis.plans = Target::ALL
            .iter()
            .map(|&target| (target, roles::plan(&project, target)))
            .collect();

        match Build::new(&project) {
            Ok(build) => {
                for &target in &project.build.targets {
                    for warning in build.warnings(target) {
                        analysis.problems.push(Problem {
                            error: false,
                            cursor: Some(warning_cursor(&warning).to_string()),
                            target: Some(target),
                            message: warning.to_string(),
                        });
                    }
                }
                analysis.artwork = build.artwork;
            }
            Err(error) => {
                let cursor = cursor_named(&describe(&error), &analysis.definitions);
                analysis.error(cursor, describe(&error));
            }
        }

        analysis.project = Some(project);
        analysis
    }

    fn error(&mut self, cursor: Option<String>, message: String) {
        self.problems.push(Problem {
            error: true,
            cursor,
            target: None,
            message,
        });
    }

    pub fn errors(&self) -> usize {
        self.problems.iter().filter(|problem| problem.error).count()
    }

    /// The targets each cursor fills a role on.
    pub fn targets_of(&self, cursor: &str) -> Vec<Target> {
        self.plans
            .iter()
            .filter(|(_, rows)| {
                rows.iter()
                    .any(|row| row.fill.as_ref().is_some_and(|(name, _)| name == cursor))
            })
            .map(|(target, _)| *target)
            .collect()
    }

    pub fn plan(&self, target: Target) -> &[Row] {
        self.plans
            .iter()
            .find(|(candidate, _)| *candidate == target)
            .map(|(_, rows)| rows.as_slice())
            .unwrap_or_default()
    }

    /// The shared size every cursor is padded to at 1x.
    pub fn base_size(&self) -> Option<u32> {
        self.artwork.values().next().map(Artwork::base_size)
    }
}

/// An error with its causes, as one line.
pub fn describe(error: &dyn std::error::Error) -> String {
    let mut message = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        message.push_str(": ");
        message.push_str(&cause.to_string());
        source = cause.source();
    }
    message
}

fn warning_cursor(warning: &Warning) -> &str {
    match warning {
        Warning::Unassigned { cursor }
        | Warning::Unsupported { cursor, .. }
        | Warning::Shadowed { cursor, .. }
        | Warning::StaticOnly { cursor }
        | Warning::UniformDuration { cursor, .. } => cursor,
    }
}

/// The first cursor an error message names in backticks.
fn cursor_named(message: &str, definitions: &IndexMap<String, CursorDef>) -> Option<String> {
    message
        .split('`')
        .skip(1)
        .step_by(2)
        .find(|name| definitions.contains_key(*name))
        .map(str::to_string)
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
        let analysis = Analysis::new(&session.files, &session.text);
        self.selected
            .set(analysis.definitions.keys().next().cloned());
        if let (Some(folder), Some(project)) = (session.folder(), &analysis.project) {
            let folder = folder.clone();
            let name = project.metadata.name.clone();
            let author = project.metadata.author.clone();
            let cursors = project.cursors.len() as u32;
            leptos::task::spawn_local(async move {
                host::remember_project(&folder, &name, &author, cursors).await;
            });
        }
        self.analysis.set(Some(Rc::new(analysis)));
        self.session.set(Some(session));
        self.view.set(View::Cursors);
        self.notice.set(None);
    }

    pub fn close(&self) {
        files::forget_file_urls();
        self.session.set(None);
        self.analysis.set(None);
        self.selected.set(None);
    }

    fn analyse(&self) {
        let analysis = self.session.with_untracked(|session| {
            session
                .as_ref()
                .map(|session| Analysis::new(&session.files, &session.text))
        });
        self.analysis.set(analysis.map(Rc::new));
    }

    /// Replaces the project file's text, as one step to undo.
    pub fn set_text(&self, text: String) {
        let mut changed = false;
        self.session.update(|session| {
            if let Some(session) = session
                && session.text != text
            {
                let old = std::mem::replace(&mut session.text, text);
                session.undo.push(old);
                session.redo.clear();
                changed = true;
            }
        });
        if changed {
            self.analyse();
        }
    }

    /// Changes the project file through [`Document`], keeping its comments
    /// and order.
    pub fn edit(&self, change: impl FnOnce(&mut Document) -> Result<(), edit::Error>) {
        let Some(text) = self
            .session
            .with_untracked(|session| session.as_ref().map(|session| session.text.clone()))
        else {
            return;
        };
        let result = text
            .parse::<Document>()
            .and_then(|mut document| change(&mut document).map(|()| document.to_string()));
        match result {
            Ok(text) => self.set_text(text),
            Err(error) => self.fail(error.to_string()),
        }
    }

    pub fn undo(&self) {
        self.step(|session| {
            let text = session.undo.pop()?;
            let current = std::mem::replace(&mut session.text, text);
            session.redo.push(current);
            Some(())
        });
    }

    pub fn redo(&self) {
        self.step(|session| {
            let text = session.redo.pop()?;
            let current = std::mem::replace(&mut session.text, text);
            session.undo.push(current);
            Some(())
        });
    }

    fn step(&self, change: impl FnOnce(&mut Session) -> Option<()>) {
        let mut changed = false;
        self.session.update(|session| {
            changed = session.as_mut().and_then(change).is_some();
        });
        if changed {
            self.analyse();
        }
    }

    /// Writes the project file into its folder, or downloads the project
    /// as a zip when it has none.
    pub fn save(&self) {
        let Some(session) = self.session.get_untracked() else {
            return;
        };
        let ctx = *self;
        match session.origin.clone() {
            Origin::Folder(folder) => leptos::task::spawn_local(async move {
                match host::write_file(&folder, PROJECT_FILE, session.text.as_bytes()).await {
                    Ok(()) => {
                        ctx.session.update(|current| {
                            if let Some(current) = current {
                                current.saved = session.text.clone();
                            }
                        });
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
                        .chain([(PROJECT_FILE, session.text.as_bytes())]),
                );
                host::download(&format!("{}.zip", session.title), &zip, "application/zip");
                self.session.update(|current| {
                    if let Some(current) = current {
                        current.saved = session.text.clone();
                    }
                });
                self.say("Downloaded the project as a zip");
            }
        }
    }

    /// Reads the project's folder again, picking up art changed in other
    /// apps. A project file changed on disk replaces this one only if this
    /// one has no unsaved changes.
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

            let changed = *session.files != files;
            let mut text_changed = false;
            ctx.session.update(|current| {
                let Some(current) = current else { return };
                current.files = Rc::new(files);
                if let Some(disk) = disk
                    && disk != current.saved
                {
                    if current.is_dirty() {
                        ctx.fail(format!(
                            "{PROJECT_FILE} changed on disk; saving will overwrite it"
                        ));
                    } else {
                        current
                            .undo
                            .push(std::mem::replace(&mut current.text, disk.clone()));
                        current.saved = disk;
                        text_changed = true;
                    }
                }
            });
            if changed || text_changed {
                files::forget_file_urls();
                ctx.analyse();
                if !quiet {
                    ctx.say("Reloaded the project's files");
                }
            } else if !quiet {
                ctx.say("Nothing changed on disk");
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

#[cfg(test)]
mod tests {
    use super::*;

    fn analyse(mut files: Files) -> Analysis {
        let text = String::from_utf8(files.remove(PROJECT_FILE).unwrap()).unwrap();
        Analysis::new(&files, &text)
    }

    #[test]
    fn the_example_has_warnings_but_no_errors() {
        let analysis = analyse(files::example());
        assert_eq!(analysis.errors(), 0, "{:?}", analysis.problems);
        assert!(!analysis.problems.is_empty(), "Windows skips some cursors");
        assert_eq!(analysis.artwork.len(), analysis.definitions.len());
        assert!(analysis.targets_of("default").contains(&Target::Windows));
        assert!(!analysis.targets_of("alias").contains(&Target::Windows));
    }

    #[test]
    fn problems_name_the_cursor_they_are_about() {
        let mut files = files::example();
        let text = String::from_utf8(files[PROJECT_FILE].clone()).unwrap();
        files.insert(
            PROJECT_FILE.into(),
            format!("{text}\n[cursors.ghost]\nfile = \"ghost.svg\"\n").into_bytes(),
        );
        let analysis = analyse(files);
        let error = analysis
            .problems
            .iter()
            .find(|p| p.error)
            .expect("an error");
        assert_eq!(error.cursor.as_deref(), Some("ghost"), "{}", error.message);
    }

    #[test]
    fn broken_toml_is_one_error() {
        let analysis = Analysis::new(&Files::new(), "name = ");
        assert_eq!(analysis.errors(), 1);
        assert!(analysis.project.is_none());
    }
}
