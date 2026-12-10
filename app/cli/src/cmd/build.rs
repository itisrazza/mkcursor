use std::{collections::BTreeSet, fmt::Display, path::PathBuf};

use anyhow::Context as _;
use mkcursor::{
    export::{Build, Target},
    io::DirectoryStore,
    project::Project,
};

use crate::Context;

#[derive(clap::Args, Clone)]
pub struct Args {
    #[arg(short, long, help = "Output directory")]
    output: Option<PathBuf>,

    #[arg(short, long, help = "Targets to build (blank exports all)")]
    target: Vec<BuildTarget>,
}

#[derive(clap::ValueEnum, Debug, Clone, Copy, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum BuildTarget {
    #[value(alias = "win", alias = "win32")]
    Windows,

    #[value(alias = "macos", alias = "macursor")]
    Mac,

    #[value(
        name = "freedesktop",
        alias = "xdg",
        alias = "linux",
        alias = "x11",
        alias = "xorg",
        alias = "wayland",
        alias = "gnome",
        alias = "kde"
    )]
    FreeDesktop,

    #[value(alias = "css")]
    Web,
}

impl BuildTarget {
    pub(super) const ALL: &[BuildTarget] =
        &[Self::Windows, Self::Mac, Self::FreeDesktop, Self::Web];

    fn folder_name(self) -> &'static str {
        match self {
            Self::Windows => "windows",
            Self::Mac => "macursor",
            Self::FreeDesktop => "freedesktop",
            Self::Web => "web",
        }
    }

    pub(super) fn export_target(self) -> Target {
        match self {
            Self::Windows => Target::Windows,
            Self::Mac => Target::MacOS,
            Self::FreeDesktop => Target::FreeDesktop,
            Self::Web => Target::Web,
        }
    }
}

impl Display for BuildTarget {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

pub fn run(ctx: Context, args: Args) -> anyhow::Result<()> {
    let output = args
        .output
        .unwrap_or_else(|| ctx.source_path.join("output"));

    let targets: BTreeSet<BuildTarget> = if args.target.is_empty() {
        BuildTarget::ALL.iter().copied().collect()
    } else {
        args.target.into_iter().collect()
    };

    let project = Project::open(ctx.source_path.as_path())
        .with_context(|| format!("opening project in {}", ctx.source_path.display()))?;
    let build = Build::new(&project)?;

    for target in targets {
        let directory = output.join(target.folder_name());
        println!("Building for {target} -> {}", directory.display());

        let warnings = build
            .export(target.export_target(), &mut DirectoryStore::new(&directory))
            .with_context(|| format!("building for {target}"))?;

        for warning in warnings {
            eprintln!("  warning: {warning}");
        }
    }

    Ok(())
}
