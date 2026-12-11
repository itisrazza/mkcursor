//! The formats a project builds into, and what frontends need to know about
//! each: the key used in project files, on the command line and for output
//! folders, a display name, and other names users may type.

use std::{fmt, str::FromStr};

use mkcursor_core::{Assignment, Slot, macursor, windows, xcursor};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Target {
    /// `.cur` and `.ani` files with an `install.inf` cursor scheme.
    Windows,
    /// A [MaCursor](https://writronic.com/macursor/) `.cursor` theme for macOS.
    MaCursor,
    /// An Xcursor theme for X11 and Wayland desktops.
    Xcursor,
    /// PNGs and a stylesheet with a class per cursor.
    Web,
}

impl Target {
    pub const ALL: &[Target] = &[Self::Windows, Self::MaCursor, Self::Xcursor, Self::Web];

    /// The target's name in project files (`target.<key>`), on the command
    /// line and as its output folder.
    pub fn key(self) -> &'static str {
        match self {
            Target::Windows => "windows",
            Target::MaCursor => "macursor",
            Target::Xcursor => "xcursor",
            Target::Web => "web",
        }
    }

    /// The target's name for people.
    pub fn name(self) -> &'static str {
        match self {
            Target::Windows => "Windows",
            Target::MaCursor => "MaCursor",
            Target::Xcursor => "Xcursor",
            Target::Web => "Web",
        }
    }

    /// What the target builds, in a few words.
    pub fn description(self) -> &'static str {
        match self {
            Target::Windows => "cursor files and an install.inf scheme for Windows",
            Target::MaCursor => "a MaCursor theme for macOS",
            Target::Xcursor => "an Xcursor theme for Linux and BSD desktops",
            Target::Web => "PNGs and a stylesheet for websites",
        }
    }

    /// Other names a frontend should accept for the target.
    pub fn aliases(self) -> &'static [&'static str] {
        match self {
            Target::Windows => &["win", "win32"],
            Target::MaCursor => &["mac", "macos"],
            Target::Xcursor => &[
                "freedesktop",
                "xdg",
                "linux",
                "x11",
                "xorg",
                "wayland",
                "gnome",
                "kde",
            ],
            Target::Web => &["css"],
        }
    }

    /// Whether the target has roles of its own that cursors can claim with
    /// `target.<key>`. The web uses assignments directly.
    pub fn has_own_roles(self) -> bool {
        self != Target::Web
    }

    /// The names of the target's roles, in the target's order.
    pub fn role_names(self) -> Vec<&'static str> {
        fn names<S: Slot>() -> Vec<&'static str> {
            S::ALL.iter().map(|slot| slot.name()).collect()
        }

        match self {
            Target::Windows => names::<windows::Role>(),
            Target::MaCursor => names::<macursor::Role>(),
            Target::Xcursor => names::<xcursor::Role>(),
            Target::Web => Assignment::ALL
                .iter()
                .map(|assignment| assignment.name())
                .collect(),
        }
    }
}

/// One of a target's roles, for frontends that list them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoleInfo {
    /// The role's name, as `target.<key>` claims it.
    pub name: &'static str,
    /// Assignments that fill the role: its direct match first, then
    /// fallbacks. Empty for roles only a claim can fill.
    pub sources: &'static [Assignment],
    /// What the target calls the role, where it has a name for people.
    pub description: Option<&'static str>,
}

impl Target {
    /// The target's roles, in the target's order.
    pub fn roles(self) -> Vec<RoleInfo> {
        fn infos<S: Slot>(description: fn(S) -> Option<&'static str>) -> Vec<RoleInfo> {
            S::ALL
                .iter()
                .map(|&slot| RoleInfo {
                    name: slot.name(),
                    sources: slot.sources(),
                    description: description(slot),
                })
                .collect()
        }

        match self {
            Target::Windows => infos::<windows::Role>(|role| Some(role.meaning())),
            Target::MaCursor => infos::<macursor::Role>(|_| None),
            Target::Xcursor => infos::<xcursor::Role>(|_| None),
            Target::Web => Assignment::ALL
                .iter()
                .map(|assignment| RoleInfo {
                    name: assignment.name(),
                    sources: std::slice::from_ref(assignment),
                    description: None,
                })
                .collect(),
        }
    }
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[error("`{0}` isn't a target; use one of {keys}", keys = keys())]
pub struct UnknownTarget(pub String);

fn keys() -> String {
    Target::ALL
        .iter()
        .map(|target| format!("`{}`", target.key()))
        .collect::<Vec<_>>()
        .join(", ")
}

impl FromStr for Target {
    type Err = UnknownTarget;

    /// Accepts a target's key or one of its aliases.
    fn from_str(name: &str) -> Result<Self, Self::Err> {
        Target::ALL
            .iter()
            .copied()
            .find(|target| target.key() == name || target.aliases().contains(&name))
            .ok_or_else(|| UnknownTarget(name.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_keys_and_aliases() {
        let cases = [
            ("windows", Ok(Target::Windows)),
            ("macursor", Ok(Target::MaCursor)),
            ("macos", Ok(Target::MaCursor)),
            ("xcursor", Ok(Target::Xcursor)),
            ("freedesktop", Ok(Target::Xcursor)),
            ("css", Ok(Target::Web)),
            ("Windows", Err(UnknownTarget("Windows".into()))),
            ("amiga", Err(UnknownTarget("amiga".into()))),
        ];
        for (name, expected) in cases {
            assert_eq!(name.parse::<Target>(), expected, "{name:?}");
        }
    }

    #[test]
    fn roles_match_role_names() {
        for &target in Target::ALL {
            let names: Vec<&str> = target.roles().iter().map(|role| role.name).collect();
            assert_eq!(names, target.role_names(), "{target}");
        }

        let pin = Target::Windows
            .roles()
            .into_iter()
            .find(|role| role.name == "pin")
            .expect("Windows has a pin role");
        assert_eq!(pin.sources, &[]);
        assert_eq!(pin.description, Some("Location select"));
    }

    #[test]
    fn names_never_overlap_between_targets() {
        let mut names: Vec<&str> = Target::ALL
            .iter()
            .flat_map(|target| {
                std::iter::once(target.key()).chain(target.aliases().iter().copied())
            })
            .collect();
        let total = names.len();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), total);
    }
}
