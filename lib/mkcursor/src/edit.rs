//! Changing a project file in place, as the apps do.
//!
//! [`Document`] edits `mkcursor.toml` as text, so comments, key order and
//! formatting the author chose survive. It only writes what it's told to and
//! checks nothing beyond the file being TOML: open the result with
//! [`Project::open_with`](crate::project::Project::open_with) to check it.

use std::{
    fmt,
    path::{Path, PathBuf},
    str::FromStr,
};

use indexmap::IndexMap;
use mkcursor_core::{
    Assignment,
    project::{BuildDef, CursorDef, Hotspot as CoreHotspot, ProjectFile, Roles, ScaleDef},
};
use toml_edit::{Array, DocumentMut, Item, Table, TableLike, Value};

use crate::{cursor::Hotspot, project::PROJECT_FILE, target::Target};

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum Error {
    #[error("{PROJECT_FILE} isn't valid TOML: {0}")]
    Parse(String),

    #[error("there's no cursor `{0}`")]
    NoCursor(String),

    #[error("there's already a cursor `{0}`")]
    CursorExists(String),

    #[error("a cursor needs a name")]
    EmptyName,

    #[error("`{0}` isn't a table, so mkcursor can't edit inside it")]
    NotATable(String),
}

/// A project file being edited.
#[derive(Debug, Clone)]
pub struct Document {
    document: DocumentMut,
}

impl FromStr for Document {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        text.parse()
            .map(|document| Self { document })
            .map_err(|error: toml_edit::TomlError| Error::Parse(error.message().to_string()))
    }
}

impl fmt::Display for Document {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.document.fmt(f)
    }
}

impl Document {
    /// A project file with no cursors.
    pub fn new(name: &str, author: &str) -> Self {
        let mut document = DocumentMut::new();
        document["version"] = toml_edit::value(i64::from(ProjectFile::VERSION));
        document["name"] = toml_edit::value(name);
        document["author"] = toml_edit::value(author);
        Self { document }
    }

    pub fn set_name(&mut self, name: &str) {
        set(self.document.as_table_mut(), "name", Some(name.into()));
    }

    pub fn set_author(&mut self, author: &str) {
        set(self.document.as_table_mut(), "author", Some(author.into()));
    }

    pub fn set_license(&mut self, license: Option<&str>) {
        set(
            self.document.as_table_mut(),
            "license",
            license.map(Value::from),
        );
    }

    /// Adds an empty `[cursors.<name>]` table after the other cursors.
    pub fn add_cursor(&mut self, name: &str) -> Result<(), Error> {
        if name.is_empty() {
            return Err(Error::EmptyName);
        }
        let cursors = self.cursors()?;
        if cursors.contains_key(name) {
            return Err(Error::CursorExists(name.to_string()));
        }
        cursors.insert(name, Item::Table(Table::new()));
        Ok(())
    }

    pub fn remove_cursor(&mut self, name: &str) -> Result<(), Error> {
        self.cursors()?
            .remove(name)
            .map(drop)
            .ok_or_else(|| Error::NoCursor(name.to_string()))
    }

    /// Renames a cursor, keeping its place in the file.
    pub fn rename_cursor(&mut self, from: &str, to: &str) -> Result<(), Error> {
        if to.is_empty() {
            return Err(Error::EmptyName);
        }
        if from == to {
            return Ok(());
        }
        let cursors = self.cursors()?;
        if cursors.contains_key(to) {
            return Err(Error::CursorExists(to.to_string()));
        }
        let item = cursors
            .remove(from)
            .ok_or_else(|| Error::NoCursor(from.to_string()))?;
        // A table keeps its position in the document, so it prints where it
        // was.
        cursors.insert(to, item);
        Ok(())
    }

    /// Sets `assign`, or removes it so the name decides.
    pub fn set_assign(&mut self, cursor: &str, assign: Option<Assignment>) -> Result<(), Error> {
        let value = assign.map(|assignment| Value::from(assignment.name()));
        set(self.cursor(cursor)?, "assign", value);
        Ok(())
    }

    pub fn set_hotspot(&mut self, cursor: &str, hotspot: Option<Hotspot>) -> Result<(), Error> {
        set(self.cursor(cursor)?, "hotspot", hotspot.map(point));
        Ok(())
    }

    /// Sets the image of a static cursor, or removes it so the name decides.
    pub fn set_file(&mut self, cursor: &str, file: Option<&Path>) -> Result<(), Error> {
        set(self.cursor(cursor)?, "file", file.map(path));
        Ok(())
    }

    /// Makes the cursor animated with `frames`, replacing `file`, or static
    /// again with `None`, dropping `frame-duration`.
    pub fn set_frames(&mut self, cursor: &str, frames: Option<&[PathBuf]>) -> Result<(), Error> {
        let table = self.cursor(cursor)?;
        match frames {
            Some(frames) => {
                set(table, "file", None);
                let array: Array = frames.iter().map(|frame| path(frame)).collect();
                set(table, "frames", Some(Value::Array(array)));
            }
            None => {
                set(table, "frames", None);
                set(table, "frame-duration", None);
            }
        }
        Ok(())
    }

    pub fn set_frame_duration(
        &mut self,
        cursor: &str,
        duration_ms: Option<u32>,
    ) -> Result<(), Error> {
        let value = duration_ms.map(|duration| Value::from(i64::from(duration)));
        set(self.cursor(cursor)?, "frame-duration", value);
        Ok(())
    }

    /// Sets the roles the cursor claims on `target` with `target.<key>`. No
    /// roles removes the claim.
    pub fn set_claims(
        &mut self,
        cursor: &str,
        target: Target,
        roles: &[&str],
    ) -> Result<(), Error> {
        let table = self.cursor(cursor)?;
        let value = match roles {
            [] => None,
            [role] => Some(Value::from(*role)),
            roles => Some(Value::Array(roles.iter().copied().collect())),
        };

        let claims = child(table, "target", value.is_some())?;
        if let Some(claims) = claims {
            set(claims, target.key(), value);
            if claims.is_empty() {
                table.remove("target");
            }
        }
        Ok(())
    }

    /// Sets the hotspot of an image drawn for `scale` (as written in the
    /// file, such as `"1.5"`), in that image's pixels. `None` goes back to
    /// the cursor's hotspot times the scale, dropping the scale's entry if
    /// nothing else is in it.
    pub fn set_scale_hotspot(
        &mut self,
        cursor: &str,
        scale: &str,
        hotspot: Option<Hotspot>,
    ) -> Result<(), Error> {
        let table = self.cursor(cursor)?;
        let create = hotspot.is_some();
        let Some(scales) = child(table, "scales", create)? else {
            return Ok(());
        };
        if let Some(entry) = child(scales, scale, create)? {
            set(entry, "hotspot", hotspot.map(point));
            if entry.is_empty() {
                scales.remove(scale);
            }
        }
        if scales.is_empty() {
            table.remove("scales");
        }
        Ok(())
    }

    /// Sets `build.targets`, or removes it to build every target.
    pub fn set_build_targets(&mut self, targets: Option<&[Target]>) -> Result<(), Error> {
        let value = targets
            .map(|targets| Value::Array(targets.iter().map(|target| target.key()).collect()));
        self.set_build("targets", value)
    }

    /// Sets `build.output`, or removes it to build into `output`.
    pub fn set_build_output(&mut self, output: Option<&Path>) -> Result<(), Error> {
        self.set_build("output", output.map(path))
    }

    fn set_build(&mut self, key: &str, value: Option<Value>) -> Result<(), Error> {
        let root = self.document.as_table_mut();
        if let Some(build) = child_as(root, "build", value.is_some(), false)? {
            set(build, key, value);
            if build.is_empty() {
                root.remove("build");
            }
        }
        Ok(())
    }

    /// Writes the name, author and licence where they differ from the file.
    pub(crate) fn sync_metadata(&mut self, name: &str, author: &str, license: Option<&str>) {
        let current = |document: &DocumentMut, key: &str| {
            document.get(key).and_then(Item::as_str).map(str::to_string)
        };
        if current(&self.document, "name").as_deref() != Some(name) {
            self.set_name(name);
        }
        if current(&self.document, "author").as_deref() != Some(author) {
            self.set_author(author);
        }
        if current(&self.document, "license").as_deref() != license {
            self.set_license(license);
        }
    }

    /// Writes the `[build]` keys that differ between `before`, as the file
    /// holds them, and `after`.
    pub(crate) fn sync_build(&mut self, before: &BuildDef, after: &BuildDef) {
        if before.targets != after.targets {
            let value = after
                .targets
                .as_ref()
                .map(|targets| Value::Array(targets.iter().map(String::as_str).collect()));
            self.set_build("targets", value)
                .expect("the file parsed, so `build` is a table");
        }
        if before.output != after.output {
            self.set_build("output", after.output.as_deref().map(path))
                .expect("the file parsed, so `build` is a table");
        }
    }

    /// Writes the cursor's keys that differ between `before`, as the file
    /// holds them, and `after`.
    pub(crate) fn sync_cursor(
        &mut self,
        name: &str,
        before: &CursorDef,
        after: &CursorDef,
    ) -> Result<(), Error> {
        if before == after {
            return Ok(());
        }
        let table = self.cursor(name)?;
        if before.assign != after.assign {
            set(table, "assign", after.assign.map(|a| Value::from(a.name())));
        }
        if before.hotspot != after.hotspot {
            set(table, "hotspot", after.hotspot.map(core_point));
        }
        if before.file != after.file {
            set(table, "file", after.file.as_deref().map(path));
        }
        if before.frames != after.frames {
            set(table, "frames", after.frames.as_deref().map(paths));
        }
        if before.frame_duration != after.frame_duration {
            let value = after.frame_duration.map(|ms| Value::from(i64::from(ms)));
            set(table, "frame-duration", value);
        }
        if before.target != after.target {
            sync_entries(
                table,
                "target",
                &before.target,
                &after.target,
                |claims, key, roles| {
                    set(claims, key, roles.map(roles_value));
                    Ok(())
                },
            )?;
        }
        if before.scales != after.scales {
            sync_entries(
                table,
                "scales",
                &before.scales,
                &after.scales,
                |scales, key, scale| {
                    let empty = ScaleDef::default();
                    let scale = scale.unwrap_or(&empty);
                    if let Some(entry) = child(scales, key, *scale != empty)? {
                        set(entry, "file", scale.file.as_deref().map(path));
                        set(entry, "frames", scale.frames.as_deref().map(paths));
                        set(entry, "hotspot", scale.hotspot.map(core_point));
                        if entry.is_empty() {
                            scales.remove(key);
                        }
                    }
                    Ok(())
                },
            )?;
        }
        Ok(())
    }

    fn cursors(&mut self) -> Result<&mut dyn TableLike, Error> {
        let root = self.document.as_table_mut();
        if !root.contains_key("cursors") {
            let mut cursors = Table::new();
            cursors.set_implicit(true);
            root.insert("cursors", Item::Table(cursors));
        }
        root.get_mut("cursors")
            .and_then(Item::as_table_like_mut)
            .ok_or_else(|| Error::NotATable("cursors".into()))
    }

    fn cursor(&mut self, name: &str) -> Result<&mut dyn TableLike, Error> {
        self.cursors()?
            .get_mut(name)
            .ok_or_else(|| Error::NoCursor(name.to_string()))?
            .as_table_like_mut()
            .ok_or_else(|| Error::NotATable(format!("cursors.{name}")))
    }
}

/// The table at `key` in `parent`, made if it's missing and `create` is
/// set: as dotted keys (`target.windows = …`) inside a cursor, as a
/// `[header]` at the top level.
fn child<'a>(
    parent: &'a mut dyn TableLike,
    key: &str,
    create: bool,
) -> Result<Option<&'a mut dyn TableLike>, Error> {
    child_as(parent, key, create, true)
}

fn child_as<'a>(
    parent: &'a mut dyn TableLike,
    key: &str,
    create: bool,
    dotted: bool,
) -> Result<Option<&'a mut dyn TableLike>, Error> {
    if !parent.contains_key(key) {
        if !create {
            return Ok(None);
        }
        let mut table = Table::new();
        table.set_dotted(dotted);
        parent.insert(key, Item::Table(table));
    }
    parent
        .get_mut(key)
        .and_then(Item::as_table_like_mut)
        .map(Some)
        .ok_or_else(|| Error::NotATable(key.to_string()))
}

/// Sets or removes a value, keeping an existing value's comments and
/// spacing.
fn set(table: &mut dyn TableLike, key: &str, value: Option<Value>) {
    match (value, table.get_mut(key)) {
        (None, _) => {
            table.remove(key);
        }
        (Some(mut value), Some(Item::Value(old))) => {
            *value.decor_mut() = old.decor().clone();
            *old = value;
        }
        (Some(value), _) => {
            table.insert(key, Item::Value(value));
        }
    }
}

/// Updates the entries of the table `key` that differ between `before`
/// and `after`, creating it as dotted keys when needed and removing it
/// once empty.
fn sync_entries<T: PartialEq>(
    table: &mut dyn TableLike,
    key: &str,
    before: &IndexMap<String, T>,
    after: &IndexMap<String, T>,
    mut write: impl FnMut(&mut dyn TableLike, &str, Option<&T>) -> Result<(), Error>,
) -> Result<(), Error> {
    let Some(entries) = child(table, key, !after.is_empty())? else {
        return Ok(());
    };
    let keys = before
        .keys()
        .chain(after.keys().filter(|k| !before.contains_key(*k)));
    for entry in keys {
        if before.get(entry) != after.get(entry) {
            write(entries, entry, after.get(entry))?;
        }
    }
    if entries.is_empty() {
        table.remove(key);
    }
    Ok(())
}

fn roles_value(roles: &Roles) -> Value {
    match roles {
        Roles::One(role) => Value::from(role.as_str()),
        Roles::Many(roles) => Value::Array(roles.iter().map(String::as_str).collect()),
    }
}

fn core_point(hotspot: CoreHotspot) -> Value {
    point(Hotspot::new(hotspot.x, hotspot.y))
}

fn paths(frames: &[PathBuf]) -> Value {
    Value::Array(frames.iter().map(|frame| path(frame)).collect())
}

/// `[x, y]`, with whole numbers written without a decimal point.
fn point(Hotspot { x, y }: Hotspot) -> Value {
    let number = |n: f64| match n.fract() == 0.0 && n.abs() < 1e15 {
        true => Value::from(n as i64),
        false => Value::from(n),
    };
    Value::Array(Array::from_iter([number(x), number(y)]))
}

/// A path written with `/`, which every system mkcursor runs on reads.
fn path(path: &Path) -> Value {
    Value::from(path.to_string_lossy().replace('\\', "/"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{io::MemoryStore, io::ProjectStore, project::Project};

    const PROJECT: &str = r#"# Drawn in Figma.
version = 0
name = "Test"
author = "Me" # that's me

[cursors.default]
hotspot = [1, 2] # the tip

[cursors.pointer]
file = "hand.svg"
"#;

    fn document() -> Document {
        PROJECT.parse().expect("project parses")
    }

    fn edited(edit: impl FnOnce(&mut Document) -> Result<(), Error>) -> String {
        let mut document = document();
        edit(&mut document).expect("edit applies");
        document.to_string()
    }

    #[test]
    fn untouched_documents_print_as_read() {
        assert_eq!(document().to_string(), PROJECT);
    }

    #[test]
    fn edits_keep_comments_and_order() {
        type Edit = fn(&mut Document) -> Result<(), Error>;
        let cases: [(&str, Edit, &str); 8] = [
            (
                "hotspot",
                |d| d.set_hotspot("default", Some(Hotspot::new(3.0, 4.5))),
                "hotspot = [3, 4.5] # the tip\n",
            ),
            (
                "author",
                |d| {
                    d.set_author("You");
                    Ok(())
                },
                "author = \"You\" # that's me\n",
            ),
            (
                "assign",
                |d| d.set_assign("pointer", Some(Assignment::Alias)),
                "[cursors.pointer]\nfile = \"hand.svg\"\nassign = \"alias\"\n",
            ),
            (
                "rename",
                |d| d.rename_cursor("default", "arrow"),
                "[cursors.arrow]\nhotspot = [1, 2] # the tip\n\n[cursors.pointer]",
            ),
            (
                "claims",
                |d| d.set_claims("pointer", Target::Windows, &["hand", "pin"]),
                "target.windows = [\"hand\", \"pin\"]\n",
            ),
            (
                "frames",
                |d| {
                    d.set_frames(
                        "pointer",
                        Some(&[PathBuf::from("a\\1.svg"), "a/2.svg".into()]),
                    )
                },
                "[cursors.pointer]\nframes = [\"a/1.svg\", \"a/2.svg\"]\n",
            ),
            (
                "build",
                |d| d.set_build_targets(Some(&[Target::Windows, Target::Web])),
                "[build]\ntargets = [\"windows\", \"web\"]\n",
            ),
            (
                "add",
                |d| d.add_cursor("wait"),
                "file = \"hand.svg\"\n\n[cursors.wait]\n",
            ),
        ];
        for (description, edit, expected) in cases {
            let text = edited(edit);
            assert!(
                text.starts_with("# Drawn in Figma.\n"),
                "{description}:\n{text}"
            );
            assert!(text.contains(expected), "{description}:\n{text}");
        }
    }

    #[test]
    fn removing_values_drops_emptied_tables() {
        let text = edited(|d| {
            d.set_claims("default", Target::Windows, &["pin"])?;
            d.set_claims("default", Target::Windows, &[])?;
            d.set_scale_hotspot("default", "1.5", Some(Hotspot::new(1.0, 3.0)))?;
            d.set_scale_hotspot("default", "1.5", None)?;
            d.set_build_output(Some(Path::new("dist")))?;
            d.set_build_output(None)?;
            d.set_frames("pointer", None)
        });
        assert_eq!(text, PROJECT);
    }

    #[test]
    fn refuses_impossible_edits() {
        let mut document = document();
        let cases = [
            (
                document.add_cursor("default"),
                Error::CursorExists("default".into()),
            ),
            (document.add_cursor(""), Error::EmptyName),
            (
                document.remove_cursor("nope"),
                Error::NoCursor("nope".into()),
            ),
            (
                document.rename_cursor("default", "pointer"),
                Error::CursorExists("pointer".into()),
            ),
            (
                document.set_hotspot("nope", None),
                Error::NoCursor("nope".into()),
            ),
        ];
        for (result, expected) in cases {
            assert_eq!(result, Err(expected));
        }
        assert!(matches!(
            "version = ".parse::<Document>(),
            Err(Error::Parse(_))
        ));
    }

    #[test]
    fn edited_projects_open() {
        let mut document = Document::new("New", "Me");
        document.add_cursor("default").unwrap();
        document
            .set_hotspot("default", Some(Hotspot::new(1.0, 1.0)))
            .unwrap();
        document.add_cursor("busy").unwrap();
        document
            .set_assign("busy", Some(Assignment::Progress))
            .unwrap();
        document
            .set_frames("busy", Some(&["a.svg".into(), "b.svg".into()]))
            .unwrap();
        document.set_frame_duration("busy", Some(40)).unwrap();
        document
            .set_scale_hotspot("busy", "2", Some(Hotspot::new(3.0, 3.0)))
            .unwrap();
        document
            .set_claims("busy", Target::Windows, &["app-starting"])
            .unwrap();
        document.set_license(Some("MIT License"));
        document
            .set_build_targets(Some(&[Target::Xcursor]))
            .unwrap();

        let mut store = MemoryStore::new();
        for (file, data) in [
            (PROJECT_FILE, document.to_string()),
            ("default.svg", "<svg/>".to_string()),
            ("a.svg", "<svg/>".to_string()),
            ("b.svg", "<svg/>".to_string()),
            ("a@2x.svg", "<svg/>".to_string()),
            ("b@2x.svg", "<svg/>".to_string()),
        ] {
            store.put(Path::new(file), data.as_bytes()).unwrap();
        }
        let project = Project::open_with(store).unwrap_or_else(|error| {
            panic!("{error}:\n{document}");
        });
        assert_eq!(project.build.targets, [Target::Xcursor]);
        assert_eq!(project.cursors["busy"].claims["windows"], ["app-starting"]);
        assert_eq!(
            project.cursors["busy"].scales[0].hotspot,
            Hotspot::new(3.0, 3.0)
        );
    }
}
