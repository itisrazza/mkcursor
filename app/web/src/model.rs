//! The open project, kept live in memory.
//!
//! [`Live`] holds one [`Project`] and changes it in place: an edit resolves
//! only the cursors it touches and reloads only their art, from images
//! decoded once. The project file is only written out when saved. Views
//! read an [`Analysis`], a snapshot rebuilt cheaply after every change.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    rc::Rc,
};

use indexmap::IndexMap;
use mkcursor::{
    core::project::{BuildDef, CursorDef},
    cursor::Cursor,
    export::{Build, Warning},
    io::ProjectStore,
    project::{self, BuildSettings, Metadata, PROJECT_FILE, Project},
    render::{Artwork, Images},
    roles::{self, Row},
    target::Target,
};

use crate::host::Files;

/// The session's files as the project's store, shared rather than copied.
/// What the project commits is kept beside them.
#[derive(Debug)]
struct SessionStore {
    files: Rc<Files>,
    written: HashMap<PathBuf, Vec<u8>>,
}

impl SessionStore {
    fn key(path: &Path) -> String {
        path.to_string_lossy().replace('\\', "/")
    }
}

impl ProjectStore for SessionStore {
    fn get(&self, path: &Path) -> std::io::Result<Vec<u8>> {
        self.written
            .get(path)
            .or_else(|| self.files.get(&Self::key(path)))
            .cloned()
            .ok_or(std::io::Error::from(std::io::ErrorKind::NotFound))
    }

    fn put(&mut self, path: &Path, data: &[u8]) -> std::io::Result<()> {
        self.written.insert(path.to_path_buf(), data.to_vec());
        Ok(())
    }

    fn list(&self, directory: &Path) -> std::io::Result<Vec<PathBuf>> {
        let mut paths: Vec<PathBuf> = self
            .files
            .keys()
            .map(PathBuf::from)
            .chain(self.written.keys().cloned())
            .filter(|path| path.parent() == Some(directory))
            .collect();
        paths.sort();
        paths.dedup();
        Ok(paths)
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

/// What the views show: the project as it stands and what mkcursor makes
/// of it.
pub struct Analysis {
    /// `mkcursor.toml` as it would be saved.
    pub text: String,
    pub dirty: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    /// `None` when the project didn't open; then only its text can be
    /// edited.
    pub metadata: Option<Metadata>,
    /// The `[build]` table as written, and what it resolves to.
    pub build: BuildDef,
    pub settings: Option<BuildSettings>,
    /// Each cursor's settings as written, and what they resolve to.
    pub definitions: IndexMap<String, CursorDef>,
    pub cursors: IndexMap<String, Cursor>,
    /// Each cursor's art, padded to the set's shared size, once every
    /// cursor's art loads.
    pub artwork: IndexMap<String, Artwork>,
    /// Image sizes in source units, by path.
    pub sizes: HashMap<String, (f64, f64)>,
    pub problems: Vec<Problem>,
    pub plans: Vec<(Target, Vec<Row>)>,
}

impl Analysis {
    pub fn errors(&self) -> usize {
        self.problems.iter().filter(|problem| problem.error).count()
    }

    /// The targets a cursor fills a role on.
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

/// The open project, changed in place.
pub struct Live {
    files: Rc<Files>,
    /// `None` while the project file doesn't open; `broken` then holds it.
    project: Option<Project>,
    broken: Option<(String, String)>,
    images: Images,
    /// Each cursor's art at its own size, or why it didn't load.
    artwork: IndexMap<String, Result<Artwork, String>>,
    saved: String,
    undo: Vec<String>,
    redo: Vec<String>,
}

impl Live {
    /// Opens `text` as the project file over `files`, as saved.
    pub fn open(files: Rc<Files>, text: String) -> Self {
        let mut live = Self {
            files,
            project: None,
            broken: None,
            images: Images::new(),
            artwork: IndexMap::new(),
            saved: text.clone(),
            undo: Vec::new(),
            redo: Vec::new(),
        };
        live.reopen(text);
        live
    }

    /// The project file as it would be saved.
    pub fn text(&self) -> String {
        match (&self.project, &self.broken) {
            (Some(project), _) => project.to_toml(),
            (None, Some((text, _))) => text.clone(),
            (None, None) => String::new(),
        }
    }

    pub fn project(&self) -> Option<&Project> {
        self.project.as_ref()
    }

    /// Changes the project as one step to undo. `change` returns the
    /// cursors whose images or hotspots it may have changed; cursors added
    /// or renamed are found without being listed. If it fails, the project
    /// is as it was.
    pub fn change(
        &mut self,
        change: impl FnOnce(&mut Project) -> Result<Vec<String>, project::Error>,
    ) -> Result<(), String> {
        let Some(project) = &mut self.project else {
            return Err("Fix mkcursor.toml first: it doesn't open".into());
        };
        let before = project.to_toml();
        match change(project) {
            Ok(touched) => {
                if project.to_toml() != before {
                    self.undo.push(before);
                    self.redo.clear();
                }
                self.refresh_artwork(&touched);
                Ok(())
            }
            Err(error) => {
                // A change may have done part of its work: go back whole.
                self.reopen(before);
                Err(describe(&error))
            }
        }
    }

    /// Replaces the project file's text, as typed: one step to undo.
    pub fn set_text(&mut self, text: String) {
        let current = self.text();
        if text != current {
            self.undo.push(current);
            self.redo.clear();
            self.reopen(text);
        }
    }

    pub fn undo(&mut self) -> bool {
        let Some(text) = self.undo.pop() else {
            return false;
        };
        self.redo.push(self.text());
        self.reopen(text);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(text) = self.redo.pop() else {
            return false;
        };
        self.undo.push(self.text());
        self.reopen(text);
        true
    }

    /// Marks the project as saved, now that its text has been written.
    pub fn saved(&mut self, text: String) {
        if let Some(project) = &mut self.project {
            // Keeps the commit baseline at what's on disk; the store only
            // holds it in memory.
            let _ = project.commit();
        }
        self.saved = text;
    }

    /// The project file as last saved or read.
    pub fn saved_text(&self) -> &str {
        &self.saved
    }

    /// Takes new files, such as art saved in another app, reloading only
    /// images whose bytes changed. A project file read from disk replaces
    /// this one when given, as one step to undo.
    pub fn replace_files(&mut self, files: Rc<Files>, disk_text: Option<String>) {
        self.files = files;
        let text = match disk_text {
            Some(disk) => {
                self.undo.push(self.text());
                self.redo.clear();
                self.saved = disk.clone();
                disk
            }
            None => self.text(),
        };
        self.reopen(text);
    }

    /// Opens `text` again over the current files. Decoded images are
    /// reused, so this costs little more than reading the text.
    fn reopen(&mut self, text: String) {
        let store = SessionStore {
            files: self.files.clone(),
            written: HashMap::from([(PathBuf::from(PROJECT_FILE), text.clone().into_bytes())]),
        };
        match Project::open_with(store) {
            Ok(project) => {
                self.project = Some(project);
                self.broken = None;
                self.artwork.clear();
                self.refresh_artwork(&[]);
                let project = self.project.as_ref().expect("just opened");
                let used: Vec<PathBuf> = project
                    .cursors
                    .values()
                    .flat_map(|cursor| {
                        let scales = cursor.scales.iter().map(|scaled| &scaled.display);
                        std::iter::once(&cursor.display)
                            .chain(scales)
                            .flat_map(|display| display.paths().into_iter().cloned())
                            .collect::<Vec<_>>()
                    })
                    .collect();
                self.images
                    .retain(|path| used.iter().any(|used| used == path));
            }
            Err(error) => {
                self.project = None;
                self.broken = Some((text, describe(&error)));
                self.artwork.clear();
            }
        }
    }

    /// Reloads `touched` cursors' art and any cursor that has none, drops
    /// art for cursors that are gone, and follows the project's order.
    fn refresh_artwork(&mut self, touched: &[String]) {
        let Some(project) = &self.project else {
            return;
        };
        let mut artwork = IndexMap::with_capacity(project.cursors.len());
        for (name, cursor) in &project.cursors {
            let kept = (!touched.contains(name))
                .then(|| self.artwork.shift_remove(name))
                .flatten();
            let art = kept.unwrap_or_else(|| {
                Artwork::load_with(project.store.as_ref(), cursor, &mut self.images)
                    .map_err(|error| describe(&error))
            });
            artwork.insert(name.clone(), art);
        }
        self.artwork = artwork;
    }

    /// What the views show.
    pub fn analyse(&mut self) -> Analysis {
        let text = self.text();
        let mut analysis = Analysis {
            dirty: text != self.saved,
            text,
            can_undo: !self.undo.is_empty(),
            can_redo: !self.redo.is_empty(),
            metadata: None,
            build: BuildDef::default(),
            settings: None,
            definitions: IndexMap::new(),
            cursors: IndexMap::new(),
            artwork: IndexMap::new(),
            sizes: HashMap::new(),
            problems: Vec::new(),
            plans: Vec::new(),
        };

        let Some(project) = &self.project else {
            if let Some((text, message)) = &self.broken {
                // Show what can still be read, so the list doesn't empty.
                if let Ok(file) = mkcursor::core::project::ProjectFile::try_from(text.as_bytes()) {
                    analysis.definitions = file.cursors;
                }
                let cursor = cursor_named(message, &analysis.definitions);
                analysis.problems.push(Problem {
                    error: true,
                    cursor,
                    target: None,
                    message: message.clone(),
                });
            }
            return analysis;
        };

        analysis.metadata = Some(project.metadata.clone());
        analysis.build = project.build_definition().clone();
        analysis.settings = Some(project.build.clone());
        analysis.cursors = project.cursors.clone();
        analysis.definitions = project
            .cursors
            .iter()
            .map(|(name, cursor)| (name.clone(), cursor.definition().clone()))
            .collect();
        analysis.plans = Target::ALL
            .iter()
            .map(|&target| (target, roles::plan(project, target)))
            .collect();
        for cursor in project.cursors.values() {
            for path in std::iter::once(&cursor.display)
                .chain(cursor.scales.iter().map(|scaled| &scaled.display))
                .flat_map(|display| display.paths())
            {
                if let Ok((source, _)) = self.images.load(project.store.as_ref(), path) {
                    let key = path.to_string_lossy().replace('\\', "/");
                    analysis.sizes.insert(key, source.size());
                }
            }
        }

        if let Err(error) = roles::validate(project) {
            let message = describe(&error);
            let cursor = cursor_named(&message, &analysis.definitions);
            analysis.problems.push(Problem {
                error: true,
                cursor,
                target: None,
                message,
            });
            return analysis;
        }

        let mut loaded = IndexMap::new();
        for (name, art) in &self.artwork {
            match art {
                Ok(art) => {
                    loaded.insert(name.clone(), art.clone());
                }
                Err(message) => analysis.problems.push(Problem {
                    error: true,
                    cursor: Some(name.clone()),
                    target: None,
                    message: format!("cursor `{name}`: {message}"),
                }),
            }
        }
        if analysis.errors() > 0 {
            return analysis;
        }

        match Build::from_artwork(project, loaded) {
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
            Err(error) => analysis.problems.push(Problem {
                error: true,
                cursor: None,
                target: None,
                message: describe(&error),
            }),
        }
        analysis
    }

    /// A build of the project as it stands, from the art already loaded.
    pub fn build(&self) -> Result<Build<'_>, String> {
        let project = self.project.as_ref().ok_or("mkcursor.toml doesn't open")?;
        let artwork = self
            .artwork
            .iter()
            .map(|(name, art)| art.clone().map(|art| (name.clone(), art)))
            .collect::<Result<IndexMap<_, _>, _>>()?;
        Build::from_artwork(project, artwork).map_err(|error| describe(&error))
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

#[cfg(test)]
mod tests {
    use mkcursor::core::project::Hotspot;

    use super::*;
    use crate::files;

    fn example() -> Live {
        let mut files = files::example();
        let text = String::from_utf8(files.remove(PROJECT_FILE).unwrap()).unwrap();
        Live::open(Rc::new(files), text)
    }

    #[test]
    fn the_example_has_warnings_but_no_errors() {
        let analysis = example().analyse();
        assert_eq!(analysis.errors(), 0, "{:?}", analysis.problems);
        assert!(!analysis.problems.is_empty(), "Windows skips some cursors");
        assert_eq!(analysis.artwork.len(), analysis.definitions.len());
        assert!(analysis.targets_of("default").contains(&Target::Windows));
        assert!(!analysis.targets_of("alias").contains(&Target::Windows));
        assert!(!analysis.dirty);
    }

    #[test]
    fn edits_change_the_project_in_place() {
        let mut live = example();
        let decoded = live.images.len();
        live.change(|project| {
            project.edit_cursor("wait", |cursor| {
                cursor.hotspot = Some(Hotspot { x: 2.0, y: 3.0 })
            })?;
            Ok(vec!["wait".into()])
        })
        .unwrap();
        let analysis = live.analyse();
        assert_eq!(analysis.cursors["wait"].hotspot.x, 2.0);
        assert!(
            analysis.text.contains("hotspot = [2, 3]"),
            "{}",
            analysis.text
        );
        assert!(analysis.dirty && analysis.can_undo);
        assert_eq!(live.images.len(), decoded, "no image was decoded again");

        assert!(live.undo());
        assert!(!live.analyse().dirty, "undo goes back to as saved");
        assert!(live.redo());
        assert_eq!(live.analyse().cursors["wait"].hotspot.y, 3.0);
    }

    #[test]
    fn failed_changes_leave_the_project_as_it_was() {
        let mut live = example();
        let before = live.text();
        let error = live
            .change(|project| {
                project.edit_cursor("wait", |cursor| {
                    cursor.hotspot = Some(Hotspot { x: 1.0, y: 1.0 })
                })?;
                project.add_cursor("wait", CursorDef::default())?;
                Ok(Vec::new())
            })
            .unwrap_err();
        assert!(error.contains("already"), "{error}");
        assert_eq!(live.text(), before);
        assert!(!live.analyse().can_undo);
    }

    #[test]
    fn problems_name_the_cursor_they_are_about() {
        let mut live = example();
        live.change(|project| {
            project.add_cursor(
                "ghost",
                CursorDef {
                    file: Some("ghost.svg".into()),
                    ..CursorDef::default()
                },
            )?;
            Ok(Vec::new())
        })
        .unwrap();
        let analysis = live.analyse();
        let error = analysis
            .problems
            .iter()
            .find(|p| p.error)
            .expect("an error");
        assert_eq!(error.cursor.as_deref(), Some("ghost"), "{}", error.message);
    }

    #[test]
    fn broken_text_is_one_error_and_stays_editable() {
        let mut live = example();
        live.set_text("name = ".into());
        let analysis = live.analyse();
        assert_eq!(analysis.errors(), 1);
        assert!(analysis.metadata.is_none());
        assert_eq!(analysis.text, "name = ");
        assert!(live.change(|_| Ok(Vec::new())).is_err());
        assert!(live.undo());
        assert!(live.analyse().metadata.is_some());
    }
}
