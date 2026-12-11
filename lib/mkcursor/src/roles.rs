//! Deciding which cursor fills each target role.
//!
//! For every role, in order:
//!
//! 1. a cursor claiming it explicitly with `target.<key> = "<role>"`;
//! 2. a cursor whose `assign` is the role's direct match;
//! 3. a cursor whose `assign` is one of the role's fallbacks, in the order
//!    the target lists them.
//!
//! Two cursors claiming the same role explicitly, or sharing an `assign`,
//! are rejected by [`validate`] rather than resolved by file order.

use std::fmt;

use indexmap::IndexMap;
use mkcursor_core::{Assignment, Slot, macursor, windows, xcursor};

use crate::{project::Project, target::Target};

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum Error {
    #[error(
        "cursor `{cursor}`: `target.{target}` isn't a target with its own roles; use one of {}",
        list(valid)
    )]
    UnknownTarget {
        cursor: String,
        target: String,
        valid: Vec<&'static str>,
    },

    #[error(
        "cursor `{cursor}`: `{role}` isn't a {target} role; use one of {}",
        list(valid)
    )]
    UnknownRole {
        cursor: String,
        target: String,
        role: String,
        valid: Vec<&'static str>,
    },

    #[error(
        "cursors {} all have `assign = \"{}\"`; give each role to one cursor, and use `target.<key>` for target-specific art",
        list(cursors),
        assignment.name()
    )]
    DuplicateAssignment {
        assignment: Assignment,
        cursors: Vec<String>,
    },

    #[error(
        "cursors {} all claim the {target} role `{role}`; keep it on one of them",
        list(cursors)
    )]
    Collision {
        target: String,
        role: String,
        cursors: Vec<String>,
    },
}

fn list(items: &[impl AsRef<str>]) -> String {
    items
        .iter()
        .map(|item| format!("`{}`", item.as_ref()))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Why a cursor fills a role.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// The cursor claims the role with `target.<key>`.
    Explicit,
    /// The cursor's `assign` is the role's direct match.
    Assigned,
    /// No cursor matches directly; this one's `assign` is a fallback.
    Fallback(Assignment),
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Reason::Explicit => f.write_str("explicit"),
            Reason::Assigned => f.write_str("assign"),
            Reason::Fallback(assignment) => write!(f, "fallback from `{}`", assignment.name()),
        }
    }
}

/// A role filled by a cursor.
#[derive(Debug, Clone, PartialEq)]
pub struct Fill<S> {
    pub slot: S,
    pub cursor: String,
    pub reason: Reason,
}

/// One row of a target's role map.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub role: &'static str,
    pub fill: Option<(String, Reason)>,
}

/// Targets whose roles can be claimed with `target.<key>`.
fn claimable() -> impl Iterator<Item = Target> {
    Target::ALL
        .iter()
        .copied()
        .filter(|target| target.has_own_roles())
}

/// Checks every target claim names a real role and that no role is claimed
/// twice.
pub fn validate(project: &Project) -> Result<(), Error> {
    for (cursor, definition) in &project.cursors {
        for (key, roles) in &definition.claims {
            let target = claimable()
                .find(|target| target.key() == key)
                .ok_or_else(|| Error::UnknownTarget {
                    cursor: cursor.clone(),
                    target: key.clone(),
                    valid: claimable().map(Target::key).collect(),
                })?;

            let valid = target.role_names();
            if let Some(role) = roles.iter().find(|role| !valid.contains(&role.as_str())) {
                return Err(Error::UnknownRole {
                    cursor: cursor.clone(),
                    target: key.clone(),
                    role: role.clone(),
                    valid,
                });
            }
        }
    }

    let mut by_assignment: IndexMap<Assignment, Vec<String>> = IndexMap::new();
    let mut by_claim: IndexMap<(&str, &str), Vec<String>> = IndexMap::new();
    for (cursor, definition) in &project.cursors {
        if let Some(assignment) = definition.assignment {
            by_assignment
                .entry(assignment)
                .or_default()
                .push(cursor.clone());
        }
        for (target, roles) in &definition.claims {
            let mut roles: Vec<&str> = roles.iter().map(String::as_str).collect();
            roles.sort();
            roles.dedup();
            for role in roles {
                by_claim
                    .entry((target.as_str(), role))
                    .or_default()
                    .push(cursor.clone());
            }
        }
    }

    if let Some((assignment, cursors)) = by_assignment
        .into_iter()
        .find(|(_, cursors)| cursors.len() > 1)
    {
        return Err(Error::DuplicateAssignment {
            assignment,
            cursors,
        });
    }

    if let Some(((target, role), cursors)) =
        by_claim.into_iter().find(|(_, cursors)| cursors.len() > 1)
    {
        return Err(Error::Collision {
            target: target.to_string(),
            role: role.to_string(),
            cursors,
        });
    }

    Ok(())
}

fn claimed_by<'a>(project: &'a Project, target: Target, role: &str) -> Option<&'a str> {
    project
        .cursors
        .iter()
        .find(|(_, cursor)| {
            cursor
                .claims
                .get(target.key())
                .is_some_and(|roles| roles.iter().any(|claimed| claimed == role))
        })
        .map(|(name, _)| name.as_str())
}

fn assigned_to(project: &Project, assignment: Assignment) -> Option<&str> {
    project
        .cursors
        .iter()
        .find(|(_, cursor)| cursor.assignment == Some(assignment))
        .map(|(name, _)| name.as_str())
}

/// Fills each of a target's roles. Assumes the project passed
/// [`validate`].
pub fn fill<S: Slot>(project: &Project, target: Target) -> Vec<Fill<S>> {
    S::ALL
        .iter()
        .filter_map(|&slot| {
            let explicit =
                claimed_by(project, target, slot.name()).map(|cursor| (cursor, Reason::Explicit));
            let derived = || {
                slot.sources()
                    .iter()
                    .enumerate()
                    .find_map(|(rank, &assignment)| {
                        let reason = match rank {
                            0 => Reason::Assigned,
                            _ => Reason::Fallback(assignment),
                        };
                        assigned_to(project, assignment).map(|cursor| (cursor, reason))
                    })
            };

            explicit.or_else(derived).map(|(cursor, reason)| Fill {
                slot,
                cursor: cursor.to_string(),
                reason,
            })
        })
        .collect()
}

/// The role map for a target: every role, and the cursor filling it.
pub fn plan(project: &Project, target: Target) -> Vec<Row> {
    fn rows<S: Slot>(project: &Project, target: Target) -> Vec<Row> {
        let fills = fill::<S>(project, target);
        S::ALL
            .iter()
            .map(|&slot| Row {
                role: slot.name(),
                fill: fills
                    .iter()
                    .find(|fill| fill.slot == slot)
                    .map(|fill| (fill.cursor.clone(), fill.reason)),
            })
            .collect()
    }

    match target {
        Target::Windows => rows::<windows::Role>(project, target),
        Target::MaCursor => rows::<macursor::Role>(project, target),
        Target::Xcursor => rows::<xcursor::Role>(project, target),
        Target::Web => Assignment::ALL
            .iter()
            .map(|&assignment| Row {
                role: assignment.name(),
                fill: assigned_to(project, assignment)
                    .map(|cursor| (cursor.to_string(), Reason::Assigned)),
            })
            .collect(),
    }
}

/// Whether a cursor is meant only for the targets it claims roles on.
pub fn is_target_only(project: &Project, cursor: &str) -> bool {
    let definition = &project.cursors[cursor];
    definition.assignment.is_none() && !definition.claims.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{io::MemoryStore, io::ProjectStore, project::PROJECT_FILE};
    use std::path::Path;

    fn project(cursors: &str) -> Project {
        let manifest = format!("version = 0\nname = \"Test\"\nauthor = \"Me\"\n{cursors}");
        let mut store = MemoryStore::new();
        store
            .put(Path::new(PROJECT_FILE), manifest.as_bytes())
            .unwrap();
        for name in [
            "default",
            "pointer",
            "wait",
            "progress",
            "pin",
            "mac-arrow",
            "other",
            "spare",
        ] {
            store
                .put(Path::new(&format!("{name}.svg")), b"<svg/>")
                .unwrap();
        }
        Project::open_with(store).expect("project opens")
    }

    fn role(rows: &[Row], role: &str) -> Option<(String, Reason)> {
        rows.iter()
            .find(|row| row.role == role)
            .unwrap()
            .fill
            .clone()
    }

    #[test]
    fn explicit_claims_beat_assignments_and_fallbacks() {
        let project = project(
            "[cursors.default]\n\
             [cursors.wait]\n\
             [cursors.pin]\ntarget.windows = \"pin\"\n\
             [cursors.mac-arrow]\ntarget.macursor = [\"arrow\", \"arrow-s\"]\n",
        );
        validate(&project).expect("project is valid");

        let windows = plan(&project, Target::Windows);
        // (role, expected cursor and reason)
        let cases = [
            ("arrow", Some(("default", Reason::Assigned))),
            ("pin", Some(("pin", Reason::Explicit))),
            ("wait", Some(("wait", Reason::Assigned))),
            (
                "app-starting",
                Some(("wait", Reason::Fallback(Assignment::Wait))),
            ),
            ("hand", None),
        ];
        for (name, expected) in cases {
            let expected = expected.map(|(cursor, reason)| (cursor.to_string(), reason));
            assert_eq!(role(&windows, name), expected, "windows {name}");
        }

        let macursor = plan(&project, Target::MaCursor);
        assert_eq!(
            role(&macursor, "arrow"),
            Some(("mac-arrow".into(), Reason::Explicit))
        );
        assert_eq!(
            role(&macursor, "arrow-s"),
            Some(("mac-arrow".into(), Reason::Explicit))
        );
        assert_eq!(
            role(&macursor, "busy"),
            Some(("wait".into(), Reason::Fallback(Assignment::Wait)))
        );
    }

    #[test]
    fn rejects_ambiguous_and_unknown_claims() {
        let cases = [
            (
                "[cursors.pin]\ntarget.windows = \"pin\"\n[cursors.other]\ntarget.windows = [\"pin\"]\n",
                Error::Collision {
                    target: "windows".into(),
                    role: "pin".into(),
                    cursors: vec!["pin".into(), "other".into()],
                },
            ),
            (
                "[cursors.default]\n[cursors.spare]\nassign = \"default\"\n",
                Error::DuplicateAssignment {
                    assignment: Assignment::Default,
                    cursors: vec!["default".into(), "spare".into()],
                },
            ),
            (
                "[cursors.pin]\ntarget.amiga = \"pin\"\n",
                Error::UnknownTarget {
                    cursor: "pin".into(),
                    target: "amiga".into(),
                    valid: vec!["windows", "macursor", "xcursor"],
                },
            ),
        ];
        for (cursors, expected) in cases {
            assert_eq!(validate(&project(cursors)), Err(expected), "{cursors}");
        }

        let unknown_role = validate(&project("[cursors.pin]\ntarget.windows = \"pinn\"\n"));
        assert!(
            matches!(&unknown_role, Err(Error::UnknownRole { role, valid, .. }) if role == "pinn" && valid.contains(&"pin")),
            "{unknown_role:?}"
        );
    }

    #[test]
    fn the_same_cursor_may_claim_a_role_twice() {
        let project = project("[cursors.pin]\ntarget.windows = [\"pin\", \"pin\"]\n");
        assert_eq!(validate(&project), Ok(()));
    }

    #[test]
    fn xcursor_has_x11_only_roles() {
        let project = project("[cursors.other]\ntarget.xcursor = \"pencil\"\n");
        validate(&project).expect("project is valid");
        assert_eq!(
            role(&plan(&project, Target::Xcursor), "pencil"),
            Some(("other".into(), Reason::Explicit))
        );
        assert!(is_target_only(&project, "other"));
    }
}
